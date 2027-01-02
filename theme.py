"""Estilo limpio tipo app de Mac, en modo claro u oscuro según la computadora."""

from __future__ import annotations

from PySide6.QtCore import Qt

from icons import asset

LIGHT = dict(bg="#f3f3f4", panel="#ffffff", raised="#ececee", border="#d7d7db", text="#18181b", sub="#5f5f68",
             btn="#ffffff", btn_hover="#efeff1", btn_press="#e2e2e6", accent="#0a6cf5",
             danger="#d92d20", ok="#1a9f4b", field="#ffffff", meter_bg="#e3e3e7", video="#0d0d0f")
DARK = dict(bg="#151517", panel="#1d1d20", raised="#27272b", border="#34343a", text="#ececef", sub="#9a9aa3",
            btn="#2b2b30", btn_hover="#35353b", btn_press="#222226", accent="#4c9aff",
            danger="#ff5b4f", ok="#3fcf6e", field="#19191c", meter_bg="#2f2f35", video="#0d0d0f")


def is_dark(app) -> bool:
    try:
        return app.styleHints().colorScheme() == Qt.ColorScheme.Dark
    except Exception:
        return app.palette().window().color().lightness() < 128


# Diseño «Liquid Glass» (modo Fluent): vidrio al estilo de iOS sobre negro sólido. Grises y blanco; el color queda solo
# para avisar: rojo es lo que está al aire (o silenciado) y los medidores de audio.
FLUENT = dict(bg="#000000", panel="#0b0b0c", raised="#1e1e20", card="#141416", border="#2a2a2c", text="#f4f4f5",
              sub="#98989d", btn="#18181a", btn_hover="#242426", btn_press="#2e2e31", accent="#ffffff",
              on_accent="#0b0b0c", accent_dim="#2e2e31", danger="#ff3b30", ok="#ffffff", field="#000000",
              meter_bg="#38383c", video="#000000")


def colors(dark: bool, fluent: bool = False) -> dict:
    return FLUENT if fluent else (DARK if dark else LIGHT)


