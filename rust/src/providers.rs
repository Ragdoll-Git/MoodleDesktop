//! Port de core/providers.py + core/mcp.py: detección/verificación de modelos (texto+imagen),
//! caché memoria+disco de 1 semana, y router con fallback "sticky" entre proveedores.
use crate::config;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type R<T> = Result<T, String>;

pub const PROVIDERS: [&str; 3] = ["gemini", "groq", "nvidia"];

const NVIDIA_VISION_HINTS: &[&str] = &["vision", "-vl", "vl-", "vila", "llava", "neva", "paligemma", "fuyu", "kosmos", "internvl", "qwen2-vl", "qwen2.5-vl"];
const NVIDIA_PREFERRED: &[&str] = &["nvidia/nemotron-3.5-super-vl-120b-a12b"];
const GROQ_DEFAULT_MODEL: &str = "qwen/qwen3.8-27b";
const GROQ_VISION_HINTS: &[&str] = &["qwen3", "qwen2.5-vl", "qwen2-vl", "vision", "-vl", "llama-4", "scout", "maverick"];
const GROQ_SKIP: &[&str] = &["whisper", "orpheus", "guard", "safeguard", "tts", "allam", "embed"];
const GEMINI_PREFERRED: &[&str] = &["gemini-3.5-flash", "gemini-2.5-flash"];
const MODEL_ERROR_HINTS: &[&str] = &["404", "not found", "not_found", "does not exist", "no existe", "decommission", "deprecated", "no longer", "not supported"];

const MODEL_CACHE_KEY: &str = "MODEL_CACHE";
const MODEL_CACHE_TTL: f64 = 7.0 * 24.0 * 3600.0;
const PROBE_TIMEOUT: u64 = 15;
const PROBE_MAX_CANDIDATES: usize = 6;
const REFRESH_RETRY_AFTER: f64 = 3600.0;
// PNG 32x32 rojo: si el modelo ve la imagen contesta "rojo"/"red".
const RED_PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAIAAAD8GO2jAAAAKElEQVR42u3NQQ0AAAgEoNP+nTWFDzcoQE1udQQCgUAgEAgEAsGTYAGjxAE/G/Q2tQAAAABJRU5ErkJggg==";

#[derive(Clone)]
struct ModelInfo {
    model: String,
    name: String,
    multimodal: bool,
    verified: bool,
}

// Un solo Agent: reutiliza conexiones TLS entre consultas (requests.post abre una por llamada).
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::config_builder().http_status_as_error(false).build().into());
static MEM_CACHE: LazyLock<Mutex<HashMap<(String, String), ModelInfo>>> = LazyLock::new(Default::default);
static REFRESH: LazyLock<Mutex<(HashSet<String>, HashMap<String, f64>)>> = LazyLock::new(Default::default);

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64()
}
fn has_any(s: &str, hints: &[&str]) -> bool {
    let low = s.to_lowercase();
    hints.iter().any(|h| low.contains(h))
}
fn label(p: &str) -> &'static str {
    match p { "gemini" => "Gemini", "groq" => "Groq", _ => "Nvidia" }
}
/// Nombres en el Credential Manager, compartidos con Python.
pub fn key_name(p: &str) -> &'static str {
    match p { "gemini" => "GEMINI_API_KEY", "groq" => "GROQ_API_KEY", _ => "NVIDIA_API_KEY" }
}
fn chat_url(p: &str) -> &'static str {
    if p == "groq" { "https://api.groq.com/openai/v1/chat/completions" } else { "https://integrate.api.nvidia.com/v1/chat/completions" }
}
fn info(p: &str, model: &str, multimodal: bool, verified: bool) -> ModelInfo {
    ModelInfo { model: model.into(), name: format!("{} ({model})", label(p)), multimodal, verified }
}

// ----------------------------- HTTP -----------------------------

/// GET/POST JSON. Devuelve (status, cuerpo). Nunca pone la URL en el error (lleva la key de Gemini).
fn http(url: &str, bearer: Option<&str>, body: Option<&Value>, timeout: u64) -> R<(u16, Value)> {
    fn prep<B>(r: ureq::RequestBuilder<B>, bearer: Option<&str>, timeout: u64) -> ureq::RequestBuilder<B> {
        let r = r.config().timeout_global(Some(Duration::from_secs(timeout))).build().header("Accept", "application/json");
        match bearer { Some(k) => r.header("Authorization", format!("Bearer {k}")), None => r }
    }
    let mut resp = match body {
        Some(b) => prep(AGENT.post(url), bearer, timeout).send_json(b),
        None => prep(AGENT.get(url), bearer, timeout).call(),
    }
    .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let json = resp.body_mut().with_config().limit(32 << 20).read_json::<Value>().unwrap_or(Value::Null);
    Ok((status, json))
}

