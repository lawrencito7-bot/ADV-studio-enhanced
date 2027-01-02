"""Vidrio líquido al estilo de iOS, sobre negro sólido.

- El fondo es negro puro; solo mientras el mouse se mueve lo acompaña una luz gris por detrás del vidrio. El cuerpo del vidrio (canto grueso, filo de luz en diagonal) se pinta una vez por tamaño y se
  guarda como foto: los medidores de audio se mueven encima 10 veces por segundo y solo copian esa foto.
- La gota del selector (`Segmented`) es una lente: aumenta el texto que tiene debajo, crece y se estira al moverse.
- La luz que sigue al mouse la mueve un solo temporizador: 60 veces por segundo mientras algo cambia (30 al grabar o
  transmitir) y 20 en reposo, solo para mirar dónde está el cursor. Se repinta nada más el trozo iluminado.
- El video de libobs es una ventana nativa de Windows: nunca se pone nada translúcido ni animado encima de él.
"""

from __future__ import annotations

import math
import time
import weakref

from PySide6.QtCore import QEvent, QObject, QPointF, QRect, QRectF, Qt, QTimer, QVariantAnimation, Signal
from PySide6.QtGui import (QBrush, QColor, QCursor, QFont, QImage, QLinearGradient, QPainter, QPainterPath, QPen, QPixmap,
                           QRadialGradient, QRegion)
from PySide6.QtWidgets import QApplication, QButtonGroup, QFrame, QHBoxLayout, QPushButton, QToolButton, QWidget
from shiboken6 import isValid

RADIUS = 24.0
GLOW_RADIUS = 180.0
REACH = 130.0  # a esta distancia del borde, por fuera, un panel ya empieza a recibir la luz del cursor
_TINT = {"ref": QColor(255, 255, 255), "onair": QColor(255, 69, 58), "live": QColor(190, 190, 196)}


def _white(alpha: float) -> QColor:
    return QColor(255, 255, 255, max(0, min(int(alpha), 255)))


def _diagonal(r: QRectF, stops) -> QLinearGradient:
    """Luz de arriba a la izquierda hacia abajo a la derecha, perpendicular a la diagonal aunque el panel sea muy ancho."""
    k = (r.width() + r.height()) / 4
    c = r.center()
    g = QLinearGradient(c.x() - k, c.y() - k, c.x() + k, c.y() + k)
    for at, a in stops:
        g.setColorAt(at, _white(a))
    return g


def paint_glass(p: QPainter, r: QRectF, radius: float, strength: float = 1.0, tint: QColor | None = None) -> None:
    """Una pieza de vidrio: cuerpo oscuro, canto que recoge la luz como el borde de una lente y filo brillante."""
    path = QPainterPath()
    path.addRoundedRect(r, radius, radius)
    body = QLinearGradient(r.topLeft(), r.bottomLeft())
    body.setColorAt(0.0, _white(30 * strength))
    body.setColorAt(min(70.0 / max(r.height(), 1.0), 0.5), _white(19 * strength))
    body.setColorAt(1.0, _white(15 * strength))
    p.fillPath(path, body)
    p.save()
    p.setClipPath(path)
    p.setBrush(Qt.NoBrush)
    edge = _diagonal(r, ((0.0, 8 * strength), (0.35, 2 * strength), (0.65, 1 * strength), (1.0, 6 * strength)))
    for i in range(6):  # trazos cada vez más anchos: la luz se acumula hacia el borde
        p.setPen(QPen(QBrush(edge), 2.0 + 3.0 * i))
        p.drawPath(path)
    p.restore()
    if tint is not None:
        p.setPen(QPen(tint, 1.3))
    else:
        p.setPen(QPen(rim_brush(r), 1.1))
    p.drawPath(path)


def rim_brush(r: QRectF, k: float = 1.0) -> QBrush:
    """Filo del vidrio: encendido arriba a la izquierda, casi apagado en medio y con un rebote en la esquina opuesta."""
    return QBrush(_diagonal(r, ((0.0, 180 * k), (0.22, 88 * k), (0.5, 36 * k), (0.78, 54 * k), (1.0, 130 * k))))



