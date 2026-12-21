"""Codificación PNG/base64 + tema sobre una imagen FIJA (mismos píxeles que el --bench de Rust)."""
import os, sys, io, json, base64, time, statistics
os.environ["MOODLE_DESKTOP_PORTABLE"] = "1"
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "PC"))
from PIL import Image
from utils.capture import get_theme_hint_from_image

src = Image.open(sys.argv[1]).convert("RGB")
runs = int(sys.argv[2]) if len(sys.argv) > 2 else 20
png_t, b64_t, th_t = [], [], []
for i in range(runs + 2):
    t = time.perf_counter(); buf = io.BytesIO(); src.save(buf, format="PNG"); png = buf.getvalue(); p = time.perf_counter() - t
    t = time.perf_counter(); b64 = base64.b64encode(png).decode(); b = time.perf_counter() - t
    t = time.perf_counter(); theme = get_theme_hint_from_image(Image.open(io.BytesIO(base64.b64decode(b64)))); th = time.perf_counter() - t
    if i >= 2:
        png_t.append(p * 1000); b64_t.append(b * 1000); th_t.append(th * 1000)
m = statistics.median
print(json.dumps({"impl": "python", "png_bytes": len(png), "theme": theme, "png_ms": round(m(png_t), 2),
                  "b64_ms": round(m(b64_t), 2), "theme_decode_ms": round(m(th_t), 2)}))
