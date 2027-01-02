"""Mide cuánto cuesta pintar el fondo, un panel y la respuesta al mouse del diseño nuevo. Solo informa."""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from PySide6.QtCore import QPointF
from PySide6.QtGui import QImage
from PySide6.QtWidgets import QApplication

import glass
import theme
import widgets

app = QApplication([])
W, H = 900, 300
img = QImage(W, H, QImage.Format_ARGB32_Premultiplied)


def bench(fn, n=60):
    fn()
    t = time.perf_counter()
    for _ in range(n):
        fn()
    return (time.perf_counter() - t) * 1000 / n


bg = glass.Backdrop()
bg.resize(1240, 760)
big = QImage(1240, 760, QImage.Format_ARGB32_Premultiplied)
print("fondo de ventana completo 1240x760: %.2f ms por pintura" % bench(lambda: bg.render(big)))

app.setStyleSheet(theme.build_qss(True, True))
g = glass.GlassFrame()
g.resize(W, H)
tile = widgets.LitFrame()
tile.setObjectName("tile")
tile.resize(190, 130)
tile.init_light(15.0)


def paint(w):
    img.fill(0)
    w.render(img)


print("panel %dx%d: %.2f ms" % (W, H, bench(lambda: paint(g))))
tile.hover, tile.pos_ = 1.0, QPointF(60, 40)
print("mosaico con el mouse encima: %.2f ms" % bench(lambda: paint(tile)))
print("a 25 repintados por segundo, 1 ms = %.1f%% de un núcleo" % (1 * 25 / 10))