class _Hub:
    """Un temporizador para toda la luz. Si el cursor no se mueve y nada se está apagando, solo mira dónde está."""

    FAST, IDLE = 16, 50
    LIVE = 33  # al grabar o transmitir, la luz va a 30 cuadros: el procesador es para el video
    live = False

    def __init__(self) -> None:
        self.panels: weakref.WeakSet = weakref.WeakSet()
        self.timer = QTimer()
        self.timer.setTimerType(Qt.PreciseTimer)
        self.timer.setInterval(self.IDLE)
        self.timer.timeout.connect(self.tick)
        self.last = None

    def add(self, panel) -> None:
        self.panels.add(panel)
        if not self.timer.isActive():
            self.timer.start()

    def tick(self) -> None:
        pos = QCursor.pos()
        moved, self.last = pos != self.last, pos
        win = QApplication.activeWindow()
        active = win is not None and QApplication.activePopupWidget() is None  # con un menú abierto, lo de atrás se apaga
        if moved and active:
            _light_button(win.childAt(win.mapFromGlobal(pos)))
        busy = moved
        for p in list(self.panels):
            if not isValid(p):  # Qt ya borró el control (un canal o un input que se quitó)
                self.panels.discard(p)
            elif p.isVisible():
                busy = p.step(pos, moved, active) or busy
        want = (self.LIVE if self.live else self.FAST) if busy else self.IDLE
        if self.timer.interval() != want:
            self.timer.setInterval(want)


_hub: _Hub | None = None


def _register(w) -> None:
    global _hub
    if _hub is None:
        _hub = _Hub()
    _hub.add(w)


