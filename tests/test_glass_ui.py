"""Diseño nuevo: selector de pantallas, respuesta al mouse, textos con «…» y hojas de estilo."""
import os
import unittest
from types import SimpleNamespace
from unittest import mock

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from PySide6.QtCore import QEvent, QPoint, Qt  # noqa: E402
from PySide6.QtWidgets import QApplication, QPushButton  # noqa: E402
from PySide6.QtTest import QTest  # noqa: E402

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


class LightTest(unittest.TestCase):
    """La luz se mueve cuadro a cuadro con step(); aquí se llama a mano, sin temporizador ni mouse."""

    def setUp(self):
        self.g = glass.GlassFrame()
        self.g.resize(400, 300)

    def run_to(self, x, y, frames=60, active=True):
        pos = self.g.mapToGlobal(QPoint(x, y))
        return [self.g.step(pos, True, active) for _ in range(frames)]

    def test_sigue_al_cursor_y_se_detiene_al_llegar(self):
        self.run_to(100, 100, 1)
        self.run_to(300, 200, 1)
        self.assertTrue(100 < self.g.pos_.x() < 300)  # con inercia: no salta
        moving = self.run_to(300, 200)
        self.assertAlmostEqual(self.g.pos_.x(), 300, delta=1)
        self.assertEqual(self.g.hover, 1.0)
        self.assertFalse(moving[-1])  # quieta: no repinta más

    def test_brilla_al_acercarse_y_se_apaga_lejos(self):
        self.run_to(-40, 150)
        self.assertTrue(0.0 < self.g.hover < 1.0)
        self.run_to(-900, 150)
        self.assertEqual(self.g.hover, 0.0)

    def test_sin_ventana_activa_se_apaga(self):
        self.run_to(100, 100)
        self.run_to(100, 100, active=False)
        self.assertEqual(self.g.hover, 0.0)

    def test_la_gota_se_levanta_se_estira_y_termina_en_su_sitio(self):
        seg = glass.Segmented(("Biblia", "Producción", "Audio"))
        seg.show()
        app.processEvents()
        seg.setCurrent(2)
        seg._anim.stop()
        seg._flow(0.4)
        self.assertGreater(seg._w, seg.buttons[2].width() + 8)
        self.assertGreater(seg._lift, 0.5)
        seg._flow(1.0)
        self.assertEqual((seg._x, seg._x + seg._w), seg._edges_of(2))
        self.assertAlmostEqual(seg._lift, 0.0, places=6)


class ButtonGlassTest(unittest.TestCase):
    def setUp(self):
        self.fx = glass.ButtonGlass()

    def polish(self, b):
        self.assertFalse(self.fx.eventFilter(b, QEvent(QEvent.Polish)))  # nunca se queda con el evento

    def test_una_sola_capa_que_no_estorba_al_clic_y_sigue_el_tamano(self):
        b = QPushButton("Corte")
        self.polish(b)
        lens = b._lens
        self.polish(b)
        self.assertIs(b._lens, lens)
        self.assertTrue(lens.testAttribute(Qt.WA_TransparentForMouseEvents))
        b.resize(140, 32)
        self.fx.eventFilter(b, QEvent(QEvent.Resize))
        self.assertEqual((lens.size(), lens.radius), (b.size(), 16.0))

    def test_el_selector_no_lleva_capas(self):
        seg = glass.Segmented(("A", "B"))
        self.polish(seg.buttons[0])
        self.assertFalse(hasattr(seg.buttons[0], "_lens"))


class BackdropTest(unittest.TestCase):
    """El fondo reacciona al mouse, pero en reposo es negro puro."""

    def setUp(self):
        self.b = glass.Backdrop()
        self.b.resize(900, 600)
        self.now = 100.0
        clock = mock.patch.object(glass.time, "monotonic", lambda: self.now)
        clock.start()
        self.addCleanup(clock.stop)

    def run_at(self, x, y, moved, frames=120):
        pos = self.b.mapToGlobal(QPoint(x, y))
        return [self.b.step(pos, moved, True) for _ in range(frames)]

    def color(self, x, y):
        return self.b.grab().toImage().pixelColor(x, y)

    def test_se_ilumina_en_gris_bajo_el_mouse_y_el_resto_sigue_negro(self):
        self.run_at(300, 300, True)
        c = self.color(300, 300)
        self.assertTrue(20 < c.red() < 60 and c.red() == c.green() == c.blue())
        self.assertEqual(self.color(700, 300).name(), "#000000")

    def test_quieto_se_apaga_y_deja_de_repintar(self):
        self.run_at(300, 300, True)
        self.now += glass.Backdrop.REST_S + 0.1
        self.assertFalse(self.run_at(300, 300, False)[-1])
        self.assertEqual(self.color(300, 300).name(), "#000000")

    def test_un_clic_suelta_una_onda_que_termina(self):
        QTest.mouseClick(self.b, Qt.LeftButton, pos=QPoint(450, 300))
        self.assertEqual((self.b.wave, self.b.wave_at.toPoint()), (1.0, QPoint(450, 300)))
        self.now += 10
        self.run_at(450, 300, False)
        self.assertEqual((self.b.wave, self.color(450, 300).name()), (0.0, "#000000"))


class SolidTest(unittest.TestCase):
    def test_el_fondo_es_negro_liso(self):
        b = glass.Backdrop()
        b.resize(300, 200)
        img = b.grab().toImage()
        self.assertEqual({img.pixelColor(x, y).name() for x in range(2, 298, 7) for y in range(2, 198, 7)}, {"#000000"})

    def test_el_vidrio_es_gris_neutro_y_se_pinta_una_vez_por_tamano(self):
        g = glass.GlassFrame()
        g.resize(200, 120)
        with mock.patch.object(g, "_paint_rest", wraps=g._paint_rest) as paint:
            for _ in range(4):
                img = g.grab().toImage()
            self.assertEqual(paint.call_count, 1)
        for x in range(4, 196, 12):
            c = img.pixelColor(x, 60)
            self.assertTrue(c.red() == c.green() == c.blue())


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
        self.assertIn("#segment", theme.build_qss(True, True))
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
