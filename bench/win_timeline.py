"""Cuándo aparece cada clase de ventana (y los módulos cargados) de un proceso: valida qué es 'listo'."""
import ctypes, ctypes.wintypes as wt, os, subprocess, sys, time, psutil
u = ctypes.windll.user32
env = dict(os.environ, MOODLE_DESKTOP_PORTABLE="1")
t0 = time.perf_counter(); p = subprocess.Popen(sys.argv[1:], env=env, cwd=os.environ.get("CWD"))
seen = {}
while time.perf_counter() - t0 < 6:
    pids = {p.pid} | {c.pid for c in psutil.Process(p.pid).children(recursive=True)}
    def cb(h, _):
        pid = wt.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(pid))
        if pid.value in pids:
            b = ctypes.create_unicode_buffer(128); u.GetClassNameW(h, b, 128)
            seen.setdefault(b.value, round((time.perf_counter() - t0) * 1000))
        return True
    u.EnumWindows(ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)(cb), 0)
    time.sleep(0.005)
mods = set()
for pid in pids:
    try: mods |= {os.path.basename(m.path).lower() for m in psutil.Process(pid).memory_maps()}
    except Exception: pass
print(sorted(seen.items(), key=lambda kv: kv[1]))
print("gl/gpu dlls:", sorted(m for m in mods if any(k in m for k in ("opengl", "nvoglv", "ig9icd", "atio", "d3d", "dxgi", "nvd3d", "amdxx"))))
for c in psutil.Process(p.pid).children(recursive=True): c.kill()
p.kill()
