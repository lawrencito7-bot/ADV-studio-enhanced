"""Diseño nuevo: selector de pantallas, respuesta al mouse, textos con «…» y hojas de estilo."""
import os
import unittest
from types import SimpleNamespace

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from PySide6.QtCore import QEvent, Qt  # noqa: E402
from PySide6.QtGui import QFont  # noqa: E402
from PySide6.QtWidgets import QApplication, QLabel, QPushButton  # noqa: E402

import fluent_ui  # noqa: E402
import glass  # noqa: E402
import screens  # noqa: E402
import theme  # noqa: E402
import widgets  # noqa: E402

app = QApplication.instance() or QApplication([])


class SegmentedTest(unittest.TestCase):
    def test_clic_avisa_y_setcurrent_marca_sin_avisar(self):
        seg, seen = glass.Segmented(("Biblia", "Producción", "Audio")), []
        seg.chosen.connect(seen.append)
        seg.buttons[2].click()
        self.assertEqual(seen, [2])
        seg.setCurrent(1)
        self.assertEqual((seen, seg.cur), ([2], 1))
        self.assertEqual([b.isChecked() for b in seg.buttons], [False, True, False])


class HoverTest(unittest.TestCase):
    def setUp(self):
        self.fx = glass.Effects()

    def send(self, w, kind):
        self.assertFalse(self.fx.eventFilter(w, QEvent(kind)))  # nunca se queda con el evento

    def test_el_boton_recibe_una_sola_capa_que_no_estorba_al_clic(self):
        b = QPushButton("Corte")
        b.resize(100, 32)
        self.send(b, QEvent.Enter)
        layer = b._hover
        self.assertTrue(layer.testAttribute(Qt.WA_TransparentForMouseEvents))
        self.assertEqual(layer.fade.endValue(), 1.0)
        self.send(b, QEvent.Leave)
        self.assertEqual(layer.fade.endValue(), 0.0)
        self.send(b, QEvent.Enter)
        self.assertIs(b._hover, layer)

    def test_apagado_no_responde(self):
        b = QPushButton("Corte")
        b.setEnabled(False)
        self.send(b, QEvent.Enter)
        self.assertFalse(hasattr(b, "_hover"))

    def test_el_nivel_vuelve_desde_donde_este(self):
        f = glass.Fade(widgets.QWidget())
        f._set(0.4)
        f.to(0.0)
        self.assertEqual((f.startValue(), f.endValue()), (0.4, 0.0))

    def test_los_rotulos_van_en_mayusculas_sin_cambiar_el_texto(self):
        lab = QLabel("Escenas")
        lab.setObjectName("heading")
        self.send(lab, QEvent.Show)
        self.assertEqual(lab.font().capitalization(), QFont.AllUppercase)
        self.assertEqual(lab.text(), "Escenas")


class SolidTest(unittest.TestCase):
    def test_el_fondo_es_negro_liso(self):
        b = glass.Backdrop()
        b.resize(300, 200)
        img = b.grab().toImage()
        self.assertEqual({img.pixelColor(x, y).name() for x in range(2, 298, 7) for y in range(2, 198, 7)}, {"#000000"})

    def test_sin_degradados(self):
        self.assertNotIn("gradient", theme.build_qss(True, True))


class StackTest(unittest.TestCase):
    def test_sin_pestanas_en_los_bordes(self):
        st = screens.SlideStack(tabs=False)
        for n in ("Biblia", "Producción", "Audio"):
            st.add_page(n, widgets.QWidget())
        st.show()
        st.go(1, animate=False)
        self.assertEqual(st.cur, 1)
        self.assertFalse(st.left.isVisible() or st.right.isVisible())


class TileTest(unittest.TestCase):
    def test_el_mosaico_llena_el_ancho_y_conserva_16_9(self):
        t = SimpleNamespace(w=0, size=None)
        fake = SimpleNamespace(width=lambda: t.w, setFixedWidth=lambda w: setattr(t, "w", w),
                               video=SimpleNamespace(setFixedSize=lambda *s: setattr(t, "size", s)))
        widgets.InputTile.fit(fake, 194)
        self.assertEqual((t.w, t.size), (194, (160, 90)))


class StyleTest(unittest.TestCase):
    def test_las_hojas_de_estilo_se_arman_en_los_tres_modos(self):
        for dark, fluent in ((False, False), (True, False), (True, True)):
            qss = theme.build_qss(dark, fluent)
            self.assertNotIn("{{", qss)
            self.assertEqual(qss.count("{"), qss.count("}"))
        self.assertIn("#segmented", theme.build_qss(True, True))
        self.assertNotIn("#mute", theme.build_qss(False, False))  # las reglas nuevas no tocan el clásico

    def test_texto_largo_no_ensancha(self):
        lab = widgets.ElidedLabel("Un nombre de cámara larguísimo")
        self.assertEqual(lab.minimumWidth(), 10)
        self.assertEqual(lab.text(), "Un nombre de cámara larguísimo")

    def test_clasico_conserva_el_tamano_de_los_mosaicos(self):
        if not fluent_ui.on():
            self.assertEqual(widgets.InputTile.video_size(), (112, 63))


if __name__ == "__main__":
    unittest.main()
