"""OVERLAY_OPACITY: default 85, se guarda desde Configuración y lo aplica el overlay."""
import os

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import pytest
from PySide6.QtWidgets import QApplication, QMessageBox

import utils.config as cfgmod
from utils.config import ConfigManager, config_manager, overlay_opacity


@pytest.fixture
def app():
    return QApplication.instance() or QApplication([])


def test_default_y_clamp(monkeypatch):
    assert cfgmod.DEFAULT_CONFIG["OVERLAY_OPACITY"] == 85
    monkeypatch.setitem(config_manager.config, "OVERLAY_OPACITY", 5)
    assert overlay_opacity() == 30
    monkeypatch.setitem(config_manager.config, "OVERLAY_OPACITY", "basura")
    assert overlay_opacity() == 85


def test_se_persiste_en_modo_instalado(tmp_path, monkeypatch):
    monkeypatch.delenv("MOODLE_DESKTOP_PORTABLE", raising=False)
    monkeypatch.setenv("APPDATA", str(tmp_path))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path))
    cm = ConfigManager()
    assert cm.get("OVERLAY_OPACITY") == 85
    cm.set("OVERLAY_OPACITY", 60)
    assert ConfigManager().get("OVERLAY_OPACITY") == 60


def test_slider_guarda_y_overlay_aplica(app, monkeypatch):
    from ui.settings import SettingsWindow
    from ui.overlay import OverlayWindow
    from core.providers import _RED_PNG_B64

    monkeypatch.setitem(config_manager.config, "OVERLAY_OPACITY", 85)
    monkeypatch.setattr(QMessageBox, "information", lambda *a, **k: None)
    win = SettingsWindow()
    assert win.opacity_slider.value() == 85
    win.opacity_slider.setValue(50)
    assert win.opacity_label.text() == "Opacidad del overlay: 50%"
    win.save_all_settings()
    assert config_manager.get("OVERLAY_OPACITY") == 50

    overlay = OverlayWindow()
    overlay.show_for_capture(_RED_PNG_B64)
    assert abs(overlay.windowOpacity() - 0.5) < 0.01
    overlay.hide()