fn get_ok(url: &str, bearer: Option<&str>) -> R<Value> {
    match http(url, bearer, None, 15)? {
        (200, v) => Ok(v),
        (s, _) => Err(format!("{s} Error al listar modelos")),
    }
}

fn ask_gemini(q: &str, img: Option<&str>, key: &str, model: &str, timeout: u64, retries: u32) -> R<String> {
    let url = format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={key}");
    let mut parts = vec![json!({"text": q})];
    if let Some(i) = img {
        parts.push(json!({"inlineData": {"mimeType": "image/png", "data": i}}));
    }
    let payload = json!({"contents": [{"parts": parts}]});
    let mut last = None;
    for attempt in 0..=retries {
        match http(&url, None, Some(&payload), timeout) {
            Ok(r) if [429, 500, 503].contains(&r.0) => last = Some(r),
            Ok(r) => { last = Some(r); break; }
            Err(_) => {}
        }
        if attempt < retries {
            thread::sleep(Duration::from_secs(1 << attempt));
        }
    }
    match last {
        Some((200, data)) => Ok(data["candidates"][0]["content"]["parts"][0]["text"].as_str().unwrap_or("Sin respuesta.").to_string()),
        Some((s, _)) => Err(format!("Gemini Error: {s}")),
        None => Err("Gemini Error: sin respuesta".into()),
    }
}

fn ask_openai(url: &str, model: &str, q: &str, img: Option<&str>, key: &str, timeout: u64, max_tokens: u32) -> R<String> {
    let mut content = vec![json!({"type": "text", "text": q})];
    if let Some(i) = img {
        content.push(json!({"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{i}")}}));
    }
    let payload = json!({"model": model, "messages": [{"role": "user", "content": content}], "temperature": 0.4, "max_tokens": max_tokens});
    match http(url, Some(key), Some(&payload), timeout)? {
        (200, v) => Ok(v["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string()),
        (s, v) => Err(v["error"]["message"].as_str().map(String::from).unwrap_or(format!("Status {s}"))),
    }
}

fn ask_raw(p: &str, key: &str, model: &str, q: &str, img: Option<&str>, timeout: u64) -> R<String> {
    if p == "gemini" { ask_gemini(q, img, key, model, timeout, 0) } else { ask_openai(chat_url(p), model, q, img, key, timeout, 500) }
}

// ----------------------------- Detección de modelo -----------------------------

fn gemini_rank(name: &str) -> (u8, f64) {
    let low = name.to_lowercase();
    // equivalente a re.search(r"(\d+(?:\.\d+)?)")
    let ver = low.find(|c: char| c.is_ascii_digit()).map(|i| {
        let rest = &low[i..];
        let int_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let mut end = int_end;
        if rest[int_end..].starts_with('.') && rest[int_end + 1..].starts_with(|c: char| c.is_ascii_digit()) {
            end = int_end + 1 + rest[int_end + 1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len() - int_end - 1);
        }
        rest[..end].parse().unwrap_or(0.0)
    });
    (if low.contains("flash") { 2 } else if low.contains("pro") { 1 } else { 0 }, ver.unwrap_or(0.0))
}

fn sort_by_rank(v: &mut [String]) {
    v.sort_by(|a, b| gemini_rank(b).partial_cmp(&gemini_rank(a)).unwrap());
}

fn list_ids(p: &str, key: &str) -> R<Vec<String>> {
    if p == "gemini" {
        let v = get_ok(&format!("https://generativelanguage.googleapis.com/v1beta/models?key={key}"), None)?;
        return Ok(v["models"].as_array().into_iter().flatten()
            .filter(|m| m["supportedGenerationMethods"].as_array().is_some_and(|a| a.iter().any(|x| x == "generateContent")))
            .filter_map(|m| m["name"].as_str().map(|n| n.replace("models/", "")))
            .collect());
    }
    let url = if p == "groq" { "https://api.groq.com/openai/v1/models" } else { "https://integrate.api.nvidia.com/v1/models" };
    let v = get_ok(url, Some(key))?;
    Ok(v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().filter(|s| !s.is_empty()).map(String::from)).collect())
}

