//! Port de utils/config.py: mismos archivos (%APPDATA%\MoodleDesktop o ~/.config/MoodleDesktop),
//! mismas claves, y las API keys en el Credential Manager (Windows) o el Secret Service (Linux)
//! con el mismo esquema que `keyring` de Python, así ambas versiones comparten configuración y claves.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, path::PathBuf, sync::{LazyLock, Mutex}};

#[derive(Clone, Serialize, Deserialize)]
pub struct Prompt {
    pub title: String,
    pub text: String,
}

struct Store {
    dir: Option<PathBuf>, // None = portable (solo RAM)
    data: Map<String, Value>,
    prompts: Vec<Prompt>,
    secrets: HashMap<String, String>, // solo en modo portable
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::load()));

pub fn is_portable() -> bool {
    std::env::var("MOODLE_DESKTOP_PORTABLE").as_deref() == Ok("1")
}

fn defaults() -> Map<String, Value> {
    let Value::Object(m) = json!({
        "MCP_ENABLED": false, "MCP_MODE": "local", "MCP_URL": "", "preferredProvider": "gemini", "OVERLAY_OPACITY": 85
    }) else { unreachable!() };
    m
}

fn default_prompts() -> Vec<Prompt> {
    vec![Prompt {
        title: "Contenido de pantalla".into(),
        text: "Necesito que analices el contenido de pantalla, y respondas la pregunta que esta ahi dentro, mirando las opciones multiple choice, datos, y contexto que te doy. Responde de forma concisa y clara con la letra de la respuesta correcta o las opciones a marcar correctas o la respuesta escrita. Despues da una breve explicacion de tu respuesta pero abajo de la respuesta corta. No incluyas el texto de la pregunta, ni nada de eso, solo la respuesta, y abajo la explicacion si queres.".into(),
    }]
}

impl Store {
    fn load() -> Self {
        let mut s = Store { dir: None, data: defaults(), prompts: default_prompts(), secrets: HashMap::new() };
        if is_portable() {
            return s;
        }
        // ponytail: sin migración de claves viejas en config.json; la versión Python ya la hizo.
        let dir = config_root().join("MoodleDesktop");
        let _ = std::fs::create_dir_all(&dir);
        if let Some(m) = read::<Map<String, Value>, _>(&dir.join("config.json"), &s.data) {
            s.data.extend(m);
        }
        if let Some(p) = read(&dir.join("prompts.json"), &s.prompts) {
            s.prompts = p;
        }
        s.dir = Some(dir);
        s
    }
}

/// %APPDATA% en Windows; $XDG_CONFIG_HOME o ~/.config en Linux (igual que utils/config.py).
pub fn config_root() -> PathBuf {
    let var = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        var("APPDATA").unwrap_or_default()
    } else {
        var("XDG_CONFIG_HOME").unwrap_or_else(|| var("HOME").unwrap_or_default().join(".config"))
    }
}

/// Lee un JSON; si el archivo no existe lo crea con `default`. Corrupto: None, sin pisarlo.
fn read<T: serde::de::DeserializeOwned, D: Serialize>(path: &PathBuf, default: &D) -> Option<T> {
    let v = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok());
    if v.is_none() && !path.exists() {
        write(path, default);
    }
    v
}

fn write<T: Serialize>(path: &PathBuf, v: &T) {
    // Python usa indent=4; serde_json usa 2: ambos leen el del otro sin problema.
    if let Ok(t) = serde_json::to_string_pretty(v) {
        if std::fs::write(path, t).is_err() {
            eprintln!("[WARN] No se pudo guardar {}", path.display());
        }
    }
}

pub fn get(key: &str) -> Option<Value> {
    STORE.lock().unwrap().data.get(key).cloned()
}
pub fn get_str(key: &str) -> String {
    get(key).and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}
pub fn get_bool(key: &str) -> bool {
    get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}
