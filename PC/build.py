import os
import shutil
import subprocess
import sys


def build():
    here = os.path.dirname(os.path.abspath(__file__))
    os.chdir(here)  # para que funcione aunque se llame desde otra ruta

    print("Limpiando builds anteriores...")
    for d in ("dist", "build"):
        shutil.rmtree(d, ignore_errors=True)

    # PyInstaller del venv si existe (desarrollo local); si no, el del intérprete actual (GitHub Actions).
    venv_pyinstaller = os.path.join(here, ".venv", "Scripts", "pyinstaller.exe")
    pyinstaller = [venv_pyinstaller] if os.path.exists(venv_pyinstaller) else [sys.executable, "-m", "PyInstaller"]
    common = ["--noconfirm", "--windowed", "--add-data", "images;images",
              "--hidden-import", "pynput.keyboard._win32", "--hidden-import", "pynput.mouse._win32",
              "--hidden-import", "keyring.backends", "--hidden-import", "keyring.backends.Windows"]

    for name, mode, script in (("MoodleDesktop", "--onedir", "main.py"),
                               ("MoodleDesktop_Portable", "--onefile", "portable.py")):
        print(f"Compilando {name}.exe ({mode})...")
        subprocess.run([*pyinstaller, mode, "--name", name, *common, script], check=True)

    print("¡Build finalizado con éxito! Revisa la carpeta 'dist/'")


if __name__ == "__main__":
    build()
