# Moodle Desktop: Python (PySide6) vs Rust (egui) — benchmark

Máquina: Windows 11, 16 hilos, GPU NVIDIA, monitor 1920×1080. Medianas.
Todas las corridas en modo portable (`MOODLE_DESKTOP_PORTABLE=1`): no tocan `%APPDATA%` ni el Credential Manager.

## Resultado

| Métrica | Python | Rust | Ganador |
|---|---|---|---|
| **Alt+Shift+Z → overlay con su contenido en pantalla** | 81–254 ms (según lo que haya en pantalla) | **27–35 ms** | Rust, 3–7× |
| Arranque hasta el tray (onedir instalado) | 522 ms | **222 ms** | Rust, 2,4× |
| Arranque hasta el tray (portable onefile) | 1.907 ms | **222 ms** | Rust, 8,6× |
| Tamaño de distribución | 59,5 MB onefile / 135 MB onedir | **10,0 MB** (un solo .exe) | Rust, 6–13× |
| RAM en reposo, working set (RSS) | 83 MB (onedir) / 92 MB (onefile) | **68 MB** | Rust |
| RAM en reposo, memoria privada | **47 MB** (onedir) / 49 MB (onefile) | 60 MB | **Python** |
| PNG de captura real (≈800 KB) | 64 ms | **36 ms** | Rust, 1,8× |
| PNG de página clara (≈105 KB) | 21 ms | **5,6 ms** | Rust, 3,7× |
| base64 (800 KB) | 2,4 ms | **0,4 ms** | Rust |
| Pista de tema, por la misma vía que Python (decodificar PNG) | 18,6 ms | 10,1 ms | Rust, 1,8× |
| Captura de pantalla (mss vs xcap, ambos GDI) | ~22 ms | ~20 ms | empate |
| Latencia de la IA (red + modelo) | segundos | segundos | sin cambio |

### Lectura honesta

- **Lo que nota el usuario mejora.** El overlay aparece en ~30 ms en vez de 80–250 ms, la app arranca en 0,2 s y el .exe pesa 10 MB.
  La latencia de Python crece con la complejidad de la pantalla, porque codifica el PNG *antes* de mostrar; la de Rust casi no cambia.
  La medí con un observador en otro proceso que graba los píxeles de la ventana hasta que muestran la pantalla final.
  Rust muestra el frame anterior unos 3–6 ms antes de repintar, y eso ya está incluido en la cifra.
  Pero cada consulta tarda **segundos** en la API de la IA, y eso no cambia.
  La espera dominante sigue siendo la misma.
- **La mayor parte de esa ventaja es diseño, no lenguaje.** Rust muestra el overlay apenas captura y codifica el PNG en segundo plano mientras el usuario escribe.
  Además calcula el tema desde los píxeles que ya tiene, en 0,7 ms, en vez de re-decodificar el PNG.
  Si hiciera lo mismo que Python, rondaría los 67 ms, contra 66–108 ms de Python.
  **La versión Python podría adoptar las dos ideas** y bajar mucho su latencia sin reescribirse.
- **Rust no gana en memoria privada.** Los ~60 MB los pone casi todos el driver OpenGL de NVIDIA (`nvoglv64.dll`), que egui/glow carga al crear la ventana.
  Qt usa D3D y sale más barato. El backend wgpu (D3D12) fue mucho peor: 405 MB privados y 729 ms de arranque, así que lo descarté.
- **PNG:** con el backend por defecto (`miniz_oxide`), Rust era *más lento* que PIL: 108 ms contra 64 ms.
  Con `flate2/zlib-rs` (una línea en `Cargo.toml`) pasa a 36 ms, con el mismo tamaño de salida (799 KB contra 803 KB).

**Conclusión:** sí, la versión Rust es mejor en arranque, tamaño y latencia del overlay, y empata o pierde por poco en RAM.
Para el usuario, la diferencia práctica es "la app abre al instante y pesa 10 MB".
Las respuestas no llegan más rápido, porque dependen de la IA.