pub fn set(key: &str, value: Value) {
    let mut s = STORE.lock().unwrap();
    s.data.insert(key.into(), value);
    if let Some(dir) = &s.dir {
        write(&dir.join("config.json"), &s.data);
    }
}
pub fn prompts() -> Vec<Prompt> {
    STORE.lock().unwrap().prompts.clone()
}
pub fn set_prompts(p: Vec<Prompt>) {
    let mut s = STORE.lock().unwrap();
    s.prompts = p;
    if let Some(dir) = &s.dir {
        write(&dir.join("prompts.json"), &s.prompts);
    }
}

pub fn secret(name: &str) -> String {
    let s = STORE.lock().unwrap();
    if s.dir.is_none() {
        return s.secrets.get(name).cloned().unwrap_or_default();
    }
    cred::get(name).unwrap_or_default()
}
pub fn set_secret(name: &str, value: &str) {
    let mut s = STORE.lock().unwrap();
    if s.dir.is_none() {
        s.secrets.insert(name.into(), value.into());
    } else if value.is_empty() {
        cred::delete(name);
    } else {
        cred::set(name, value);
    }
}

/// Credential Manager con el mismo esquema que python-keyring (WinVaultKeyring):
/// el último set vive en target "MoodleDesktop" (UserName = nombre de la clave) y
/// los anteriores se mueven a "<clave>@MoodleDesktop". Blob en UTF-16LE.
#[cfg(windows)]
mod cred {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Credentials::*;

    const SERVICE: &str = "MoodleDesktop";

    /// Nombre de servicio anterior al rename FMoodle -> MoodleDesktop (commit a8a4c38).
    const LEGACY: &str = "FMoodle";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn read(target: &str) -> Option<(String, String)> {
        unsafe {
            let mut p: *mut CREDENTIALW = null_mut();
            if CredReadW(wide(target).as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 {
                return None;
            }
            let c = &*p;
            let mut n = 0;
            while !c.UserName.is_null() && *c.UserName.add(n) != 0 {
                n += 1;
            }
            let user = String::from_utf16_lossy(if n == 0 { &[] } else { std::slice::from_raw_parts(c.UserName, n) });
            let blob = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            let units: Vec<u16> = blob.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
            CredFree(p as _);
            Some((user, String::from_utf16_lossy(&units)))
        }
    }

    fn write(target: &str, user: &str, secret: &str) {
        let mut t = wide(target);
        let mut u = wide(user);
        let mut blob: Vec<u8> = secret.encode_utf16().flat_map(u16::to_le_bytes).collect();
        unsafe {
            let mut c: CREDENTIALW = std::mem::zeroed();
            c.Type = CRED_TYPE_GENERIC;
            c.TargetName = t.as_mut_ptr();
            c.UserName = u.as_mut_ptr();
            c.CredentialBlobSize = blob.len() as u32;
            c.CredentialBlob = blob.as_mut_ptr();
            c.Persist = CRED_PERSIST_ENTERPRISE;
            if CredWriteW(&c, 0) == 0 {
                eprintln!("[WARN] CredWriteW falló para {target}");
            }
        }
    }

    fn get_in(svc: &str, user: &str) -> Option<String> {
        match read(svc) {
            Some((u, s)) if u == user => Some(s),
            _ => read(&format!("{user}@{svc}")).map(|(_, s)| s),
        }
    }

    /// Lee la clave; si solo existe con el nombre viejo (FMoodle), la mueve al nuevo.
    pub fn get(user: &str) -> Option<String> {
        get_in(SERVICE, user).or_else(|| {
            let v = get_in(LEGACY, user)?;
            set(user, &v);
            delete_in(LEGACY, user);
            Some(v)
        })
    }

    pub fn set(user: &str, secret: &str) {
        if let Some((u, s)) = read(SERVICE) {
            write(&format!("{u}@{SERVICE}"), &u, &s);
        }
        write(SERVICE, user, secret);
    }

    pub fn delete(user: &str) {
        delete_in(SERVICE, user);
    }

    fn delete_in(svc: &str, user: &str) {
        for t in [svc.to_string(), format!("{user}@{svc}")] {
            if read(&t).is_some_and(|(u, _)| u == user) {
                unsafe { CredDeleteW(wide(&t).as_ptr(), CRED_TYPE_GENERIC, 0) };
            }
        }
    }
}

/// Secret Service (gnome-keyring, KWallet...) con los atributos de python-keyring
/// (SecretServiceKeyring): {service, username}, en la colección por defecto.
#[cfg(target_os = "linux")]
mod cred {
    use secret_service::{EncryptionType, blocking::SecretService};
    use std::collections::HashMap;