class Lit:
    """Luz que sigue al cursor con inercia. El filo cercano brilla y el opuesto devuelve un reflejo, como un cristal grueso.
    La usan los paneles, los mosaicos, los canales de audio y los botones."""

    GLOW, RIM, REFLEX = 24, 210, 90  # fuerza de la luz por dentro, del filo cercano y del filo opuesto
    SPOT, NEAR = GLOW_RADIUS, REACH

    def init_light(self, radius: float) -> None:
        self.radius, self.hover, self.pos_ = radius, 0.0, QPointF(0, 0)
        _register(self)

    def _spot(self) -> float:
        return self.SPOT

    def _strength(self, loc) -> float:
        """1 con el cursor dentro; por fuera baja suavemente hasta 0."""
        dx = max(-loc.x(), 0, loc.x() - self.width())
        dy = max(-loc.y(), 0, loc.y() - self.height())
        d = (dx * dx + dy * dy) ** 0.5
        return 1.0 if d == 0 else (max(0.0, 1.0 - d / self.NEAR) * 0.8 if self.NEAR else 0.0)

    def _lit_region(self) -> QRegion:
        """Lo que hay que repintar: el círculo de luz si el cursor está dentro; del resto, solo la franja del filo."""
        def around(c: QPointF, r: float) -> QRect:
            r = int(r) + 2
            return QRect(int(c.x()) - r, int(c.y()) - r, 2 * r, 2 * r)

        full, spot = self.rect(), self._spot()
        edge = QRegion(full) - QRegion(full.adjusted(5, 5, -5, -5))
        region = edge & (QRegion(around(self.pos_, spot * 0.9)) + around(self._mirror(), spot * 0.7))
        if self._inside():
            region += around(self.pos_, spot * 0.84) & full  # más allá la luz ya es imperceptible
        return region

    def _inside(self) -> bool:
        return QRectF(self.rect()).adjusted(-2, -2, 2, 2).contains(self.pos_)

    def _mirror(self) -> QPointF:
        return QPointF(self.width() - self.pos_.x(), self.height() - self.pos_.y())

    def step(self, global_pos, moved: bool, active: bool) -> bool:
        """Un cuadro de la luz. Devuelve True si algo cambió (y por lo tanto hay que seguir a 60 cuadros)."""
        loc = QPointF(self.mapFromGlobal(global_pos))
        target = self._strength(loc) if active else 0.0
        if self.hover == 0.0 and target == 0.0:
            return False
        before = self._lit_region()
        hover = self.hover + (target - self.hover) * 0.2
        if abs(target - hover) < 0.01:
            hover = target
        if self.hover == 0.0:
            self.pos_ = loc  # entra por donde entra el cursor, no desde el último sitio
            before = QRegion()
        d = loc - self.pos_
        far = abs(d.x()) + abs(d.y()) > 0.5
        changed = far or hover != self.hover
        if far:
            self.pos_ = self.pos_ + d * 0.28
        self.hover = hover
        if changed:
            self.update(before + self._lit_region())
        return changed

    def _outline(self) -> QPainterPath:
        r = QRectF(0.75, 0.75, self.width() - 1.5, self.height() - 1.5)
        rad = min(self.radius, r.height() / 2, r.width() / 2)
        path = QPainterPath()
        path.addRoundedRect(r, rad, rad)
        return path

    def _stroke(self, p: QPainter, brush: QBrush, width: float, zone: QRectF) -> None:
        """El filo por partes: lados rectos como tiras y cada esquina como arco, y solo lo que cae en `zone`.
        Trazar el contorno entero con suavizado costaba más que todo lo demás junto."""
        w, h = self.width(), self.height()
        r = int(min(self.radius, w / 2, h / 2)) + 1
        for side in (QRect(r, 0, w - 2 * r, 1), QRect(r, h - 1, w - 2 * r, 1), QRect(0, r, 1, h - 2 * r), QRect(w - 1, r, 1, h - 2 * r)):
            part = side & zone.toAlignedRect()
            if part.isEmpty():
                continue
            p.fillRect(part, brush)
            p.setOpacity(0.35)  # segunda fila más tenue: la línea no se ve dura
            flat = part.height() == 1 and side.height() == 1
            p.fillRect(part.translated(0, 1 if side.y() == 0 else -1) if flat else part.translated(1 if side.x() == 0 else -1, 0), brush)
            p.setOpacity(1.0)
        p.setBrush(Qt.NoBrush)
        p.setPen(QPen(brush, width, Qt.SolidLine, Qt.FlatCap))
        d = 2.0 * r - 0.75
        for x, y, a in ((0.75, 0.75, 90), (w - 0.75 - d, 0.75, 0), (0.75, h - 0.75 - d, 180), (w - 0.75 - d, h - 0.75 - d, 270)):
            box = QRectF(x, y, d, d)
            if zone.intersects(QRectF(x + (r if a in (0, 270) else 0), y + (r if a in (180, 270) else 0), r, r)):
                p.drawArc(box, a * 16, 90 * 16)

    def paint_light(self, p: QPainter, strength: float | None = None) -> None:
        hv = self.hover if strength is None else strength
        if hv <= 0.0:
            return
        p.setRenderHint(QPainter.Antialiasing)
        spot = self._spot()

        def light(center: QPointF, radius: float, alpha: float) -> QBrush:
            g = QRadialGradient(center, radius)
            a = min(alpha * hv, 255.0)
            g.setColorAt(0.0, QColor(255, 255, 255, int(a)))
            g.setColorAt(0.45, QColor(255, 255, 255, int(a * 0.36)))
            g.setColorAt(0.84, QColor(255, 255, 255, 0))
            return QBrush(g)

        if self._inside():
            glow, c = light(self.pos_, spot, self.GLOW), self.radius
            reach = spot * 0.84
            zone = QRectF(self.pos_.x() - reach, self.pos_.y() - reach, 2 * reach, 2 * reach) & QRectF(self.rect())
            if zone.left() > c and zone.top() > c and zone.right() < self.width() - c and zone.bottom() < self.height() - c:
                p.fillRect(zone, glow)  # lejos de las esquinas no hace falta recortar la curva
            else:
                p.fillPath(self._outline(), glow)
        for c, size, alpha, width in ((self.pos_, spot * 0.9, self.RIM, 1.4), (self._mirror(), spot * 0.7, self.REFLEX, 1.2)):
            self._stroke(p, light(c, size, alpha), width, QRectF(c.x() - size, c.y() - size, 2 * size, 2 * size))


