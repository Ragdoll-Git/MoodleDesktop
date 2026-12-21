# Moodle Desktop

Asistente de IA de escritorio para Windows y Linux pensado para estudiar en Moodle y plataformas similares: apretás **Alt+Shift+Z**, la app captura la pantalla y le preguntás a la IA sobre lo que estás viendo.

- **Varios proveedores con fallback:** Gemini, Groq y Nvidia. Elige solo un modelo multimodal de cada uno y, si uno falla, pasa al siguiente.
- **Claves seguras:** se guardan en el Administrador de Credenciales de Windows (o el Secret Service en Linux), nunca en texto plano ni en la URL. Las de la versión anterior (FMoodle) se migran solas.
- **Overlay translúcido:** la opacidad se ajusta con un slider en Configuración.
- **MCP:** puede sumar contexto de un servidor MCP (HTTP) local o remoto.
- **Portable:** un solo `.exe` que funciona solo en RAM y no deja rastros en el disco.
- **Autoinicio y auto-actualización** desde Configuración.
- **Extensión de Chrome/Edge** con la misma idea dentro del navegador (Gemini, Groq, ChatGPT y Claude).

**La app ya fue portada a Rust** (`rust/`), para Windows y Linux, con las mismas funciones (autoinicio y auto-actualización incluidos): un solo ejecutable de ~10 MB que abre en ~0,2 s y muestra el overlay en ~30 ms (contra ~0,5–1,9 s y 80–250 ms en Python). Comparte configuración y claves con la versión Python.

## Descarga

Instalador, portable, versión Rust (Windows y Linux) y extensión están en [GitHub Releases](https://github.com/Ragdoll-Git/MoodleDesktop/releases/latest). Cómo instalarlos, configurarlos y compilar desde el código: **[INSTRUCCIONES.md](INSTRUCCIONES.md)**.

## Estructura

| Carpeta | Contenido |
|---|---|
| `PC/` | App de escritorio (Python/PySide6): `core/` proveedores y MCP, `ui/` overlay y Configuración, `utils/` config, captura y autoinicio, `tests/` |
| `rust/` | Versión en Rust para Windows y Linux (`eframe`/`egui`) |
| `extension/` | Extensión de Chrome (Manifest V3) |