def build_qss(dark: bool, fluent: bool = False) -> str:
    c = colors(dark, fluent)
    if fluent:
        return adv_qss(c)
    bw = "2px" if fluent else "1px"  # contorno de botones, campos, tarjetas y paneles
    w = "font-weight: 500;" if fluent else ""
    return f"""
QWidget {{ color: {c['text']}; font-family: "Segoe UI Variable Text", "Segoe UI", sans-serif; font-size: 13px; }}
QMainWindow, QDialog {{ background: {c['bg']}; }}
QLabel {{ background: transparent; }}
QLabel#sub {{ color: {c['sub']}; font-size: 12px; }}
QLabel#panelTitle {{ color: {c['sub']}; font-size: 12px; font-weight: 600; padding-left: 2px; }}
QToolTip {{ background: {c['raised']}; color: {c['text']}; border: 1px solid {c['border']}; padding: 4px 6px; }}

QPushButton, QToolButton {{
    background: {c['btn']}; border: {bw} solid {c['border']}; border-radius: 6px; padding: 6px 12px; min-height: 18px; {w}
}}
QPushButton:hover, QToolButton:hover {{ background: {c['btn_hover']}; }}
QPushButton:pressed, QToolButton:pressed {{ background: {c['btn_press']}; }}
QPushButton:focus, QToolButton:focus {{ border-color: {c['accent']}; }}
QPushButton:disabled, QToolButton:disabled {{ color: {c['sub']}; background: {c['panel']}; }}
QPushButton:checked, QToolButton:checked {{ background: {c['accent']}; color: #ffffff; border-color: {c['accent']}; }}
QPushButton#primary {{ background: {c['accent']}; color: #ffffff; border: 1px solid {c['accent']}; font-weight: 600; }}
QPushButton#primary:hover {{ background: {c['accent']}; }}
QPushButton#live[on="true"] {{ background: {c['danger']}; color: #ffffff; border-color: {c['danger']}; font-weight: 600; }}
QToolButton#gear {{ border: none; background: transparent; padding: 3px; }}
QToolButton#gear:hover {{ background: {c['btn_hover']}; }}
QPushButton#transition {{ padding: 12px 8px; font-weight: 600; }}
QPushButton#small {{ padding: 5px 6px; }}

QFrame#tile {{ background: {c['panel']}; border: {bw} solid {c['border']}; border-radius: 6px; }}
QFrame#card {{ background: {c['raised']}; border: {bw} solid {c['border']}; border-radius: 6px; }}
QFrame#card {{ border-color: rgba(255,255,255,40); }}
QFrame#card[kind="ref"] {{ border-color: {c['accent']}; }}
QFrame#card[kind="live"] {{ border-left: 3px solid {c['accent']}; }}
QFrame#card[kind="onair"] {{ border-color: {c['danger']}; }}
QLabel#cardTitle {{ font-weight: 600; }}
QLabel#badge {{ color: {c['accent']}; font-weight: 600; font-size: 12px; }}
QLabel#liveText {{ font-size: 15px; }}
QFrame#tile[state="preview"] {{ border: 2px solid {c['accent']}; }}
QFrame#tile[state="program"] {{ border: 2px solid {c['danger']}; }}
QFrame#videoFrame {{ background: {c['video']}; border: 2px solid {c['border']}; border-radius: 6px; }}
QFrame#videoFrame[role="preview"] {{ border-color: {c['accent']}; }}
QLabel#paneBar {{ color: #ffffff; font-weight: 600; font-size: 12px; padding-left: 8px; border-top-left-radius: 4px; border-top-right-radius: 4px; }}
QLabel#paneBar[role="preview"] {{ background: {c['accent']}; }}
QLabel#paneBar[role="program"] {{ background: {c['danger']}; }}
QFrame#videoFrame[role="program"] {{ border-color: {c['danger']}; }}
QFrame#mixer {{ background: {c['panel']}; border-left: 1px solid {c['border']}; }}
QFrame#biblePanel {{ background: transparent; border-top: 1px solid {c['border']}; }}
QFrame#bottomBar {{ background: {c['panel']}; border-top: 1px solid {c['border']}; }}
QFrame#productionBar {{ background: {c['panel']}; border-bottom: 1px solid {c['border']}; }}
QMenuBar {{ background: {c['panel']}; color: {c['text']}; border-bottom: 1px solid {c['border']}; padding: 2px 6px; }}
QMenuBar::item {{ padding: 4px 10px; background: transparent; border-radius: 4px; }}
QMenuBar::item:selected {{ background: {c['raised']}; }}

QLineEdit, QPlainTextEdit, QSpinBox, QDoubleSpinBox, QComboBox, QFontComboBox {{
    background: {c['field']}; border: {bw} solid {c['border']}; border-radius: 6px; padding: 5px 8px; {w}
    selection-background-color: {c['accent']}; selection-color: #ffffff;
}}
QLineEdit:focus, QPlainTextEdit:focus, QSpinBox:focus, QDoubleSpinBox:focus, QComboBox:focus {{ border-color: {c['accent']}; }}
QComboBox QAbstractItemView {{ background: {c['panel']}; border: 1px solid {c['border']}; selection-background-color: {c['accent']}; selection-color: #ffffff; }}
QListWidget {{ background: {c['field']}; border: {bw} solid {c['border']}; border-radius: 6px; padding: 4px; }}
QListWidget::item {{ padding: 7px 8px; border-radius: 4px; }}
QListWidget::item:selected {{ background: {c['accent']}; color: #ffffff; }}
QTabWidget::pane {{ border: {bw} solid {c['border']}; border-radius: 6px; background: {c['panel']}; top: -1px; }}
QTabBar::tab {{ padding: 7px 14px; border: none; color: {c['sub']}; font-weight: {'600' if fluent else 'normal'}; }}
QTabBar::tab:selected {{ color: {c['text']}; border-bottom: 2px solid {c['accent']}; }}
QCheckBox {{ spacing: 8px; }}
QSlider::groove:horizontal {{ height: 4px; background: {c['meter_bg']}; border-radius: 2px; }}
QSlider::handle:horizontal {{ background: {c['text']}; width: 12px; margin: -5px 0; border-radius: 6px; }}
QSlider::sub-page:horizontal {{ background: {c['sub']}; border-radius: 2px; }}
QSlider::groove:vertical {{ width: 4px; background: {c['meter_bg']}; border-radius: 2px; }}
QSlider::handle:vertical {{ background: {c['text']}; height: 12px; margin: 0 -5px; border-radius: 6px; }}
QSlider::sub-page:vertical {{ background: {c['meter_bg']}; }}
QSlider::add-page:vertical {{ background: {c['sub']}; border-radius: 2px; }}
QScrollArea {{ background: transparent; border: none; }}
QScrollBar:horizontal {{ height: 10px; background: transparent; }}
QScrollBar::handle:horizontal {{ background: {c['border']}; border-radius: 5px; min-width: 30px; }}
QScrollBar:vertical {{ width: 10px; background: transparent; }}
QScrollBar::handle:vertical {{ background: {c['border']}; border-radius: 5px; min-height: 30px; }}
QScrollBar::add-line, QScrollBar::sub-line {{ width: 0; height: 0; }}
QScrollBar::add-page, QScrollBar::sub-page {{ background: transparent; }}
QMenu {{ background: {c['panel']}; border: {bw} solid {c['border']}; border-radius: 6px; padding: 4px; }}
QMenu::item {{ padding: 6px 18px; border-radius: 4px; }}
QMenu::item:selected {{ background: {c['accent']}; color: #ffffff; }}
QMenu::separator {{ height: 1px; background: {c['border']}; margin: 4px 6px; }}
"""


