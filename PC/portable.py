import os

# La bandera de portable tiene que estar antes de importar cualquier módulo de la app.
os.environ["MOODLE_DESKTOP_PORTABLE"] = "1"

import main  # noqa: E402

if __name__ == "__main__":
    main.MainController().run()