## Hallazgos colaterales

- **`PC/Releases/FMoodle_Portable.exe` está roto y desactualizado.** Al abrirlo muestra *"module 'main' has no attribute 'run'"* y nunca llega al tray. **Corregido:** la carpeta se quitó del repo; los ejecutables se publican en GitHub Releases.
  Es un build viejo, de la época "FMoodle". El código actual compila bien con `build.py`, y para medir usé `PC/dist/` recién compilado.
- **Python puede mostrar la API key de Gemini.** `requests.raise_for_status()` incluye la URL con `?key=...` en el mensaje de la excepción. **Corregido:** la key ahora va en el header `x-goog-api-key` (test `test_gemini_key_no_va_en_la_url`).
  Ese mensaje termina en `logging.warning` y, si la heurística de respaldo también falla, en el error que se muestra en el overlay.
  El port en Rust no pone la URL en los errores.

## Qué incluye el port en Rust (`rust/`)

Tiene paridad en la ruta de uso en Windows:
- tray con Configuración y Salir, y hotkey global Alt+Shift+Z
- captura del monitor primario y overlay (prompts, proveedor, MCP, Enter/Shift+Enter, Esc), pill de carga y respuesta
- proveedores Gemini, Groq y Nvidia con verificación texto+imagen en paralelo, caché de una semana en memoria y disco, refresco en segundo plano, reintento ante modelo retirado y fallback sticky
- MCP
- configuración en Configuración → General/APIs y Mis Prompts
- modo portable, solo en RAM

Usa los **mismos archivos** (`%APPDATA%\MoodleDesktop\config.json`, `prompts.json`), incluido `MODEL_CACHE` con el mismo fingerprint.
Las API keys van en el Credential Manager con **el mismo esquema que `keyring` de Python**: probé que cada versión lee lo que escribe la otra, con caracteres no ASCII incluidos.
Las dos versiones son intercambiables.

**Quedó afuera**, porque no hace falta para comparar: el auto-updater, el autoinicio con Windows, Linux/Wayland (ScreenCast, evdev), la migración de claves viejas de `config.json` y la extensión de Chrome.
Diferencias visuales: el overlay no es translúcido ni tiene bordes redondeados, y Configuración se muestra en la misma ventana sin marco.

## Cómo reproducir

```sh
cd rust && cargo build --release            # target/release/moodle_desktop.exe (--portable = solo RAM)
cd bench
PY=../PC/.venv/Scripts/python.exe           # venv con requirements.txt + psutil + pyinstaller
# ruta caliente con captura en vivo
../rust/target/release/moodle_desktop.exe --bench 20 ; $PY bench_py.py --runs 20
# mismos píxeles para los dos (justo: el contenido de pantalla cambia el costo del PNG)
../rust/target/release/moodle_desktop.exe --bench 20 fixture_light.png ; $PY bench_fixed.py fixture_light.png 20
# arranque hasta el tray + RAM en reposo
$PY bench_proc.py --name rust --ready tray_icon_app --runs 5 -- ../rust/target/release/moodle_desktop.exe
$PY bench_proc.py --name py --ready TrayIconMessageWindow --runs 5 -- ../PC/dist/MoodleDesktop/MoodleDesktop.exe
# hotkey -> overlay visible y con contenido final (observador externo, sin inyectar teclado)
$PY content_latency.py rust ../rust/target/release/moodle_desktop.exe 8 ; $PY content_latency.py python 8
# smoke test de la GUI Rust (overlay -> Enter -> pill -> respuesta), capturas en shots/
$PY hotkey_rust.py ../rust/target/release/moodle_desktop.exe 3
# diagnóstico: qué ventanas crea cada app y cuándo, y qué DLLs de GPU carga
$PY win_timeline.py ../rust/target/release/moodle_desktop.exe
```

Las cifras de PNG sobre "captura real" salieron de una captura de pantalla que no se versiona porque tenía contenido personal.
`fixture_light.png` es sintético.
