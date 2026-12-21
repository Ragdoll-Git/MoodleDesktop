"""Benchmark del hot path de captura del codigo Python real (sin red)."""
import os
os.environ["MOODLE_DESKTOP_PORTABLE"] = "1"  # ANTES de importar PC
import sys, io, json, time, base64, argparse, statistics
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "PC"))
import mss
from PIL import Image
from utils.capture import get_theme_hint_from_image, capture_screen_base64

ap = argparse.ArgumentParser()
ap.add_argument("--runs", type=int, default=20)
a = ap.parse_args()
pc = time.perf_counter
ms = lambda t0: (pc() - t0) * 1000


def once():
    r = {}
    t = pc()
    with mss.mss() as sct:
        s = sct.grab(sct.monitors[1])
        img = Image.frombytes("RGB", s.size, s.bgra, "raw", "BGRX")
    r["capture_ms"] = ms(t)
    t = pc()
    buf = io.BytesIO(); img.save(buf, format="PNG"); raw = buf.getvalue()
    r["png_ms"] = ms(t)
    t = pc()
    b64 = base64.b64encode(raw).decode()
    r["b64_ms"] = ms(t)
    t = pc()
    theme = get_theme_hint_from_image(Image.open(io.BytesIO(base64.b64decode(b64))))
    r["theme_ms"] = ms(t)
    r["total_ms"] = sum(r.values())
    t = pc()
    b = capture_screen_base64()
    get_theme_hint_from_image(Image.open(io.BytesIO(base64.b64decode(b))))
    r["app_path_ms"] = ms(t)
    return r, img.size, len(raw), theme


for _ in range(2):
    once()
rows = [once() for _ in range(a.runs)]
out = {"impl": "python", "width": rows[-1][1][0], "height": rows[-1][1][1],
       "png_bytes": rows[-1][2], "theme": rows[-1][3]}
for k in ["capture_ms", "png_ms", "b64_ms", "theme_ms", "total_ms", "app_path_ms"]:
    out[k] = round(statistics.median(r[0][k] for r in rows), 2)
print(json.dumps(out))