fn gemini_ok(i: &str, skip: &[&str]) -> bool {
    i.to_lowercase().starts_with("gemini") && !has_any(i, skip)
}
fn nvidia_vision(ids: &[String]) -> Vec<String> {
    ids.iter().filter(|i| has_any(i, NVIDIA_VISION_HINTS) && !i.to_lowercase().contains("embed")).cloned().collect()
}

fn candidates(p: &str, key: &str) -> R<Vec<String>> {
    let ids = list_ids(p, key)?;
    let ordered: Vec<String> = match p {
        "gemini" => {
            let mut ok: Vec<String> = ids.into_iter().filter(|i| gemini_ok(i, &["embedding", "aqa", "imagen", "tts", "image", "transcribe", "robotics", "computer-use", "lyria"])).collect();
            let pref: Vec<String> = GEMINI_PREFERRED.iter().filter(|m| ok.iter().any(|o| o == *m)).map(|m| m.to_string()).collect();
            sort_by_rank(&mut ok);
            pref.into_iter().chain(ok).collect()
        }
        "groq" => {
            let ok: Vec<String> = ids.into_iter().filter(|i| !has_any(i, GROQ_SKIP)).collect();
            let def = ok.iter().filter(|i| *i == GROQ_DEFAULT_MODEL).cloned();
            let vis = ok.iter().filter(|i| has_any(i, GROQ_VISION_HINTS)).cloned();
            def.chain(vis).chain(ok.iter().cloned()).collect()
        }
        _ => {
            let vision = nvidia_vision(&ids);
            NVIDIA_PREFERRED.iter().filter(|m| vision.iter().any(|v| v == *m)).map(|m| m.to_string()).chain(vision.clone()).collect()
        }
    };
    let mut seen = HashSet::new();
    Ok(ordered.into_iter().filter(|m| seen.insert(m.clone())).take(PROBE_MAX_CANDIDATES).collect())
}

/// (anda_con_texto, ve_imagenes). ve_imagenes es None si la prueba de imagen dio error
/// (p. ej. caída temporal del proveedor): no prueba que el modelo sea solo texto.
fn probe(p: &str, key: &str, model: &str) -> (bool, Option<bool>) {
    match ask_raw(p, key, model, "Responde solo con la palabra OK.", None, PROBE_TIMEOUT) {
        Ok(t) if !t.trim().is_empty() => {}
        _ => return (false, Some(false)),
    }
    match ask_raw(p, key, model, "¿De qué color es esta imagen? Responde en una palabra.", Some(RED_PNG_B64), PROBE_TIMEOUT) {
        Ok(a) => (true, Some(has_any(&a, &["rojo", "red"]))),
        Err(_) => (true, None),
    }
}

/// Heurística sin verificar (detect_*_model de Python).
fn detect_unverified(p: &str, key: &str) -> R<ModelInfo> {
    match p {
        "gemini" => {
            let mut c: Vec<String> = list_ids(p, key)?.into_iter().filter(|i| gemini_ok(i, &["embedding", "aqa", "imagen", "tts", "image-generation"])).collect();
            if c.is_empty() {
                return Err("No se encontró un modelo Gemini compatible.".into());
            }
            sort_by_rank(&mut c);
            let chosen = GEMINI_PREFERRED.iter().find(|m| c.iter().any(|x| x == *m)).map(|m| m.to_string()).unwrap_or(c[0].clone());
            Ok(info(p, &chosen, true, false))
        }
        "groq" => {
            let ids = list_ids(p, key).unwrap_or_default();
            let chosen = if ids.iter().any(|i| i == GROQ_DEFAULT_MODEL) {
                GROQ_DEFAULT_MODEL.to_string()
            } else {
                ids.iter().find(|i| has_any(i, GROQ_VISION_HINTS)).cloned().unwrap_or(GROQ_DEFAULT_MODEL.into())
            };
            Ok(info(p, &chosen, true, false))
        }
        _ => {
            let ids = list_ids(p, key)?;
            let first = ids.first().ok_or("No se encontró ningún modelo en Nvidia.")?.clone();
            let vision = nvidia_vision(&ids);
            match NVIDIA_PREFERRED.iter().map(|m| m.to_string()).find(|m| vision.contains(m)).or(vision.first().cloned()) {
                Some(m) => Ok(info(p, &m, true, false)),
                None => Ok(info(p, &first, false, false)),
            }
        }
    }
}