    const SERVICE: &str = "MoodleDesktop";
    const LEGACY: &str = "FMoodle";

    fn with<T>(f: impl FnOnce(&SecretService) -> Result<T, secret_service::Error>) -> Option<T> {
        let r = SecretService::connect(EncryptionType::Dh).and_then(|ss| f(&ss));
        r.map_err(|e| eprintln!("[WARN] Secret Service: {e}")).ok()
    }

    fn get_in(svc: &str, user: &str) -> Option<String> {
        with(|ss| {
            let found = ss.search_items(HashMap::from([("service", svc), ("username", user)]))?;
            let Some(item) = found.unlocked.first().or(found.locked.first()) else { return Ok(None) };
            item.unlock()?;
            Ok(String::from_utf8(item.get_secret()?).ok())
        })
        .flatten()
    }

    fn delete_in(svc: &str, user: &str) {
        with(|ss| {
            let found = ss.search_items(HashMap::from([("service", svc), ("username", user)]))?;
            for item in found.unlocked.iter().chain(&found.locked) {
                item.delete()?;
            }
            Ok(())
        });
    }

    /// Lee la clave; si solo existe con el nombre viejo (FMoodle), la mueve al nuevo.
    pub fn get(user: &str) -> Option<String> {
        get_in(SERVICE, user).or_else(|| {
            let v = get_in(LEGACY, user)?;
            set(user, &v);
            delete_in(LEGACY, user);
            Some(v)
        })
    }

    pub fn set(user: &str, secret: &str) {
        with(|ss| {
            let attrs = HashMap::from([("application", "Python keyring library"), ("service", SERVICE), ("username", user)]);
            let label = format!("Password for '{user}' on '{SERVICE}'");
            ss.get_default_collection()?.create_item(&label, attrs, secret.as_bytes(), true, "text/plain")?;
            Ok(())
        });
    }

    pub fn delete(user: &str) {
        delete_in(SERVICE, user);
    }
}

#[cfg(test)]
pub use cred::{get as cred_get, set as cred_set, delete as cred_delete};

#[cfg(test)]
mod tests {
    // Interop con python-keyring. Usa una clave descartable, nunca las reales.
    #[test]
    #[ignore]
    fn interop_rust_set() {
        super::cred_set("ZZ_TEST_API_KEY", "rust-ñ-secret");
        assert_eq!(super::cred_get("ZZ_TEST_API_KEY").as_deref(), Some("rust-ñ-secret"));
    }
    #[test]
    #[ignore]
    fn interop_rust_read_python() {
        assert_eq!(super::cred_get("ZZ_PY_API_KEY").as_deref(), Some("py-ñ-secret"));
        super::cred_delete("ZZ_PY_API_KEY");
        assert_eq!(super::cred_get("ZZ_PY_API_KEY"), None);
    }
    /// Requiere ZZ_OLD_API_KEY guardada con el servicio viejo "FMoodle" (desde Python).
    #[test]
    #[ignore]
    fn interop_migra_fmoodle() {
        assert_eq!(super::cred_get("ZZ_OLD_API_KEY").as_deref(), Some("vieja"));
        super::cred_delete("ZZ_OLD_API_KEY");
    }
}