class _Lens(Lit, QWidget):
    """Filo de vidrio de un botón y su brillo: sigue al cursor y se expande como una onda al presionar.
    Es una capa transparente encima del botón. Solo entra al temporizador la primera vez que el cursor pasa por él."""

    GLOW, RIM, REFLEX, NEAR = 62, 235, 110, 0

    def __init__(self, button) -> None:
        super().__init__(button)
        self.setAttribute(Qt.WA_TransparentForMouseEvents)
        self.setAttribute(Qt.WA_NoSystemBackground)
        self.wave = 0.0
        self.down = False
        holder = button.parentWidget()
        self.rim = button.objectName() not in ("gear", "dashed") and (holder is None or holder.objectName() != "stepper")
        self.resize(button.size())
        self.radius, self.hover, self.pos_ = _radius(button), 0.0, QPointF(0, 0)
        self.show()

    def fit(self) -> None:
        b = self.parentWidget()
        self.resize(b.size())
        self.radius = _radius(b)

    def _spot(self) -> float:
        return max(38.0, min(self.width(), 150) * 0.62)

    def step(self, global_pos, moved: bool, active: bool) -> bool:
        b = self.parentWidget()
        down = b.isDown()
        if down and not self.down:
            self.wave = 1.0
        self.down = down
        changed = super().step(global_pos, moved, active and b.isEnabled())
        if self.wave > 0.0:
            self.wave = max(0.0, self.wave - 0.045)
            self.update()
            changed = True
        return changed

    def _stroke(self, p: QPainter, brush: QBrush, width: float, zone: QRectF) -> None:
        p.setBrush(Qt.NoBrush)
        p.setPen(QPen(brush, width))
        p.drawPath(self._outline())

    def _outline(self) -> QPainterPath:
        # El botón de transición son dos mitades pegadas: cada una solo es redonda por fuera
        ext = {"takeMain": (0, 14), "takeMore": (14, 0)}.get(self.parentWidget().objectName(), (0, 0))
        r = QRectF(0.75 - ext[0], 0.75, self.width() - 1.5 + ext[0] + ext[1], self.height() - 1.5)
        rad = min(self.radius, r.height() / 2, r.width() / 2)
        path = QPainterPath()
        path.addRoundedRect(r, rad, rad)
        return path

    def paintEvent(self, _e) -> None:
        b = self.parentWidget()
        name = b.objectName()
        silver = b.isEnabled() and (b.isChecked() and name != "mute" or name in ("primary", "takeMain", "takeMore"))
        p = QPainter(self)
        if self.rim and not silver:
            p.setRenderHint(QPainter.Antialiasing)
            faint = not b.isEnabled() or b.property("empty") == "true" and b.property("on") != "true"
            self._stroke(p, rim_brush(QRectF(self.rect()), 0.35 if faint else 0.9), 1.1, QRectF(self.rect()))
        if not silver:  # sobre plata la luz blanca taparía el texto: ahí responde el propio botón, que se aclara
            self.paint_light(p)
        if self.wave > 0.0:
            p.setRenderHint(QPainter.Antialiasing)
            grow = (1.0 - self.wave) * max(self.width(), 60) + 8.0
            g = QRadialGradient(self.pos_, grow)
            a, v = int((60 if silver else 110) * self.wave), 0 if silver else 255  # en plata, la onda es una sombra
            g.setColorAt(0.0, QColor(v, v, v, a // 3))
            g.setColorAt(0.75, QColor(v, v, v, a))
            g.setColorAt(1.0, QColor(v, v, v, 0))
            p.fillPath(self._outline(), g)


def _radius(button) -> float:
    """El mismo redondeo que le da theme.py: cápsula, o 13-16 px en los botones altos."""
    most = {"gear": 9.0, "takeMain": 19.0, "takeMore": 19.0, "round": 17.0, "rec": 18.0, "stream": 18.0}
    default = 16.0 if isinstance(button, QPushButton) else 13.0
    return min(most.get(button.objectName(), default), button.height() / 2)



def set_live(on: bool) -> None:
    """Avisa que se está grabando o transmitiendo, para gastar menos en la luz."""
    _Hub.live = on


def _light_button(w) -> None:
    """Enciende el brillo del botón que está bajo el cursor."""
    lens = getattr(w, "_lens", None)
    if lens is not None:
        _register(lens)


class ButtonGlass(QObject):
    """Filtro de la aplicación: le pone su filo de vidrio a cada botón cuando va a mostrarse por primera vez."""

    PLAIN = ("segment", "winButton")

    def eventFilter(self, obj, event) -> bool:
        t = event.type()
        if t == QEvent.Polish:
            if isinstance(obj, (QPushButton, QToolButton)) and not hasattr(obj, "_lens") and obj.objectName() not in self.PLAIN:
                obj._lens = _Lens(obj)
        elif t == QEvent.Resize:
            lens = getattr(obj, "_lens", None)
            if lens is not None:
                lens.fit()
        return False


def _halo() -> QPixmap:
    """Luz redonda del fondo. Lleva un grano mínimo: un degradado tan oscuro, sin él, se vería en anillos."""
    n, peak = 2 * Backdrop.REACH, Backdrop.PEAK
    try:
        import numpy as np
    except ImportError:
        pm = QPixmap(n, n)
        pm.fill(Qt.transparent)
        g = QRadialGradient(n / 2, n / 2, n / 2)
        for at, k in ((0.0, 1.0), (0.3, 0.68), (0.6, 0.22), (1.0, 0.0)):
            g.setColorAt(at, _white(peak * k))
        p = QPainter(pm)
        p.fillRect(pm.rect(), g)
        p.end()
        return pm
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) + 0.5
    d = np.clip(np.hypot(x - n / 2, y - n / 2) / (n / 2), 0, 1)
    light = peak * (0.5 + 0.5 * np.cos(np.pi * d)) ** 1.6
    light = np.floor(light + np.random.default_rng(7).random((n, n)) * np.minimum(light, 1.0)).astype(np.uint8)
    px = np.repeat(light[..., None], 4, axis=2).copy()  # blanco con alfa, ya premultiplicado
    return QPixmap.fromImage(QImage(px.data, n, n, 4 * n, QImage.Format_ARGB32_Premultiplied).copy())


class Backdrop(QWidget):
    """Fondo de la ventana: negro liso. Al mover el mouse, una luz gris lo sigue por detrás del vidrio, y un clic en el
    fondo suelta una onda. Si el mouse se queda quieto la luz se apaga y el fondo vuelve a ser negro puro."""

    REACH, PEAK = 230, 46  # radio de la luz y su fuerza máxima (de 255)
    REST_S = 1.2  # segundos sin mover el mouse antes de apagarse

    def __init__(self, parent=None) -> None:
        super().__init__(parent)
        self.level, self.pos_ = 0.0, QPointF(0, 0)
        self.wave, self.wave_at = 0.0, QPointF(0, 0)
        self._seen = 0.0
        self._photo: QPixmap | None = None
        _register(self)

    def _area(self) -> QRect:
        r = self.REACH
        return QRect(int(self.pos_.x()) - r - 1, int(self.pos_.y()) - r - 1, 2 * r + 3, 2 * r + 3)

    def _wave_radius(self) -> float:
        return 30.0 + 250.0 * (1.0 - self.wave) ** 0.7

    def _wave_area(self) -> QRect:
        r = int(self._wave_radius()) + 22
        return QRect(int(self.wave_at.x()) - r, int(self.wave_at.y()) - r, 2 * r, 2 * r)

    def mousePressEvent(self, event) -> None:
        self.ripple(event.position())
        super().mousePressEvent(event)

    def ripple(self, at: QPointF) -> None:
        self.wave, self.wave_at = 1.0, QPointF(at)

    def step(self, global_pos, moved: bool, active: bool) -> bool:
        now = time.monotonic()
        loc = QPointF(self.mapFromGlobal(global_pos))
        if moved and active and self.rect().contains(loc.toPoint()):
            self._seen = now
        target = 1.0 if active and now - self._seen < self.REST_S else 0.0
        changed = False
        if self.wave > 0.0:
            before = self._wave_area()
            self.wave = max(0.0, self.wave - 0.032)
            self.update(before.united(self._wave_area()))
            changed = True
        if self.level == 0.0 and target == 0.0:
            return changed
        before = self._area() if self.level > 0.0 else QRect()
        if self.level == 0.0:
            self.pos_ = loc
        level = self.level + (target - self.level) * (0.12 if target else 0.06)  # se enciende antes de lo que se apaga
        if abs(target - level) < 0.02:
            level = target
        d = loc - self.pos_
        far = abs(d.x()) + abs(d.y()) > 0.5
        if far:
            self.pos_ = self.pos_ + d * 0.2  # va detrás de la luz del vidrio: da sensación de profundidad
        if far or level != self.level:
            self.level = level
            self.update(before.united(self._area()))
            return True
        return changed or target == 1.0  # encendida y quieta: sigue contando el tiempo para apagarse

    def paintEvent(self, e) -> None:
        p = QPainter(self)
        p.fillRect(e.rect(), QColor("#000000"))
        if self.level > 0.0:
            if self._photo is None:
                self._photo = _halo()
            p.setOpacity(self.level)
            p.drawPixmap(round(self.pos_.x()) - self.REACH, round(self.pos_.y()) - self.REACH, self._photo)
            p.setOpacity(1.0)
        if self.wave > 0.0:
            p.setRenderHint(QPainter.Antialiasing)
            r, a = self._wave_radius(), 60 * self.wave
            g = QRadialGradient(self.wave_at, r + 20)
            inner = max((r - 40) / (r + 20), 0.0)
            for at, k in ((inner, 0.0), (r / (r + 20), 1.0), (1.0, 0.0)):
                g.setColorAt(at, _white(a * k))
            p.fillRect(self._wave_area(), g)
            p.setRenderHint(QPainter.Antialiasing, False)
        p.setPen(QColor("#262628"))
        p.drawRect(self.rect().adjusted(0, 0, -1, -1))


class GlassFrame(Lit, QFrame):
    """Panel de vidrio. `setKind` marca una tarjeta: "ref" (cita), "live" (en curso) u "onair" (al aire)."""

    def __init__(self, parent=None, radius: float = RADIUS) -> None:
        super().__init__(parent)
        self.setObjectName("glass")
        self.tint: QColor | None = None
        self._rest: tuple = (None, None)  # (medidas, foto del vidrio en reposo)
        self.init_light(radius)

    def setKind(self, kind: str) -> None:
        self.tint = _TINT.get(kind)
        self.update()

    def _paint_rest(self, p: QPainter) -> None:
        r = QRectF(self.rect()).adjusted(0.75, 0.75, -0.75, -0.75)
        paint_glass(p, r, min(self.radius, r.width() / 2, r.height() / 2), tint=self.tint)

    def paintEvent(self, _e) -> None:
        ratio = self.devicePixelRatioF()
        key = (self.width(), self.height(), ratio, self.tint.rgba() if self.tint else 0)
        if self._rest[0] != key:
            pm = QPixmap(self.size() * ratio)
            pm.setDevicePixelRatio(ratio)
            pm.fill(Qt.transparent)
            q = QPainter(pm)
            q.setRenderHint(QPainter.Antialiasing)
            self._paint_rest(q)
            q.end()
            self._rest = (key, pm)
        p = QPainter(self)
        p.drawPixmap(0, 0, self._rest[1])
        self.paint_light(p)


class Segmented(QWidget):
    """Selector de pantallas: una cápsula de vidrio con una gota que aumenta la opción elegida, como una lente.
    Al cambiar, la gota se levanta (crece por fuera de la cápsula), se estira hacia el destino y vuelve a posarse."""

    chosen = Signal(int)
    H, BAR = 44, 36  # alto total (con sitio para que la gota crezca) y alto de la cápsula

    def __init__(self, names, parent=None) -> None:
        super().__init__(parent)
        self.setFixedHeight(self.H)
        lay = QHBoxLayout(self)
        lay.setContentsMargins(8, 0, 8, 0)
        lay.setSpacing(0)
        self.group = QButtonGroup(self)
        self.buttons: list[QPushButton] = []
        for i, name in enumerate(names):
            b = QPushButton(name)
            b.setObjectName("segment")  # invisible: el texto lo pinta esta clase, para poder deformarlo
            b.setCheckable(True)
            b.setFocusPolicy(Qt.NoFocus)  # Espacio y Enter son de las transiciones: ningún botón se los queda
            b.setFixedHeight(self.H)
            b.installEventFilter(self)
            self.group.addButton(b, i)
            self.buttons.append(b)
            lay.addWidget(b)
        self.cur, self._x, self._w, self._lift = 0, 0.0, 0.0, 0.0
        self.buttons[0].setChecked(True)
        self.group.idClicked.connect(self.chosen)
        self._from = self._to = (0.0, 0.0)  # bordes (izquierdo, derecho) de la gota al salir y al llegar
        self._anim = QVariantAnimation(self)
        self._anim.setDuration(480)
        self._anim.setStartValue(0.0)
        self._anim.setEndValue(1.0)
        self._anim.valueChanged.connect(self._flow)

    def eventFilter(self, _obj, ev) -> bool:
        if ev.type() in (QEvent.Enter, QEvent.Leave):
            self.update()
        return False

    def _edges_of(self, i: int) -> tuple[float, float]:
        g = self.buttons[i].geometry()
        return float(g.x()) - 4.0, float(g.x() + g.width()) + 4.0

    def setCurrent(self, i: int) -> None:
        self.buttons[i].setChecked(True)
        if i == self.cur:
            return
        self.cur = i
        self._anim.stop()
        self._from, self._to = (self._x, self._x + self._w), self._edges_of(i)  # sale de donde esté, aunque vaya a medias
        if self.isVisible():
            self._anim.start()
        else:
            self._flow(1.0)

    def _flow(self, t: float) -> None:
        """El borde de adelante llega primero y el de atrás lo alcanza."""
        lead, trail = 1 - (1 - min(t * 1.5, 1.0)) ** 3, t * t * (3 - 2 * t)
        kl, kr = (trail, lead) if self._to[0] >= self._from[0] else (lead, trail)
        a = self._from[0] + (self._to[0] - self._from[0]) * kl
        b = self._from[1] + (self._to[1] - self._from[1]) * kr
        self._x, self._w, self._lift = a, b - a, math.sin(math.pi * min(t, 1.0))
        self.update()

    def resizeEvent(self, ev) -> None:
        super().resizeEvent(ev)
        self.layout().activate()
        self._anim.stop()
        self._from = self._to = self._edges_of(self.cur)
        self._flow(1.0)

    def _labels(self, p: QPainter, color: QColor | None = None) -> None:
        for b in self.buttons:
            p.setPen(color or _white(235 if b.underMouse() else 150))
            p.drawText(QRectF(b.geometry()), int(Qt.AlignCenter), b.text())

    def paintEvent(self, _e) -> None:
        p = QPainter(self)
        p.setRenderHints(QPainter.Antialiasing | QPainter.TextAntialiasing)
        f = QFont(self.font())
        f.setWeight(QFont.DemiBold)
        p.setFont(f)
        top = (self.H - self.BAR) / 2
        paint_glass(p, QRectF(0.75, top + 0.75, self.width() - 1.5, self.BAR - 1.5), self.BAR / 2 - 0.75, 0.9)

        lift = self._lift
        half = (self.BAR - 6) / 2 + lift * 6.0  # en reposo cabe en la cápsula; en vuelo la rebasa
        drop = QRectF(self._x - lift * 2, self.H / 2 - half, self._w + lift * 4, 2 * half)
        drop = drop & QRectF(self.rect()).adjusted(0.75, 0.75, -0.75, -0.75)
        path = QPainterPath()
        path.addRoundedRect(drop, drop.height() / 2, drop.height() / 2)
        outside = QPainterPath()
        outside.addRect(QRectF(self.rect()))
        p.save()
        p.setClipPath(outside - path)
        self._labels(p)
        p.restore()
        p.save()
        p.setClipPath(path)
        p.fillPath(path, QColor(0, 0, 0, int(150 * lift)))  # en vuelo es más transparente: se ve a través
        c = drop.center()
        zoom = 1.04 + 0.20 * lift
        p.translate(c)
        p.scale(zoom, zoom)
        p.translate(-c)
        self._labels(p, _white(255))
        p.restore()
        body = QLinearGradient(drop.topLeft(), drop.bottomLeft())
        body.setColorAt(0.0, _white(62 - 30 * lift))
        body.setColorAt(0.5, _white(34 - 24 * lift))
        body.setColorAt(1.0, _white(52 - 14 * lift))
        p.fillPath(path, body)
        p.setBrush(Qt.NoBrush)
        p.setPen(QPen(QBrush(_diagonal(drop, ((0.0, 235), (0.3, 90), (0.5, 50), (0.7, 80), (1.0, 200)))), 1.2))
        p.drawPath(path)
