_COLORS = {
    "light": dict(bg="rgba(255, 255, 255, 220)", border="rgba(200, 200, 200, 150)", label="#1f2937",
                  text="#1f2937", input_bg="rgba(255, 255, 255, 180)", input_border="#d1d5db",
                  focus="#3b82f6", ctl_border="rgba(128, 128, 128, 0.4)", ctl_hover="rgba(0, 0, 0, 0.05)",
                  combo_bg="rgba(255, 255, 255, 200)"),
    "dark": dict(bg="rgba(30, 30, 30, 220)", border="rgba(80, 80, 80, 150)", label="#e5e7eb",
                 text="#f9fafb", input_bg="rgba(40, 40, 40, 180)", input_border="#4b5563",
                 focus="#60a5fa", ctl_border="rgba(200, 200, 200, 0.4)", ctl_hover="rgba(255, 255, 255, 0.1)",
                 combo_bg="rgba(40, 40, 40, 200)"),
}

_QSS = """
QWidget#MainWidget {{ background-color: {bg}; border-radius: 12px; border: 1px solid {border}; }}
QLabel {{ color: {label}; font-family: 'Segoe UI', Tahoma, sans-serif; }}
QTextEdit {{ background-color: {input_bg}; border: 1px solid {input_border}; border-radius: 6px; padding: 8px;
            color: {text}; font-family: 'Segoe UI', Tahoma, sans-serif; }}
QTextEdit:focus {{ border: 2px solid {focus}; }}
QPushButton {{ background-color: #3b82f6; color: white; border: none; border-radius: 6px; padding: 8px 16px;
              font-weight: bold; }}
QPushButton:hover {{ background-color: #2563eb; }}
QPushButton#WindowControlBtn {{ background-color: transparent; color: {text}; border: 1px solid {ctl_border};
                               border-radius: 4px; padding: 0px; }}
QPushButton#WindowControlBtn:hover {{ background-color: {ctl_hover}; }}
QComboBox {{ background-color: {combo_bg}; border: 1px solid {input_border}; border-radius: 4px; padding: 4px;
            color: {text}; }}
QCheckBox {{ color: {label}; font-weight: bold; }}
"""


def get_stylesheet(theme: str) -> str:
    """QSS translúcido (estilo glassmorphism) para 'light' o 'dark' (cualquier otro valor = dark)."""
    return _QSS.format(**_COLORS["light" if theme == "light" else "dark"])
