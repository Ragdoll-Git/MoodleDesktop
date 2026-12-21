"""Hotkey -> (a) ventana visible y (b) píxeles = pantalla final, SIN inyectar teclado.
Antes de cada disparo la app queda mostrando la RESPUESTA (contenido viejo distinto del nuevo).
Uso: content_latency.py rust EXE runs | content_latency.py python runs"""
import ctypes, ctypes.wintypes as wt, os, sys, time, json, statistics, threading, subprocess
import mss
u = ctypes.windll.user32; u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
P = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
os.environ["MOODLE_DESKTOP_PORTABLE"] = "1"

def rect(h):
    r = wt.RECT(); u.GetWindowRect(h, ctypes.byref(r)); return r.left, r.top, r.right - r.left, r.bottom - r.top

def measure(trigger, hwnd):
    """Dispara y graba la ventana ~600 ms. Devuelve (ms_visible, ms_contenido_final)."""
    frames, t_vis = [], None
    with mss.MSS() as s:
        t0 = time.perf_counter(); trigger()
        while (t := time.perf_counter() - t0) < 0.6:
            if u.IsWindowVisible(hwnd):
                t_vis = t_vis if t_vis is not None else t
                l, tp, w, h = rect(hwnd)
                if w > 100:
                    g = s.grab({"left": l, "top": tp, "width": w, "height": h}); frames.append((t, g.size, bytes(g.rgb)))
    final = frames[-1]
    def same(a, b):
        if a[1] != b[1]: return False
        d = sum(abs(x - y) for x, y in zip(a[2][::97], b[2][::97])) / (len(a[2][::97]) or 1)
        return d < 2.0   # tolera el cursor que parpadea
    t_ok = final[0]
    for f in reversed(frames):          # primer frame desde el cual ya todo coincide con el final
        if same(f, final): t_ok = f[0]
        else: break
    return t_vis * 1000, t_ok * 1000

def report(impl, res):
    print(json.dumps({"impl": impl, "visible_ms": round(statistics.median(r[0] for r in res), 1),
                      "content_ms": round(statistics.median(r[1] for r in res), 1), "content_all": [round(r[1]) for r in res]}), flush=True)

def find(pid, cls):
    out = []
    def cb(h, _):
        p = wt.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p)); c = ctypes.create_unicode_buffer(64); u.GetClassNameW(h, c, 64)
        if p.value == pid and c.value == cls: out.append(h)
        return True
    u.EnumWindows(P(cb), 0); return out[0] if out else None

if sys.argv[1] == "rust":
    exe, runs = sys.argv[2], int(sys.argv[3])
    p = subprocess.Popen([exe])
    try:
        while not find(p.pid, "tray_icon_app"): time.sleep(0.01)
        time.sleep(1.5); main, hk = find(p.pid, "Window Class"), find(p.pid, "global_hotkey_app")
        hot = lambda: u.PostMessageW(hk, 0x0312, 1, 0x5A << 16)
        res = []
        for i in range(runs + 1):
            r = measure(hot, main)
            if i: res.append(r)
            # dejar la respuesta pintada: Enter -> pill -> click -> respuesta -> ocultar
            u.PostMessageW(main, 0x100, 0x0D, 0x001C0001); u.PostMessageW(main, 0x101, 0x0D, 0xC01C0001); time.sleep(0.4)
            l, t, w, h = rect(main); lp = ((h // 2) << 16) | (w // 2)
            u.PostMessageW(main, 0x201, 1, lp); u.PostMessageW(main, 0x202, 0, lp); time.sleep(0.4)
            hot(); time.sleep(0.4)
        report("rust", res)
    finally:
        p.kill()
elif sys.argv[1] == "python":
    # Observador AFUERA (como con Rust): la app Python corre en un hijo que solo obedece stdin,
    # así el polling de mss no le roba el GIL a la app.
    runs = int(sys.argv[2])
    c = subprocess.Popen([sys.executable, os.path.abspath(__file__), "python-child"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    try:
        hwnd = int(c.stdout.readline()); time.sleep(1.5)
        cmd = lambda w: (c.stdin.write(w + "\n"), c.stdin.flush())
        res = []
        for i in range(runs + 1):
            r = measure(lambda: cmd("hot"), hwnd)
            if i: res.append(r)
            cmd("send"); time.sleep(0.6); cmd("expand"); time.sleep(0.4); cmd("hide"); time.sleep(0.4)
        report("python", res)
    finally:
        c.kill()
else:  # python-child
    pc = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "PC"); sys.path.insert(0, pc); os.chdir(pc)
    import main
    from PySide6.QtCore import QObject, Signal
    class Bus(QObject):
        call = Signal(object)
    bus = Bus(); bus.call.connect(lambda f: f())       # ejecuta f en el hilo de la GUI
    ctrl = main.MainController(); ov = ctrl.overlay
    print(int(ov.winId()), flush=True)
    acts = {"hot": lambda: threading.Thread(target=ctrl.on_activate_hotkey).start(),   # como pynput
            "send": lambda: bus.call.emit(ov.send_question), "expand": lambda: bus.call.emit(ov.expand_from_pill),
            "hide": lambda: bus.call.emit(ov.hide)}
    threading.Thread(target=lambda: [acts[l.strip()]() for l in sys.stdin], daemon=True).start()
    ctrl.run()
