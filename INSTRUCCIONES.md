# Instrucciones de Uso y Compilación 🛠️

Este documento detalla cómo utilizar, instalar y compilar **Moodle Desktop** desde cero.

---

## 1. Instalación Rápida (Usuarios Finales)

Si solo quieres usar el programa, descárgalo desde [GitHub Releases](https://github.com/Ragdoll-Git/MoodleDesktop/releases/latest) y elige tu versión preferida:

### Opción A: Instalador Persistente (`MoodleDesktop_Installer.exe`)
Ideal para tu computadora personal de uso diario.
1. Ejecuta `MoodleDesktop_Installer.exe`.
2. Sigue el asistente de instalación clásico (Siguiente > Instalar).
3. Una vez instalado, ábrelo: queda en la bandeja del sistema (junto al reloj). Haz clic derecho en su ícono y elige **Configuración**.
4. En la pestaña **General / APIs**, introduce tus API Keys (se guardarán en el *Administrador de Credenciales de Windows*, jamás en texto plano). Si ya usabas la versión anterior (FMoodle), tus claves se recuperan solas.
5. (Opcional) Activa "Iniciar automáticamente con Windows" para que el asistente esté siempre activo al encender tu PC.
6. Usa **Alt+Shift+Z** sobre cualquier pantalla para abrir el asistente. Las actualizaciones se instalan desde la pestaña **Actualizaciones**.

### Opción B: Modo Portable (`MoodleDesktop_Portable.exe`)
Ideal para computadoras de terceros, bibliotecas, oficinas o pendrives.
1. Copia `MoodleDesktop_Portable.exe` a tu pendrive.
2. Ejecútalo. **No pedirá permisos de administrador**.
3. Pon tus API Keys temporalmente en **Configuración** (clic derecho en el ícono de la bandeja).
4. Cuando cierres la ventana, la memoria RAM se vaciará y la PC quedará sin ningún rastro de tus configuraciones o claves.

### Opción C: Extensión de Chrome (`MoodleDesktop_Extension.zip`)
Ideal para usar Moodle Desktop directamente dentro del navegador.
1. Descarga `MoodleDesktop_Extension.zip` desde GitHub Releases y descomprímelo (o usa directamente la carpeta `extension/` del código fuente).
2. Abre Chrome/Edge y ve a `chrome://extensions`.
3. Activa el **Modo de desarrollador** (interruptor en la esquina superior derecha).
4. Pulsa **"Cargar descomprimida"** y selecciona la carpeta descomprimida (la que contiene `manifest.json`).
5. Abre las **Opciones** de la extensión e introduce tus API Keys.

---

## 2. Configuración para Desarrolladores (App de Escritorio)

Si quieres modificar el código de la aplicación de escritorio (carpeta `PC/`), sigue estos pasos.

### Prerrequisitos
* **Python 3.10+** (Recomendado 3.11 o superior).
* Entorno Windows 10 u 11 (Usa la API `winreg` y el `Credential Manager` de Windows).

### Configuración del Entorno Virtual
1. Abre tu terminal (PowerShell o CMD).
2. Clona el repositorio y entra a la carpeta de la app de escritorio:
   ```powershell
   git clone https://github.com/Ragdoll-Git/MoodleDesktop.git
   cd MoodleDesktop/PC
   ```
3. Crea y activa tu entorno virtual (dentro de `PC/`):
   ```powershell
   python -m venv .venv
   .\.venv\Scripts\activate
   ```
4. Instala las dependencias:
   ```powershell
   pip install -r requirements.txt
   ```

### Ejecutar en Desarrollo
Puedes ejecutar las dos versiones directo desde el intérprete:
- **Modo normal:** `python main.py`
- **Modo en RAM (Portable):** `python portable.py`

### Ejecutar los Tests
La carpeta `PC/tests/` contiene una suite de `pytest`: selección y caché de modelos de cada proveedor, que la API key no viaje en la URL, el contrato del modo portable (no escribe a disco ni toca el Almacén de Credenciales), la migración de claves desde FMoodle y el auto-updater. Los tests no hacen llamadas reales a las IAs. Desde `PC/`:
```powershell
pip install -r requirements-dev.txt
pytest
```

---

## 3. Compilación y Empaquetado

Para generar tus propios `.exe`, Moodle Desktop cuenta con un script de compilación inteligente que usa `PyInstaller` encapsulado.

1. Asegúrate de tener tu entorno virtual activo (`.\.venv\Scripts\activate`). `pyinstaller` ya viene en `requirements.txt`.
2. Ejecuta el empaquetador:
   ```powershell
   python build.py
   ```
3. Esto limpiará las builds anteriores y creará una carpeta `PC/dist/` con las nuevas compilaciones, lista para distribuir.

> **Nota:** todos los comandos de esta sección (`pip install`, `python main.py`, `python portable.py`, `python build.py`) se ejecutan desde la carpeta `PC/`.

### Crear un Instalador Profesional
Si deseas generar un instalador con formato asistente (Next > Next > Install), puedes descargar **Inno Setup Compiler**. 
Abre el archivo `PC/inno_setup.iss` con este programa y dale al botón "Compile". Generará el instalador automáticamente en la carpeta `PC/Output/`. *(Nota vital: Debes haber ejecutado `build.py` primero para que se genere la carpeta `PC/dist/`, o de lo contrario Inno Setup lanzará un error de "No files found").*

### Publicar un Release
Los ejecutables **no** se suben al repositorio: los compila GitHub Actions (`.github/workflows/release.yml`).
1. Actualiza `PC/version.py` (y `rust/Cargo.toml`) con la nueva versión y mergea a `main`.
2. Crea y sube el tag sobre `main`:
   ```powershell
   git tag -a MoodleDesktop-v3.9.1 -m "Moodle Desktop 3.9.1"
   git push origin MoodleDesktop-v3.9.1
   ```
3. El workflow corre los tests, compila el portable, el instalador (Inno Setup) y la extensión, y publica el Release. Al quedar como *latest*, el auto-updater se lo ofrece a los usuarios.

---

## 🦀 Versión en Rust (experimental)

La carpeta `rust/` tiene un port de la app de escritorio: tray, `Alt+Shift+Z`, overlay, proveedores con fallback, MCP y Configuración. Usa los mismos archivos de configuración y el mismo formato en el Credential Manager que la versión Python, así que comparten claves. Requiere [Rust](https://rustup.rs) estable.

```powershell
cd rust
cargo build --release
.\target\release\moodle_desktop.exe              # modo normal
.\target\release\moodle_desktop.exe --portable   # solo RAM, como el portable
.\target\release\moodle_desktop.exe --settings   # abre Configuración al iniciar
cargo test --release
```

Todavía no incluye el auto-updater, el autoinicio ni Linux, y no se publica en los Releases. La comparación de rendimiento está en [`bench/RESULTS.md`](bench/RESULTS.md).

---

## 🐧 Linux (desarrollo/pruebas)

`PC/main.py` también corre en Linux: X11 (hotkeys vía `pynput`) y Wayland (hotkeys vía `evdev`, requiere estar en el grupo `input`).

```bash
cd PC
python3 -m venv --system-site-packages .venv
.venv/bin/pip install -r requirements.txt
.venv/bin/python main.py
```

**Captura silenciosa en Wayland (GNOME/Zorin):** se usa el portal ScreenCast/PipeWire, sin flash ni sonido. Necesita `gi` (PyGObject) + GStreamer del sistema (`python3-gi`, `gir1.2-gst-plugins-base-1.0`, `gstreamer1.0-pipewire`), por eso el venv se crea con `--system-site-packages` (o `include-system-site-packages = true` en `.venv/pyvenv.cfg`). Sin `gi` cae al portal de screenshot de GNOME, con flash y sonido.

La primera vez aparece el diálogo de *compartir pantalla*: elige el monitor y acepta. El permiso se guarda (`SCREENCAST_RESTORE_TOKEN` en `~/.config/MoodleDesktop/config.json`) y no vuelve a preguntar.

La app corre en la bandeja del sistema: no abre ventana al iniciar; usa `Alt+Shift+Z` para el overlay.

**Entrada en el menú de apps (opcional):** crear `~/.local/share/applications/moodledesktop.desktop` con `Exec=<repo>/PC/.venv/bin/python3 <repo>/PC/main.py`, `Path=<repo>/PC` e `Icon=<repo>/PC/images/icon128.png`.

---

## 🔄 Selección automática de modelos

Moodle Desktop elige solo el modelo de cada proveedor (Gemini, Groq, Nvidia) y lo mantiene actualizado:

- Lista los modelos del proveedor y prueba los mejores candidatos con una consulta mínima de **texto** y otra de **imagen** (una imagen roja de 32×32). Se queda con el primero que responde bien en menos de 15 s y que realmente ve imágenes.
- El resultado se guarda en `config.json` (`MODEL_CACHE`) durante **1 semana**; mientras tanto no hay llamadas extra. Si cambiás la API key, se vuelve a detectar.
- Al vencer la semana se usa el modelo guardado y se actualiza en segundo plano, sin demorar la respuesta.
- Si una consulta falla porque el modelo ya no existe (404 / "does not exist"), se vuelve a detectar al instante y se reintenta una vez.
- Si la prueba de imagen falla por un error del proveedor (por ejemplo, una caída temporal), el modelo se usa igual sin verificar: no se guarda en la caché y se vuelve a probar en 1 hora. Si de verdad no ve imágenes, la consulta falla con el error real y se pasa al siguiente proveedor.
