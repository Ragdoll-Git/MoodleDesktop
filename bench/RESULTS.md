# Moodle Desktop: Python (PySide6) vs Rust (egui) — benchmark

Windows 11, 16 hilos, GPU NVIDIA, monitor 1920×1080. Medianas, todo en modo portable (`MOODLE_DESKTOP_PORTABLE=1`).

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

## Veredicto

- **Rust es mejor en lo que se nota:** el overlay aparece en ~30 ms (contra 80–250 ms), arranca en 0,2 s y pesa 10 MB. Las respuestas no llegan antes: dependen de la IA, que tarda segundos.
- **Gran parte de la ventaja es diseño:** Rust muestra el overlay apenas captura y codifica el PNG en segundo plano, y calcula el tema con los píxeles que ya tiene. Haciendo lo mismo que Python rondaría los 67 ms; Python podría adoptar las dos ideas sin reescribirse.
- **En memoria privada gana Python:** casi todos los ~60 MB de Rust son del driver OpenGL de NVIDIA. El backend wgpu (D3D12) fue peor (405 MB, 729 ms de arranque) y se descartó.
- **PNG:** con `miniz_oxide` Rust era más lento que PIL (108 contra 64 ms); con `flate2/zlib-rs` baja a 36 ms con el mismo tamaño de salida.

El port en Rust usa los mismos archivos de configuración (`%APPDATA%\MoodleDesktop\config.json`, `prompts.json`, `MODEL_CACHE`) y el mismo esquema de claves en el Credential Manager que `keyring`, así que las dos versiones son intercambiables.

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
