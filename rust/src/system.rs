//! Autoinicio y auto-actualización.
use std::path::PathBuf;

const APP_NAME: &str = "MoodleDesktop";
const LATEST_RELEASE: &str = "https://api.github.com/repos/Ragdoll-Git/MoodleDesktop/releases/latest";
/// Asset del release para esta plataforma (lo publica release.yml).
pub const ASSET: &str = if cfg!(windows) { "MoodleDesktop_Rust.exe" } else { "MoodleDesktop_Rust_linux" };

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

// ----------------------------- Autoinicio -----------------------------
// Misma entrada que la versión Python (valor "MoodleDesktop" en Run / MoodleDesktop.desktop):
// activarlo en una versión reemplaza a la otra, así nunca arrancan las dos.

#[cfg(windows)]
mod run_key {
    use windows_sys::Win32::System::Registry::*;
    const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    pub fn get(name: &str) -> Option<String> {
        let mut buf = vec![0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let ok = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as _, &mut size)
        } == 0;
        ok.then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
    }
    pub fn set(name: &str, value: Option<&str>) {
        unsafe {
            match value {
                Some(v) => {
                    let data = wide(v);
                    RegSetKeyValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(name).as_ptr(), REG_SZ, data.as_ptr() as _, (data.len() * 2) as u32);
                }
                None => {
                    RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(name).as_ptr());
                }
            }
        }
    }
}

#[cfg(windows)]
pub fn autostart_enabled() -> bool {
    run_key::get(APP_NAME).is_some_and(|v| v.trim_matches('"') == exe().to_string_lossy())
}
#[cfg(windows)]
pub fn set_autostart(on: bool) {
    run_key::set(APP_NAME, on.then(|| format!("\"{}\"", exe().display())).as_deref());
}

#[cfg(not(windows))]
fn desktop_file() -> PathBuf {
    crate::config::config_root().join("autostart").join(format!("{APP_NAME}.desktop"))
}
#[cfg(not(windows))]
pub fn autostart_enabled() -> bool {
    std::fs::read_to_string(desktop_file()).is_ok_and(|t| t.contains(&*exe().to_string_lossy()))
}
#[cfg(not(windows))]
pub fn set_autostart(on: bool) {
    let f = desktop_file();
    if !on {
        let _ = std::fs::remove_file(f);
        return;
    }
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    let body = format!("[Desktop Entry]\nType=Application\nName={APP_NAME}\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n", exe().display());
    if let Err(e) = std::fs::write(&f, body) {
        eprintln!("[WARN] No se pudo crear {}: {e}", f.display());
    }
}

// ----------------------------- Actualización -----------------------------

/// (mayor, menor, parche) de textos como "MoodleDesktop-v3.10.0" o "3.10".
pub fn parse_version(s: &str) -> (u32, u32, u32) {
    let start = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let mut n = s[start..].split(|c: char| !c.is_ascii_digit()).map(|p| p.parse().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0))
}

/// Some((tag, url del asset)) si el último release es más nuevo que esta versión.
pub fn check() -> Result<Option<(String, String)>, String> {
    let mut r = ureq::get(LATEST_RELEASE).header("User-Agent", "MoodleDesktop-Updater").call().map_err(|e| e.to_string())?;
    let v: serde_json::Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or_default().to_string();
    if parse_version(&tag) <= parse_version(env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let url = v["assets"].as_array().into_iter().flatten()
        .find(|a| a["name"] == ASSET)
        .and_then(|a| a["browser_download_url"].as_str())
        .ok_or(format!("El release {tag} no incluye {ASSET}."))?;
    Ok(Some((tag, url.to_string())))
}

/// Descarga y reemplaza el ejecutable (Windows permite renombrar un .exe en uso) y lanza el nuevo.
/// Después hay que salir de la app.
pub fn install(url: &str) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("La auto-actualización solo funciona en el build de release.".into());
    }
    let mut r = ureq::get(url).header("User-Agent", "MoodleDesktop-Updater").call().map_err(|e| e.to_string())?;
    let bytes = r.body_mut().with_config().limit(256 << 20).read_to_vec().map_err(|e| e.to_string())?;
    let (exe, new, old) = (exe(), exe().with_extension("new"), exe().with_extension("old"));
    let perm = |e: std::io::Error| format!("No se pudo reemplazar el ejecutable ({e}). ¿La carpeta tiene permisos de escritura?");
    std::fs::write(&new, bytes).map_err(perm)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(perm)?;
    }
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(perm)?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe); // deja todo como estaba
        return Err(perm(e));
    }
    let args: Vec<String> = std::env::args().skip(1).filter(|a| a == "--portable").collect();
    std::process::Command::new(&exe).args(args).arg("--after-update").spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Al arrancar: borra el ejecutable viejo y, si venimos de una actualización, espera a que
/// el proceso anterior suelte el hotkey y el ícono del tray.
pub fn after_start() {
    if std::env::args().any(|a| a == "--after-update") {
        // ponytail: espera fija; esperar al PID padre si 2 s no alcanzan en alguna PC.
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    let _ = std::fs::remove_file(exe().with_extension("old"));
}

#[cfg(test)]
mod tests {
    use super::parse_version as v;
    #[test]
    fn versiones() {
        assert_eq!(v("MoodleDesktop-v3.10.0"), (3, 10, 0));
        assert_eq!(v("3.9"), (3, 9, 0));
        assert!(v("MoodleDesktop-v3.10.0") > v("3.9.1"));
        assert_eq!(v("sin versión"), (0, 0, 0));
    }

    /// Con red: el último release se lee bien (hoy 3.10.0, sin asset de Rust: Ok(None) o Err).
    #[test]
    #[ignore]
    fn consulta_github() {
        println!("{:?}", super::check());
    }

    /// Valor descartable en HKCU\...\Run: no toca la entrada real "MoodleDesktop".
    #[cfg(windows)]
    #[test]
    fn registro_run() {
        use super::run_key;
        run_key::set("ZZ_MoodleDesktop_Test", Some("\"C:\\x ñ\\a.exe\""));
        assert_eq!(run_key::get("ZZ_MoodleDesktop_Test").as_deref(), Some("\"C:\\x ñ\\a.exe\""));
        run_key::set("ZZ_MoodleDesktop_Test", None);
        assert_eq!(run_key::get("ZZ_MoodleDesktop_Test"), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn desktop_autostart() {
        let dir = std::env::temp_dir().join(format!("md_autostart_{}", std::process::id()));
        unsafe { std::env::set_var("XDG_CONFIG_HOME", &dir) }; // único test que usa esta variable
        super::set_autostart(true);
        assert!(super::autostart_enabled());
        super::set_autostart(false);
        assert!(!super::autostart_enabled());
        let _ = std::fs::remove_dir_all(dir);
    }
}