def adv_qss(c: dict) -> str:
    """Hoja de estilo del diseño nuevo. El vidrio de los paneles y la gota del selector los pinta glass.py; aquí van los
    controles, sin su filo: Qt dibuja a saltos un borde con degradado, así que también lo pone glass.py. En Qt, un radio mayor que la mitad del
    alto deja la esquina recta, y min-height manda sobre setFixedHeight: por eso los botones de alto fijo lo declaran
    aquí (sin contar el borde de 1 px)."""
    line, line_hi = "rgba(255,255,255,34)", "rgba(255,255,255,80)"

    def down(*stops) -> str:
        return "qlineargradient(x1:0, y1:0, x2:0, y2:1, " + ", ".join(f"stop:{at} rgba(255,255,255,{a})" for at, a in stops) + ")"

    glass = down((0, 46), (0.5, 26), (1, 36))
    card = down((0, 24), (0.4, 13), (1, 17))
    white = "qlineargradient(x1:0, y1:0, x2:0, y2:1, stop:0 #ffffff, stop:1 #dedee2)"
    red = "qlineargradient(x1:0, y1:0, x2:0, y2:1, stop:0 #ff5147, stop:1 #e6291f)"
    field = f"background: rgba(255,255,255,15); border: 1px solid {line}; border-radius: 12px;"
    return f"""
QWidget {{ color: {c['text']}; font-family: "Segoe UI Variable Display", "Segoe UI", sans-serif; font-size: 13px; font-weight: 500; }}
QMainWindow, QDialog {{ background: {c['bg']}; }}
QLabel {{ background: transparent; }}
QLabel#sub {{ color: {c['sub']}; font-size: 12px; }}
QLabel#panelTitle {{ color: {c['sub']}; font-size: 11px; font-weight: 600; }}
QLabel#heading {{ font-size: 15px; font-weight: 600; }}
QLabel#title {{ font-size: 18px; font-weight: 700; }}
QLabel#brandMark {{ background: transparent; }}
QLabel#brand {{ font-size: 15px; font-weight: 700; }}
QLabel#statusText {{ color: {c['sub']}; font-size: 12px; font-weight: 600; }}
QLabel#statusText[live="true"] {{ color: {c['text']}; }}
QLabel#chip {{ color: {c['sub']}; font-size: 11px; font-weight: 600; }}
QLabel#cardTitle {{ font-weight: 600; }}
QLabel#badge {{ font-weight: 600; font-size: 12px; }}
QLabel#liveText {{ font-size: 15px; }}
QToolTip {{ background: {c['raised']}; color: {c['text']}; border: 1px solid {line_hi}; padding: 5px 8px; }}

QFrame#glass {{ background: transparent; border: none; }}
QFrame#railPanel, QFrame#biblePanel {{ background: transparent; border: none; }}
QFrame#divider {{ background: {line}; border: none; }}
QFrame#tile, QFrame#strip, QFrame#card {{ background: {card}; border: 1px solid transparent; border-radius: 15px; }}
QFrame#tile[state="preview"] {{ background: {down((0, 52), (1, 36))}; border: 1px solid #ffffff; }}
QFrame#tile[state="program"] {{ border: 1px solid {c['danger']}; }}
QFrame#card[kind="ref"] {{ border-color: {c['accent']}; }}
QFrame#card[kind="live"] {{ border-left: 3px solid {c['accent']}; }}
QFrame#card[kind="onair"] {{ border-color: {c['danger']}; }}
QFrame#videoFrame {{ background: #0e0e10; border: 2px solid {line}; border-radius: 18px; }}
QFrame#videoFrame[role="preview"] {{ border-color: #77777c; }}
QFrame#videoFrame[role="program"] {{ border-color: {c['danger']}; }}
QLabel#paneBar {{ font-weight: 700; font-size: 12px; padding: 0 10px; }}
QLabel#paneBar[role="program"] {{ color: #ff6a61; }}

QPushButton, QToolButton {{ background: {glass}; border: 1px solid transparent; padding: 6px 14px; min-height: 18px; font-weight: 600; }}
QPushButton {{ border-radius: 16px; }}
QToolButton {{ border-radius: 13px; }}
QPushButton:pressed, QToolButton:pressed {{ background: {down((0, 70), (1, 56))}; }}
QPushButton:focus, QToolButton:focus {{ border: 1px solid {c['accent']}; }}
QPushButton:checked, QToolButton:checked, QPushButton#primary, QDialogButtonBox QPushButton:default {{
    background: {white}; color: {c['on_accent']}; border: 1px solid #ffffff; }}
QPushButton#primary:hover, QDialogButtonBox QPushButton:default:hover, QPushButton#takeMain:hover, QToolButton#takeMore:hover {{ background: #ffffff; }}
QPushButton#primary:pressed, QPushButton#takeMain:pressed, QToolButton#takeMore:pressed {{ background: #c4c4c9; }}
QPushButton:disabled, QToolButton:disabled, QPushButton#primary:disabled {{ background: rgba(255,255,255,10); color: rgba(255,255,255,90); border: 1px solid transparent; }}
QPushButton#small {{ padding: 5px 10px; border-radius: 15px; }}
QPushButton#nav::menu-indicator, QPushButton#round::menu-indicator, QToolButton::menu-indicator {{ image: none; width: 0; }}
QPushButton#round {{ padding: 0; min-width: 34px; max-width: 34px; min-height: 34px; max-height: 34px; border-radius: 18px; }}
QPushButton#rec, QPushButton#stream {{ padding: 0 16px; min-height: 34px; max-height: 34px; border-radius: 18px; }}
QPushButton#live {{ padding: 0; min-height: 26px; max-height: 26px; border-radius: 13px; }}
QPushButton#live[empty="true"] {{ color: rgba(255,255,255,90); background: rgba(255,255,255,12); }}
QPushButton#rec[on="true"], QPushButton#stream[on="true"], QPushButton#live[on="true"], QToolButton#mute:checked {{
    background: {red}; color: #ffffff; border: 1px solid transparent; }}
QPushButton#takeMain {{ background: {white}; color: {c['on_accent']}; border: none; border-radius: 0;
    border-top-left-radius: 19px; border-bottom-left-radius: 19px; padding: 0 2px 0 8px; min-height: 38px; max-height: 38px; }}
QToolButton#takeMore {{ background: {white}; border: none; border-left: 1px solid #b4b4b8; border-radius: 0;
    border-top-right-radius: 19px; border-bottom-right-radius: 19px; padding: 0 4px 0 0; min-height: 38px; max-height: 38px; }}
QToolButton#gear {{ border: none; background: transparent; padding: 3px; border-radius: 9px; }}
QPushButton#segment, QPushButton#segment:checked, QPushButton#segment:pressed {{ background: transparent; border: none; padding: 0 18px; min-height: 0; color: transparent; }}

QLineEdit, QPlainTextEdit, QSpinBox, QDoubleSpinBox, QComboBox, QFontComboBox {{ {field} padding: 6px 10px;
    selection-background-color: {c['accent']}; selection-color: {c['on_accent']}; }}
QLineEdit:hover, QSpinBox:hover, QDoubleSpinBox:hover, QComboBox:hover {{ border-color: {line_hi}; }}
QLineEdit:focus, QPlainTextEdit:focus, QSpinBox:focus, QDoubleSpinBox:focus, QComboBox:focus {{ border-color: {c['accent']}; }}
QSpinBox::up-button, QSpinBox::down-button, QDoubleSpinBox::up-button, QDoubleSpinBox::down-button {{ width: 0; border: none; }}
QSpinBox#stepValue {{ background: transparent; border: none; padding: 0; font-weight: 600; }}
QFrame#stepper {{ {field} border-radius: 16px; }}
QFrame#stepper QToolButton {{ background: transparent; border: none; padding: 0; min-height: 0; font-size: 16px; }}
QComboBox QAbstractItemView {{ background: {c['panel']}; border: 1px solid {line_hi}; selection-background-color: {c['accent_dim']}; selection-color: #ffffff; }}
QComboBox::drop-down, QFontComboBox::drop-down {{ border: none; background: transparent; width: 24px; }}
QComboBox::down-arrow, QFontComboBox::down-arrow {{ image: url("{asset('chevron.png').as_posix()}"); width: 12px; height: 12px; }}
QListWidget {{ {field} border-radius: 16px; padding: 5px; outline: none; }}
QListWidget::item {{ padding: 8px 10px; border-radius: 12px; border: 1px solid transparent; font-weight: 600; }}
QListWidget::item:hover {{ background: rgba(255,255,255,16); }}
QListWidget::item:selected {{ background: {down((0, 56), (1, 38))}; color: {c['text']}; border: 1px solid rgba(255,255,255,56); }}
QListWidget#scenes {{ background: transparent; border: none; padding: 0; }}

QTabWidget::pane {{ border: none; background: transparent; }}
QTabWidget::tab-bar {{ left: 0; }}
QTabBar::tab {{ background: transparent; border: 1px solid transparent; border-radius: 14px; padding: 6px 12px; margin: 0 2px 6px 0; color: {c['sub']}; font-weight: 600; }}
QTabBar::tab:hover {{ color: {c['text']}; }}
QTabBar::tab:selected {{ color: {c['text']}; background: {glass}; border: 1px solid rgba(255,255,255,64); }}
QCheckBox {{ spacing: 8px; }}
QProgressBar {{ background: {c['meter_bg']}; border: none; border-radius: 3px; }}
QProgressBar::chunk {{ background: {c['accent']}; border-radius: 3px; }}

QSlider::groove:horizontal {{ height: 4px; background: {c['accent_dim']}; border-radius: 2px; }}
QSlider::sub-page:horizontal {{ background: {c['accent']}; border-radius: 2px; }}
QSlider::handle:horizontal {{ background: {c['accent']}; width: 24px; height: 16px; margin: -6px 0; border-radius: 8px; }}
QSlider::groove:vertical {{ width: 4px; background: {c['accent_dim']}; }}
QSlider::sub-page:vertical {{ background: {c['accent_dim']}; }}
QSlider::add-page:vertical {{ background: #8e8e92; }}
QSlider::handle:vertical {{ background: {c['accent']}; height: 16px; width: 24px; margin: 0 -10px; border-radius: 8px; }}

QScrollArea {{ background: transparent; border: none; }}
QScrollArea > QWidget > QWidget {{ background: transparent; }}
QWidget#qt_scrollarea_viewport {{ background: transparent; }}
QScrollBar:horizontal {{ height: 8px; background: transparent; }}
QScrollBar:vertical {{ width: 8px; background: transparent; }}
QScrollBar::handle {{ background: #3a3a3d; border-radius: 3px; margin: 1px; }}
QScrollBar::handle:hover {{ background: #5c5c60; }}
QScrollBar::handle:horizontal {{ min-width: 30px; }}
QScrollBar::handle:vertical {{ min-height: 30px; }}
QScrollBar::add-line, QScrollBar::sub-line {{ width: 0; height: 0; }}
QScrollBar::add-page, QScrollBar::sub-page {{ background: transparent; }}
QMenu {{ background: {c['panel']}; border: 1px solid {line_hi}; padding: 5px; }}
QMenu::item {{ padding: 7px 24px; border-radius: 9px; font-weight: 500; }}
QMenu::item:selected {{ background: {c['accent_dim']}; color: #ffffff; }}
QMenu::item:disabled {{ color: {c['sub']}; background: transparent; }}
QMenu::separator {{ height: 1px; background: {line}; margin: 5px 8px; }}
"""