fn detect_verified(p: &str, key: &str) -> R<ModelInfo> {
    match candidates(p, key) {
        Ok(cands) if !cands.is_empty() => {
            // Todos en paralelo, decisión en orden de preferencia; los lentos quedan sueltos.
            let handles: Vec<_> = cands.iter().map(|m| {
                let (p, key, m) = (p.to_string(), key.to_string(), m.clone());
                thread::spawn(move || probe(&p, &key, &m))
            }).collect();
            let (mut text_only, mut uncertain) = (None, None);
            for (model, h) in cands.iter().zip(handles) {
                let (text_ok, vision_ok) = h.join().unwrap_or((false, Some(false)));
                if text_ok && vision_ok.is_none() && uncertain.is_none() {
                    uncertain = Some(model.clone());
                }
                if vision_ok == Some(true) {
                    return Ok(info(p, model, true, true));
                }
                if text_ok && text_only.is_none() {
                    text_only = Some(model.clone());
                }
            }
            if let Some(m) = uncertain {
                // La prueba de imagen dio error (p. ej. caída del proveedor): se usa igual, sin
                // verificar (no va a disco; reintento en 1 h). Si de verdad no ve imágenes, la
                // consulta falla con el error real y sigue el fallback.
                return Ok(info(p, &m, true, false));
            }
            if let Some(m) = text_only {
                return Ok(info(p, &m, false, true));
            }
        }
        Ok(_) => {}
        Err(e) => eprintln!("No se pudo verificar modelos de {p}: {e}"),
    }
    detect_unverified(p, key)
}

// ----------------------------- Caché (memoria + disco) -----------------------------

fn fingerprint(key: &str) -> String {
    Sha256::digest(key.as_bytes()).iter().take(6).map(|b| format!("{b:02x}")).collect()
}

fn disk_get(p: &str, key: &str) -> Option<(ModelInfo, f64)> {
    let e = config::get(MODEL_CACHE_KEY)?.get(p)?.clone();
    if e["fp"].as_str()? != fingerprint(key) {
        return None;
    }
    let m = ModelInfo {
        model: e["model"].as_str()?.into(),
        name: e["name"].as_str().unwrap_or_default().into(),
        multimodal: e["multimodal"].as_bool().unwrap_or(false),
        verified: e["verified"].as_bool().unwrap_or(false),
    };
    Some((m, e["ts"].as_f64().unwrap_or(0.0)))
}

fn store(p: &str, key: &str, i: &ModelInfo) {
    MEM_CACHE.lock().unwrap().insert((p.into(), key.into()), i.clone());
    if i.verified {
        let mut cache = config::get(MODEL_CACHE_KEY).filter(Value::is_object).unwrap_or(json!({}));
        cache[p] = json!({"model": i.model, "name": i.name, "multimodal": i.multimodal, "verified": true, "fp": fingerprint(key), "ts": now()});
        config::set(MODEL_CACHE_KEY, cache);
    } else {
        REFRESH.lock().unwrap().1.insert(p.into(), now()); // recién probado: reintentar en 1 h
    }
}

fn refresh_async(p: &str, key: &str) {
    {
        let mut r = REFRESH.lock().unwrap();
        if r.0.contains(p) || now() - r.1.get(p).copied().unwrap_or(0.0) < REFRESH_RETRY_AFTER {
            return;
        }
        r.0.insert(p.into());
        r.1.insert(p.into(), now());
    }
    let (p, key) = (p.to_string(), key.to_string());
    thread::spawn(move || {
        if let Ok(i) = detect_verified(&p, &key) {
            if i.verified {
                store(&p, &key, &i);
            }
        }
        REFRESH.lock().unwrap().0.remove(&p);
    });
}

fn resolve_model(p: &str, key: &str) -> R<ModelInfo> {
    let mem = MEM_CACHE.lock().unwrap().get(&(p.into(), key.into())).cloned();
    if let Some(i) = mem {
        if !i.verified {
            refresh_async(p, key); // limitado a un intento por hora
        }
        return Ok(i);
    }
    if let Some((i, ts)) = disk_get(p, key) {
        MEM_CACHE.lock().unwrap().insert((p.into(), key.into()), i.clone());
        if now() - ts > MODEL_CACHE_TTL {
            refresh_async(p, key); // usamos el viejo ya, actualizamos de fondo
        }
        return Ok(i);
    }
    let i = detect_verified(p, key)?;
    store(p, key, &i);
    Ok(i)
}

