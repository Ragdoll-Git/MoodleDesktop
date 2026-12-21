"""Latencia hotkey -> overlay visible en Rust SIN inyectar teclado: postea WM_HOTKEY a la
ventana oculta de global-hotkey. Guarda capturas del overlay en shots/. Uso: hotkey_rust.py EXE runs"""
import ctypes, ctypes.wintypes as wt, os, subprocess, sys, time, json, statistics, mss
from PIL import Image
u = ctypes.windll.user32; u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
exe, runs = sys.argv[1], int(sys.argv[2])
P = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
def find(pid, cls):
    out = []
    def cb(h, _):
        p = wt.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p))
        c = ctypes.create_unicode_buffer(128); u.GetClassNameW(h, c, 128)
        if p.value == pid and c.value == cls: out.append(h)
        return True
    u.EnumWindows(P(cb), 0); return out[0] if out else None
def rect(h):
    r = wt.RECT(); u.GetWindowRect(h, ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
def shot(h, name):
    l, t, r, b = rect(h)
    with mss.mss() as s:
        g = s.grab({"left": l, "top": t, "width": r - l, "height": b - t})
        Image.frombytes("RGB", g.size, g.bgra, "raw", "BGRX").save(f"shots/{name}.png")
os.makedirs("shots", exist_ok=True)
p = subprocess.Popen([exe], env=dict(os.environ, MOODLE_DESKTOP_PORTABLE="1"))
try:
    while not (hk := find(p.pid, "global_hotkey_app")): time.sleep(0.01)
    main = None
    while not main: main = find(p.pid, "Window Class"); time.sleep(0.01)
    time.sleep(1.5)
    WM_HOTKEY, WM_KEYDOWN, WM_KEYUP = 0x0312, 0x100, 0x101
    lat = []
    for i in range(runs):
        t0 = time.perf_counter(); u.PostMessageW(hk, WM_HOTKEY, 1, 0x5A << 16)
        while not u.IsWindowVisible(main):
            if time.perf_counter() - t0 > 5: raise TimeoutError("no apareció")
            time.sleep(0.0005)
        lat.append((time.perf_counter() - t0) * 1000)
        time.sleep(0.35)
        if i == runs - 1:
            shot(main, "1_overlay")
            u.PostMessageW(main, WM_KEYDOWN, 0x0D, 0x001C0001); u.PostMessageW(main, WM_KEYUP, 0x0D, 0xC01C0001)  # Enter -> enviar
            time.sleep(0.25); shot(main, "2_pill"); print("pill rect", rect(main))
            time.sleep(1.5)
            l, t, r, b = rect(main); cx, cy = (r - l) // 2, (b - t) // 2
            u.PostMessageW(main, 0x200, 0, (cy << 16) | cx); u.PostMessageW(main, 0x201, 1, (cy << 16) | cx); u.PostMessageW(main, 0x202, 0, (cy << 16) | cx)
            time.sleep(0.4); shot(main, "3_answer")
            # tray -> Configuración no se puede postear fácil; abrir settings queda para prueba manual
        else:
            u.PostMessageW(hk, WM_HOTKEY, 1, 0x5A << 16)
            while u.IsWindowVisible(main): time.sleep(0.001)
            time.sleep(0.3)
    print(json.dumps({"impl": "rust", "hotkey_to_visible_ms_median": round(statistics.median(lat), 1), "all": [round(x, 1) for x in lat]}))
finally:
    p.kill()
