from PySide6.QtWidgets import (
    QWidget, QVBoxLayout, QHBoxLayout, QTextEdit, QPushButton, QComboBox, QCheckBox, QLabel, QScrollArea, QApplication
)
from PySide6.QtCore import Qt, QThread, Signal, QTimer
from PySide6.QtGui import QKeyEvent

import base64
import io
from PIL import Image
from utils.config import config_manager, overlay_opacity
from utils.capture import get_screen_theme_hint, get_theme_hint_from_image
from ui.theme import get_stylesheet
from core.providers import process_question

class WorkerThread(QThread):
    finished = Signal(str, str) # result, model
    error = Signal(str)

    def __init__(self, question, base64_image, provider, use_mcp):
        super().__init__()
        self.question = question
        self.base64_image = base64_image
        self.provider = provider
        self.use_mcp = use_mcp

    def run(self):
        try:
            ans, mod = process_question(self.question, self.base64_image, self.provider, self.use_mcp)
            self.finished.emit(ans, mod)
        except Exception as e:
            self.error.emit(str(e))

class OverlayWindow(QWidget):
    def __init__(self):
        super().__init__()
        # Frameless, Always on Top, Tool (no taskbar icon)
        self.setWindowFlags(Qt.WindowType.FramelessWindowHint | Qt.WindowType.WindowStaysOnTopHint | Qt.WindowType.Tool)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        
        self.base64_image = None
        self.setup_ui()
        # Tema inicial fijo: capturar al arrancar dispara flash/sonido; show_for_capture lo recalcula.
        self.setStyleSheet(get_stylesheet('dark'))

    def setup_ui(self):
        self.setObjectName("MainWidget")
        layout = QVBoxLayout(self)
        layout.setContentsMargins(15, 15, 15, 15)
        layout.setSpacing(10)

        header_layout = QHBoxLayout()
        self.prompt_select = QComboBox()
        self.refresh_prompts()
        self.prompt_select.currentIndexChanged.connect(self.on_prompt_selected)

        self.provider_select = QComboBox()
        self.provider_select.addItems(["gemini", "groq", "nvidia"])
        self.provider_select.setCurrentText(config_manager.get("preferredProvider", "gemini"))
        self.provider_select.currentTextChanged.connect(
            lambda t: config_manager.set("preferredProvider", t))

        self.mcp_checkbox = QCheckBox("MCP")
        self.mcp_checkbox.setChecked(config_manager.get("MCP_ENABLED", False))

        self.minimize_btn, self.close_btn = QPushButton("—"), QPushButton("✕")
        for btn in (self.minimize_btn, self.close_btn):  # ponytail: los dos solo ocultan
            btn.setObjectName("WindowControlBtn")
            btn.setFixedSize(28, 28)
            btn.clicked.connect(self.hide)

        for w in (self.prompt_select, self.provider_select, self.mcp_checkbox):
            header_layout.addWidget(w)
        header_layout.addStretch()
        header_layout.addWidget(self.minimize_btn)
        header_layout.addWidget(self.close_btn)

        input_layout = QHBoxLayout()
        self.input_box = QTextEdit()
        self.input_box.setPlaceholderText("Escribe tu pregunta... (Shift+Enter para nueva línea, Enter para enviar)")
        self.input_box.setFixedHeight(60)
        self.input_box.installEventFilter(self)  # Enter envía

        self.send_btn = QPushButton("➤")
        self.send_btn.setFixedSize(40, 40)
        self.send_btn.clicked.connect(self.send_question)
        input_layout.addWidget(self.input_box)
        input_layout.addWidget(self.send_btn)

        self.scroll_area = QScrollArea()
        self.scroll_area.setWidgetResizable(True)
        self.scroll_area.setFrameShape(QScrollArea.Shape.NoFrame)
        self.scroll_area.setStyleSheet("background-color: transparent;")
        self.output_label = QLabel("Esperando pregunta...")
        self.output_label.setWordWrap(True)
        self.output_label.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
        self.scroll_area.setWidget(self.output_label)
        self.scroll_area.hide()

        layout.addLayout(header_layout)
        layout.addLayout(input_layout)
        layout.addWidget(self.scroll_area)

        # "Pill" del modo minimizado mientras carga la respuesta
        self.pill_indicator = QPushButton("⛶")
        self.pill_indicator.setFixedSize(32, 32)
        self.pill_indicator.setObjectName("PillIndicator")
        self.pill_indicator.setCursor(Qt.CursorShape.PointingHandCursor)
        self.pill_indicator.clicked.connect(self.expand_from_pill)
        self.pill_indicator.hide()
        layout.addWidget(self.pill_indicator, alignment=Qt.AlignmentFlag.AlignCenter)

        self._pending_response = None
        self._is_error_response = False
        self.resize(400, 150)

    def eventFilter(self, obj, event):
        if obj is self.input_box and event.type() == QKeyEvent.Type.KeyPress:
            if event.key() in (Qt.Key.Key_Return, Qt.Key.Key_Enter):
                if event.modifiers() & Qt.KeyboardModifier.ShiftModifier:
                    return False  # Shift+Enter: nueva línea
                self.send_question()
                return True
        return super().eventFilter(obj, event)

    def keyPressEvent(self, event: QKeyEvent):
        if event.key() == Qt.Key.Key_Escape:
            self.hide()
        else:
            super().keyPressEvent(event)

    def on_prompt_selected(self, index):
        text = self.prompt_select.itemData(index)
        if text:
            self.input_box.setText(text)
            self.input_box.setFocus()

    def send_question(self):
        q = self.input_box.toPlainText().strip()
        if not q:
            return
        if not self.base64_image:
            self.show_message("Error: No hay captura de pantalla en memoria.", is_error=True)
            return

        provider = self.provider_select.currentText()
        self._show_loading_pill(provider)
        self._set_busy(True)
        self.worker = WorkerThread(q, self.base64_image, provider, self.mcp_checkbox.isChecked())
        self.worker.finished.connect(self.on_result)
        self.worker.error.connect(self.on_error)
        self.worker.start()

    def _set_busy(self, busy):
        self.send_btn.setEnabled(not busy)
        self.input_box.setEnabled(not busy)

    def on_result(self, ans, mod):
        self._set_busy(False)
        self.input_box.clear()
        self._show_pill_ready(f"[{mod}]\n\n{ans}", False)

    def on_error(self, err_msg):
        self._set_busy(False)
        self._show_pill_ready(f"Error: {err_msg}", True)

    def set_input_visible(self, visible):
        for w in (self.prompt_select, self.provider_select, self.mcp_checkbox, self.input_box, self.send_btn):
            w.setVisible(visible)

    def _style_pill(self, text, tooltip, color, hover_color):
        self.pill_indicator.setText(text)
        self.pill_indicator.setToolTip(tooltip)
        self.pill_indicator.setStyleSheet(
            f"QPushButton {{ background-color: rgba(240, 240, 240, 200); color: {color};"
            " border: 1px solid rgba(200, 200, 200, 150); border-radius: 16px;"
            " font-size: 16px; font-family: 'Segoe UI Symbol', 'Segoe UI'; }"
            f" QPushButton:hover {{ background-color: rgba(230, 230, 230, 220); color: {hover_color}; }}")

    def _show_loading_pill(self, provider=""):
        """Minimiza el overlay a un pill de carga en la esquina inferior izquierda."""
        self._pending_response = None
        self.set_input_visible(False)
        self.scroll_area.hide()
        self.minimize_btn.hide()
        self.close_btn.hide()
        self._style_pill("○", f"Analizando con {provider}...", "#888", "#555")
        self.pill_indicator.show()
        self.resize(44, 44)
        self.move(12, QApplication.primaryScreen().availableGeometry().height() - 56)
        self.show()

    def _show_pill_ready(self, response, is_error):
        self._pending_response, self._is_error_response = response, is_error
        self._style_pill("●", "Respuesta lista — Click para ver", "#333", "#111")

    def _reposition_bottom_center(self):
        """Move the window to bottom-center of the available screen area."""
        screen = QApplication.primaryScreen().availableGeometry()
        x = screen.x() + (screen.width() - self.width()) // 2
        y = screen.y() + screen.height() - self.height() - 20
        self.move(x, y)

    def expand_from_pill(self):
        if self._pending_response:
            self.pill_indicator.hide()
            self.show_message(self._pending_response, self._is_error_response)

    def show_message(self, text, is_error=False):
        self.scroll_area.show()
        self.output_label.setStyleSheet("color: #ef4444; font-weight: bold;" if is_error else "")
        self.output_label.setText(text)
        self.set_input_visible(False)
        self.close_btn.show()
        self.resize(400, 150)
        QTimer.singleShot(50, self._reposition_bottom_center)

    def refresh_prompts(self):
        self.prompt_select.blockSignals(True)
        self.prompt_select.clear()
        self.prompt_select.addItem("Prompt...", "")
        for p in config_manager.get("CUSTOM_PROMPTS", []):
            self.prompt_select.addItem(p["title"], p["text"])
        self.prompt_select.blockSignals(False)

    def show_for_capture(self, b64_img):
        self.refresh_prompts()
        self.base64_image = b64_img
        self.setWindowOpacity(overlay_opacity() / 100)
        # Tema a partir de la captura ya hecha (evita una segunda captura).
        try:
            img = Image.open(io.BytesIO(base64.b64decode(b64_img)))
            theme_hint = get_theme_hint_from_image(img)
        except Exception:
            theme_hint = get_screen_theme_hint()
        self.setStyleSheet(get_stylesheet(theme_hint))

        self._pending_response = None
        self.pill_indicator.hide()
        self.scroll_area.hide()
        self.set_input_visible(True)
        self.minimize_btn.show()
        self.close_btn.show()
        self.resize(400, 150)
        self.input_box.clear()

        if self.prompt_select.count() > 1:
            self.prompt_select.setCurrentIndex(1)

        self.show()
        self.activateWindow()
        self.input_box.setFocus()
        # En Wayland move() antes de show() se ignora: reposicionamos cuando el compositor ya ubicó la ventana.
        QTimer.singleShot(50, self._reposition_bottom_center)