fn invalidate(p: &str) {
    MEM_CACHE.lock().unwrap().retain(|k, _| k.0 != p);
    if let Some(mut cache) = config::get(MODEL_CACHE_KEY).filter(Value::is_object) {
        if cache.as_object_mut().unwrap().remove(p).is_some() {
            config::set(MODEL_CACHE_KEY, cache);
        }
    }
}

// ----------------------------- Router con fallback -----------------------------

fn call_provider(p: &str, q: &str, img: Option<&str>) -> R<(String, String)> {
    let key = config::secret(key_name(p));
    let key = key.trim();
    if key.is_empty() {
        return Err(format!("Falta la API Key de {p}."));
    }
    for attempt in 0..2 {
        let i = resolve_model(p, key)?;
        if img.is_some() && !i.multimodal {
            return Err(format!("El modelo {} no soporta imágenes; se omite {p}.", i.model));
        }
        let res = if p == "gemini" { ask_gemini(q, img, key, &i.model, 30, 1) } else { ask_openai(chat_url(p), &i.model, q, img, key, 30, 4000) };
        match res {
            Ok(t) => return Ok((t, i.name)),
            Err(e) if attempt == 0 && has_any(&e, MODEL_ERROR_HINTS) => {
                eprintln!("{p}: {e}. Actualizando modelos y reintentando.");
                invalidate(p);
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

fn mcp_context(q: &str) -> String {
    if !config::get_bool("MCP_ENABLED") {
        return String::new();
    }
    let url = config::get_str("MCP_URL");
    if url.is_empty() {
        return String::new();
    }
    let mode = Some(config::get_str("MCP_MODE")).filter(|m| !m.is_empty()).unwrap_or("local".into());
    match http(&url, None, Some(&json!({"query": q, "mode": mode})), 5) {
        Ok((200, d)) => match d.get("context").or(d.get("data")).or(d.get("text")).unwrap_or(&d) {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        },
        Ok((s, _)) => { eprintln!("Error servidor MCP. Status: {s}"); String::new() }
        Err(e) => { eprintln!("No se pudo conectar al MCP: {e}"); String::new() }
    }
}

pub fn process_question(q: &str, img: Option<&str>, provider: &str, use_mcp: bool) -> R<(String, String)> {
    let ctx = if use_mcp { mcp_context(q) } else { String::new() };
    let q = if ctx.is_empty() { q.to_string() } else { format!("[CONTEXTO ADICIONAL MCP:\n{ctx}\n]\n\nPREGUNTA DEL USUARIO:\n{q}") };
    let chain: Vec<&str> = std::iter::once(provider).filter(|p| PROVIDERS.contains(p)).chain(PROVIDERS.into_iter().filter(|p| *p != provider)).collect();
    let mut errors = vec![];
    for (idx, p) in chain.iter().enumerate() {
        match call_provider(p, &q, img) {
            Ok((t, name)) if idx == 0 => return Ok((t, name)),
            Ok((t, name)) => {
                config::set("preferredProvider", json!(p)); // sticky
                return Ok((t, format!("Fallback: {name}")));
            }
            Err(e) => errors.push(format!("{p}: {e}")),
        }
    }
    Err(format!("Todos los proveedores fallaron. {}", errors.join(" | ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rank_and_fingerprint() {
        assert_eq!(gemini_rank("gemini-2.5-flash"), (2, 2.5));
        assert_eq!(gemini_rank("gemini-3-pro"), (1, 3.0));
        let mut v = vec!["gemini-1.5-pro".to_string(), "gemini-2.5-flash".into(), "gemini-3.5-flash-lite".into()];
        sort_by_rank(&mut v);
        assert_eq!(v[0], "gemini-3.5-flash-lite");
        // hashlib.sha256(b"abc").hexdigest()[:12]
        assert_eq!(fingerprint("abc"), "ba7816bf8f01");
        assert!(has_any("Model NOT FOUND", MODEL_ERROR_HINTS));
        assert_eq!(key_name("nvidia"), "NVIDIA_API_KEY");
        assert_eq!(info("groq", "m", true, true).name, "Groq (m)");
    }
}
