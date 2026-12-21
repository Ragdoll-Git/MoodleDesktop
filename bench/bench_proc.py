"""Arranque + memoria idle de un proceso GUI/tray. Uso: bench_proc.py --name N --runs 5 [--cwd D] -- cmd..."""
import os, sys, json, time, argparse, subprocess, statistics, ctypes
from ctypes import wintypes
import psutil

ap = argparse.ArgumentParser()
ap.add_argument("--name", required=True)
ap.add_argument("--runs", type=int, default=5)
ap.add_argument("--cwd")
ap.add_argument("--ready", help="listo = aparece una ventana cuya clase contiene esto (p. ej. la del tray)")
ap.add_argument("cmd", nargs=argparse.REMAINDER)
a = ap.parse_args()
cmd = a.cmd[1:] if a.cmd and a.cmd[0] == "--" else a.cmd

u32 = ctypes.windll.user32
IGNORE = {"IME", "MSCTFIME UI", "Default IME"}
WNDENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


def has_window(pids):
    found = []

    def cb(hwnd, _):
        pid = wintypes.DWORD()
        u32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value in pids:
            buf = ctypes.create_unicode_buffer(256)
            u32.GetClassNameW(hwnd, buf, 256)
            if buf.value not in IGNORE and (not a.ready or a.ready in buf.value):
                found.append(hwnd)
                return False
        return True

    u32.EnumWindows(WNDENUMPROC(cb), 0)
    return bool(found)


def tree(p):
    try:
        return [p] + p.children(recursive=True)
    except psutil.Error:
        return [p]


def kill(p):
    ps = tree(p)
    for x in reversed(ps):
        try: x.kill()
        except psutil.Error: pass
    psutil.wait_procs(ps, timeout=10)


env = dict(os.environ, MOODLE_DESKTOP_PORTABLE="1")
st, rss, prv, nprocs = [], [], [], 0
for i in range(a.runs):
    if i: time.sleep(2)
    t0 = time.perf_counter()
    proc = subprocess.Popen(cmd, cwd=a.cwd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    p = psutil.Process(proc.pid)
    try:
        while True:
            if time.perf_counter() - t0 > 60:
                raise TimeoutError("sin ventana en 60 s")
            if proc.poll() is not None:
                raise RuntimeError(f"el proceso termino (code {proc.returncode})")
            if has_window({x.pid for x in tree(p)}):
                break
            time.sleep(0.01)
        st.append((time.perf_counter() - t0) * 1000)
        time.sleep(8)
        r = pv = 0
        ps = tree(p)
        for x in ps:
            try:
                r += x.memory_info().rss
                m = x.memory_full_info()
                pv += getattr(m, "private", None) or getattr(m, "uss", 0)
            except psutil.Error:
                pass
        rss.append(r / 2**20); prv.append(pv / 2**20); nprocs = len(ps)
    finally:
        kill(p)
print(json.dumps({"name": a.name, "startup_ms_median": round(statistics.median(st), 1),
                  "startup_ms_all": [round(x, 1) for x in st],
                  "rss_mb_median": round(statistics.median(rss), 1),
                  "private_mb_median": round(statistics.median(prv), 1), "procs": nprocs}))
