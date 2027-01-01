"""Superficies y efectos del diseño nuevo: planos y sólidos, sobre negro.

- Paneles y fondo son color liso con una línea fina: los pinta la hoja de estilo (theme.py), sin imágenes ni desenfoque.
- La respuesta al mouse es un aclarado sólido de 150 ms. Solo se anima al entrar o salir de un control: no hay
  temporizadores, y con la interfaz quieta no se repinta nada.
- El video de libobs es una ventana nativa de Windows: nunca se pone nada animado encima de él.
"""

from __future__ import annotations

from PySide6.QtCore import QEasingCurve, QEvent, QObject, QPointF, QRectF, Qt, QVariantAnimation, Signal
from PySide6.QtGui import QColor, QFont, QPainter, QPen
from PySide6.QtWidgets import QButtonGroup, QFrame, QHBoxLayout, QLabel, QPushButton, QToolButton, QWidget

RADIUS = 3.0  # lo que se toca lleva esquinas de 3 px; los paneles y el video son rectos
HOVER_MS = 150
CAPS = ("panelTitle", "heading", "chip", "statusText", "paneBar")  # rótulos en mayúsculas espaciadas


class Backdrop(QWidget):
    """Fondo de la ventana: negro liso con una línea en el borde, que la separa de un escritorio oscuro."""

    def paintEvent(self, _e) -> None:
        p = QPainter(self)
        p.fillRect(self.rect(), QColor("#000000"))
        p.setPen(QColor("#262628"))
        p.drawRect(self.rect().adjusted(0, 0, -1, -1))


class GlassFrame(QFrame):
    """Panel liso. `setKind` marca una tarjeta: "ref" (cita), "live" (en curso) u "onair" (al aire)."""

    def __init__(self, parent=None) -> None:
        super().__init__(parent)
        self.setObjectName("glass")

    def setKind(self, kind: str) -> None:
        self.setProperty("kind", kind)
        self.style().unpolish(self)
        self.style().polish(self)


class Fade(QVariantAnimation):
    """Nivel de 0 a 1 que sube al entrar el mouse y baja al salir, desde donde esté."""

    def __init__(self, widget) -> None:
        super().__init__(widget)
        self.level = 0.0
        self.setDuration(HOVER_MS)
        self.setEasingCurve(QEasingCurve.OutCubic)
        self.valueChanged.connect(self._set)
        self._w = widget

    def _set(self, v) -> None:
        self.level = float(v)
        self._w.update()

    def to(self, target: float) -> None:
        self.stop()
        self.setStartValue(self.level)
        self.setEndValue(target)
        self.start()


def paint_hover(widget, level: float, pressed: bool = False, dark: bool = False, sides=(0, 0)) -> None:
    """Aclara el control con un blanco sólido y enciende su línea. `dark`: en botones blancos, oscurece.
    `sides`: cuánto sigue el control a la izquierda y a la derecha (botones pegados, sin esquina en medio)."""
    if level <= 0.0 and not pressed:
        return
    p = QPainter(widget)
    p.setRenderHint(QPainter.Antialiasing)
    r = QRectF(widget.rect()).adjusted(0.5 - sides[0], 0.5, sides[1] - 0.5, -0.5)
    v = 0 if dark else 255
    p.setBrush(QColor(v, v, v, int((26 if dark else 20) * level) + (34 if pressed else 0)))
    p.setPen(Qt.NoPen if dark else QPen(QColor(255, 255, 255, int(90 * level)), 1))
    p.drawRoundedRect(r, RADIUS, RADIUS)


class _Hover(QWidget):
    """Capa transparente encima de un botón que pinta su respuesta al mouse."""

    def __init__(self, button) -> None:
        super().__init__(button)
        self.setAttribute(Qt.WA_TransparentForMouseEvents)
        self.setAttribute(Qt.WA_NoSystemBackground)
        self.fade = Fade(self)
        self.resize(button.size())
        self.show()

    def paintEvent(self, _e) -> None:
        b = self.parentWidget()
        name = b.objectName()
        white = b.isEnabled() and (b.isChecked() and name != "mute" or name in ("primary", "takeMain", "takeMore"))
        paint_hover(self, self.fade.level, b.isDown(), white, {"takeMain": (0, 6), "takeMore": (6, 0)}.get(name, (0, 0)))


