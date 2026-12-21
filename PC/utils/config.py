import os
import sys
import json
import keyring

def get_resource_path(relative_path):
    """Resuelve la ruta a un recurso empaquetado (PyInstaller) o en desarrollo."""
    base = sys._MEIPASS if getattr(sys, 'frozen', False) else os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    return os.path.join(base, relative_path)

CONFIG_FILE = "config.json"
PROMPTS_FILE = "prompts.json"
SERVICE_NAME = "MoodleDesktop"
LEGACY_SERVICE_NAME = "FMoodle"

DEFAULT_CONFIG = {
    "MCP_ENABLED": False,
    "MCP_MODE": "local",
    "MCP_URL": "",
    "preferredProvider": "gemini",
    "OVERLAY_OPACITY": 85,  # % (30-100), compartido con la versión Rust
}

DEFAULT_PROMPTS = [
    {
        "title": "Contenido de pantalla",
        "text": "Necesito que analices el contenido de pantalla, y respondas la pregunta que esta ahi dentro, mirando las opciones multiple choice, datos, y contexto que te doy. Responde de forma concisa y clara con la letra de la respuesta correcta o las opciones a marcar correctas o la respuesta escrita. Despues da una breve explicacion de tu respuesta pero abajo de la respuesta corta. No incluyas el texto de la pregunta, ni nada de eso, solo la respuesta, y abajo la explicacion si queres."
    }
]

class ConfigManager:
    def __init__(self, config_path=CONFIG_FILE, prompts_path=PROMPTS_FILE):
        self.is_portable = os.environ.get("MOODLE_DESKTOP_PORTABLE") == "1"
        if not self.is_portable:
            if sys.platform == "win32":
                appdata_dir = os.environ.get("APPDATA") or os.path.join(os.path.expanduser("~"), "AppData", "Roaming")
            else:
                appdata_dir = os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config")
            base_dir = os.path.join(appdata_dir, SERVICE_NAME)
            os.makedirs(base_dir, exist_ok=True)
            self.config_path = os.path.join(base_dir, config_path)
            self.prompts_path = os.path.join(base_dir, prompts_path)
        else:
            self.config_path = config_path
            self.prompts_path = prompts_path

        self.portable_secrets = {}
        data = self._load(self.config_path, DEFAULT_CONFIG)
        self.config = {**DEFAULT_CONFIG, **(data if isinstance(data, dict) else {})}
        self.prompts = self._load(self.prompts_path, DEFAULT_PROMPTS)
        if not self.is_portable:
            self._migrate_old_keys()

    def _migrate_old_keys(self):
        # Si había claves en el viejo config.json, las pasamos a keyring y las borramos del json
        migrated = False
        for key in ["GEMINI_API_KEY", "GROQ_API_KEY", "OPENAI_API_KEY", "CLAUDE_API_KEY", "NVIDIA_API_KEY"]:
            if key in self.config:
                val = self.config[key]
                if val:
                    keyring.set_password(SERVICE_NAME, key, val)
                del self.config[key]
                migrated = True
                
        if "CUSTOM_PROMPTS" in self.config:
            self.prompts = self.config["CUSTOM_PROMPTS"]
            self.save_prompts(self.prompts)
            del self.config["CUSTOM_PROMPTS"]
            migrated = True
            
        if migrated:
            self.save_config()

    def _load(self, path, default):
        if self.is_portable:
            return default.copy()
        if not os.path.exists(path):
            self._write(path, default)
            return default.copy()
        try:
            with open(path, "r", encoding="utf-8") as f:
                return json.load(f)
        except Exception:
            return default.copy()

    def _write(self, path, data):
        if self.is_portable:
            return
        try:
            with open(path, "w", encoding="utf-8") as f:
                json.dump(data, f, indent=4, ensure_ascii=False)
        except PermissionError:
            print(f"[WARN] No se pudo guardar en: {path}")

    def save_config(self):
        self._write(self.config_path, self.config)

    def save_prompts(self, prompts):
        self.prompts = prompts
        self._write(self.prompts_path, prompts)

    def get(self, key, default=None):
        if key.endswith("_API_KEY"):
            if self.is_portable:
                return self.portable_secrets.get(key, default)
            val = keyring.get_password(SERVICE_NAME, key)
            if val is None:
                # Claves guardadas antes del rename FMoodle -> MoodleDesktop: se mueven al nombre nuevo.
                val = keyring.get_password(LEGACY_SERVICE_NAME, key)
                if val is not None:
                    keyring.set_password(SERVICE_NAME, key, val)
                    try:
                        keyring.delete_password(LEGACY_SERVICE_NAME, key)
                    except keyring.errors.PasswordDeleteError:
                        pass
            return val if val is not None else default
        elif key == "CUSTOM_PROMPTS":
            return self.prompts
        return self.config.get(key, default)

    def set(self, key, value):
        if key.endswith("_API_KEY"):
            if self.is_portable:
                self.portable_secrets[key] = value
                return
            if value:
                keyring.set_password(SERVICE_NAME, key, value)
            else:
                try:
                    keyring.delete_password(SERVICE_NAME, key)
                except keyring.errors.PasswordDeleteError:
                    pass
        elif key == "CUSTOM_PROMPTS":
            self.save_prompts(value)
        else:
            self.config[key] = value
            self.save_config()

config_manager = ConfigManager()


def overlay_opacity():
    """OVERLAY_OPACITY como entero 30-100 (la config la comparte con Rust: puede venir cualquier cosa)."""
    try:
        return max(30, min(100, int(config_manager.get("OVERLAY_OPACITY", 85))))
    except (TypeError, ValueError):
        return 85
