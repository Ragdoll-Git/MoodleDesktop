# Instrucciones

## 1. Instalar

Descargá lo que necesites de [GitHub Releases](https://github.com/Ragdoll-Git/MoodleDesktop/releases/latest):

- **`MoodleDesktop_Installer.exe`**: instalación normal. Guarda la configuración en `%APPDATA%\MoodleDesktop` y puede iniciar con Windows.
- **`MoodleDesktop_Portable.exe`**: no se instala ni pide permisos de administrador. Todo queda en RAM (ni archivos ni Credential Manager) y se borra al cerrar.
- **`MoodleDesktop_Rust.exe`** / **`MoodleDesktop_Rust_linux`**: la versión en Rust, un solo ejecutable sin instalación (en Linux: `chmod +x MoodleDesktop_Rust_linux`). Ver la sección 4.
- **`MoodleDesktop_Extension.zip`**: descomprimilo, abrí `chrome://extensions`, activá el *Modo de desarrollador*, elegí **Cargar descomprimida** con la carpeta que tiene `manifest.json` y cargá tus claves en las **Opciones** de la extensión.

## 2. Configurar

1. La app queda en la bandeja del sistema. Clic derecho en el ícono → **Configuración**.
2. En **General / APIs** cargá tus API keys (Gemini, Groq y/o Nvidia), activá el autoinicio si querés y ajustá la **Opacidad del overlay** (30–100 %, por defecto 85 %).
3. Usá **Alt+Shift+Z** sobre cualquier pantalla: se abre el overlay con la captura y le escribís la pregunta (Enter envía, Shift+Enter hace salto de línea, Esc cierra).
4. Las actualizaciones se instalan desde la pestaña **Actualizaciones**.

**MCP:** en Configuración indicás la URL de tu servidor (por ejemplo `http://10.0.0.5:8080`); la app le hace un POST HTTP, así que no hace falta Docker ni nada instalado localmente.

### Selección automática de modelos

Para cada proveedor, la app lista sus modelos y prueba los mejores con una consulta de texto y otra de imagen; se queda con el primero que responde bien en menos de 15 s. El resultado se guarda una semana en `config.json` (`MODEL_CACHE`) y se renueva en segundo plano. Si cambiás la key o el modelo deja de existir, se vuelve a detectar al instante. Si la prueba de imagen falla por una caída del proveedor, se usa el modelo sin verificar y se reintenta en 1 hora.

## 3. Desarrollo (`PC/`)

Requiere Python 3.10+ (recomendado 3.11) y Windows 10/11. Todos los comandos se corren desde `PC/`:

```powershell
git clone https://github.com/Ragdoll-Git/MoodleDesktop.git
cd MoodleDesktop/PC
python -m venv .venv
.\.venv\Scripts\activate
pip install -r requirements-dev.txt   # incluye requirements.txt, pytest y pyinstaller

python main.py        # modo normal
python portable.py    # modo portable (solo RAM)
pytest                # tests: no llaman a las IAs reales
python build.py       # compila en PC/dist/
```

Para el instalador, abrí `PC/inno_setup.iss` con Inno Setup 6 y compilá (antes corré `build.py`); queda en `PC/Output/`.

### Publicar un release

Los `.exe` no se versionan: los compila GitHub Actions (`.github/workflows/release.yml`).

1. Subí la versión en `PC/version.py`, `rust/Cargo.toml` y `extension/manifest.json`, y mergeá a `main`.
2. Creá y subí el tag:
   ```powershell
   git tag -a MoodleDesktop-v3.10.0 -m "Moodle Desktop 3.10.0"
   git push origin MoodleDesktop-v3.10.0
   ```
3. El workflow corre los tests, compila portable, instalador y extensión, y publica el Release. Al quedar como *latest*, el auto-updater se lo ofrece a todos los usuarios.

## 4. Versión Rust

La app ya fue portada a Rust, para Windows y Linux: tray, Alt+Shift+Z, overlay translúcido con el slider de opacidad, proveedores con fallback, MCP, Configuración, autoinicio y auto-actualización (pestaña **Actualizaciones**: descarga el ejecutable nuevo del último release y lo reemplaza). Comparte configuración, claves y la entrada de autoinicio con la versión Python, así que nunca arrancan las dos. Para compilarla hace falta [Rust](https://rustup.rs) estable.

```powershell
cd rust
cargo build --release
.\target\release\moodle_desktop.exe              # normal
.\target\release\moodle_desktop.exe --portable   # solo RAM
.\target\release\moodle_desktop.exe --settings   # abre Configuración al iniciar
cargo test --release
```

**En Linux** (X11 o Wayland):

- Compilar requiere `pkg-config clang libxcb1-dev libxrandr-dev libdbus-1-dev libpipewire-0.3-dev libwayland-dev libegl-dev libgbm-dev libxkbcommon-dev`. Para ejecutar alcanza con un escritorio normal (en X11 también `libxkbcommon-x11-0`).
- Hotkey: en X11 funciona directo; en Wayland se lee el teclado con evdev, así que tu usuario tiene que estar en el grupo `input` (`sudo usermod -aG input $USER` y volver a iniciar sesión).
- Captura: en Wayland usa el portal de screenshot (GNOME, KDE) o el protocolo de wlroots (Sway, Hyprland). Si el escritorio no permite capturar, el overlay muestra el error.
- Claves: en el Secret Service (gnome-keyring, KWallet), con el mismo formato que `keyring` de Python.
- Tray: por StatusNotifierItem (KDE, y GNOME con la extensión AppIndicator). Sin bandeja, Configuración se abre al iniciar.

## 5. Versión Python en Linux (pruebas)

`PC/main.py` corre en X11 (hotkey con `pynput`) y Wayland (hotkey con `evdev`; tu usuario tiene que estar en el grupo `input`).

```bash
cd PC
python3 -m venv --system-site-packages .venv
.venv/bin/pip install -r requirements.txt
.venv/bin/python main.py
```

En Wayland (GNOME/Zorin) la captura silenciosa usa el portal ScreenCast/PipeWire y necesita `python3-gi`, `gir1.2-gst-plugins-base-1.0` y `gstreamer1.0-pipewire` (por eso el venv usa `--system-site-packages`). Sin `gi` usa el portal de screenshot, con flash y sonido. La primera vez elegís el monitor en el diálogo de compartir pantalla; el permiso queda guardado en `~/.config/MoodleDesktop/config.json`.

Para tenerla en el menú de apps, creá `~/.local/share/applications/moodledesktop.desktop` con `Exec=<repo>/PC/.venv/bin/python3 <repo>/PC/main.py`, `Path=<repo>/PC` e `Icon=<repo>/PC/images/icon128.png`.