class Effects(QObject):
    """Filtro de la aplicación: da la respuesta al mouse a todos los botones y el estilo a los rótulos."""

    def eventFilter(self, obj, event) -> bool:
        t = event.type()
        if t == QEvent.Enter:
            if isinstance(obj, (QPushButton, QToolButton)) and obj.isEnabled() and obj.objectName() not in ("segment", "winButton"):
                layer = getattr(obj, "_hover", None)
                if layer is None:
                    layer = obj._hover = _Hover(obj)
                layer.resize(obj.size())
                layer.fade.to(1.0)
        elif t == QEvent.Leave:
            layer = getattr(obj, "_hover", None)
            if layer is not None:
                layer.fade.to(0.0)
        elif t in (QEvent.Polish, QEvent.Show) and isinstance(obj, QLabel) and obj.objectName() in CAPS:
            f = obj.font()
            if f.capitalization() != QFont.AllUppercase:  # al mostrarse otra vez: cambiar la hoja de estilo lo borra
                f.setCapitalization(QFont.AllUppercase)
                f.setLetterSpacing(QFont.PercentageSpacing, 106)
                obj.setFont(f)
        return False


class Segmented(QFrame):
    """Selector de pantallas: un bloque blanco que se desliza hasta la opción elegida."""

    chosen = Signal(int)
    H, PAD = 34, 3

    def __init__(self, names, parent=None) -> None:
        super().__init__(parent)
        self.setObjectName("segmented")
        self.setFixedHeight(self.H)
        lay = QHBoxLayout(self)
        lay.setContentsMargins(self.PAD, self.PAD, self.PAD, self.PAD)
        lay.setSpacing(0)
        self.group = QButtonGroup(self)
        self.buttons: list[QPushButton] = []
        for i, name in enumerate(names):
            b = QPushButton(name)
            b.setObjectName("segment")
            b.setCheckable(True)
            b.setFocusPolicy(Qt.NoFocus)  # Espacio y Enter son de las transiciones: ningún botón se los queda
            b.setFixedHeight(self.H - 2 * self.PAD)
            self.group.addButton(b, i)
            self.buttons.append(b)
            lay.addWidget(b)
        self.cur, self._x, self._w = 0, 0.0, 0.0
        self.buttons[0].setChecked(True)
        self.group.idClicked.connect(self.chosen)
        self._anim = QVariantAnimation(self)
        self._anim.setDuration(220)
        self._anim.setEasingCurve(QEasingCurve.InOutCubic)
        self._anim.valueChanged.connect(self._move)

    def _place_of(self, i: int) -> QPointF:
        """(posición, ancho) de una opción."""
        g = self.buttons[i].geometry()
        return QPointF(g.x(), g.width())

    def setCurrent(self, i: int) -> None:
        self.buttons[i].setChecked(True)
        if i == self.cur:
            return
        self.cur = i
        self._anim.stop()
        if self.isVisible():
            self._anim.setStartValue(QPointF(self._x, self._w))  # sale de donde esté, aunque vaya a medias
            self._anim.setEndValue(self._place_of(i))
            self._anim.start()
        else:
            self._move(self._place_of(i))

    def _move(self, v: QPointF) -> None:
        self._x, self._w = v.x(), v.y()
        self.update()

    def resizeEvent(self, ev) -> None:
        super().resizeEvent(ev)
        self.layout().activate()
        self._anim.stop()
        self._move(self._place_of(self.cur))

    def paintEvent(self, ev) -> None:
        super().paintEvent(ev)
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        p.setPen(Qt.NoPen)
        p.setBrush(QColor("#ffffff"))
        p.drawRoundedRect(QRectF(self._x, self.PAD, self._w, self.H - 2 * self.PAD), 2, 2)
