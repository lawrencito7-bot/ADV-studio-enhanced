"""Dibuja un escenario de mentira para probar y fotografiar el programa sin cámaras: python tools/escenario.py carpeta"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H = 1280, 720
ingles = "--english" in sys.argv
salida = Path(sys.argv[1])
salida.mkdir(parents=True, exist_ok=True)
Y, X = np.mgrid[0:H, 0:W].astype(float)
azar = np.random.default_rng(7)


def letra(px):
    for n in ("seguisb.ttf", "segoeuib.ttf", "DejaVuSans-Bold.ttf", "arialbd.ttf"):
        try:
            return ImageFont.truetype(n, px)
        except OSError:
            continue
    return ImageFont.load_default(px)


def luces(focos):
    """Fondo oscuro con haces de luz que bajan del techo. Cada foco: x arriba, x abajo, ancho, color, fuerza."""
    im = np.zeros((H, W, 3)) + np.array([10, 11, 16]) * (1 - Y[..., None] / H * 0.5)
    for arriba, abajo, ancho, color, fuerza in focos:
        centro = arriba + (abajo - arriba) * Y / H
        radio = 14 + ancho * Y / H
        haz = np.exp(-((X - centro) / radio) ** 2 * 2.2) * (1 - 0.55 * Y / H)
        charco = np.exp(-(((X - abajo) / (ancho * 1.5)) ** 2 + ((Y - H * 0.86) / 42) ** 2)) * 1.2
        im += (haz + charco)[..., None] * np.array(color) * fuerza
    for _ in range(26):  # luces desenfocadas del fondo
        x, y, r = azar.uniform(0, W), azar.uniform(H * 0.28, H * 0.6), azar.uniform(5, 16)
        im += (np.exp(-(((X - x) ** 2 + (Y - y) ** 2) / r**2) ** 2))[..., None] * np.array([90, 78, 60]) * azar.uniform(0.2, 0.9)
    return Image.fromarray(np.clip(im, 0, 255).astype("uint8"))


def persona(d, x, y, k, guitarra=False, borde=(0, 0, 0)):
    """Silueta de medio cuerpo; (x, y) es la base del cuello y k el tamaño."""
    d.ellipse((x - 24 * k, y - 66 * k, x + 24 * k, y - 4 * k), fill=borde)
    d.rounded_rectangle((x - 11 * k, y - 14 * k, x + 11 * k, y + 22 * k), 4 * k, fill=borde)
    d.polygon([(x - 62 * k, y + 50 * k), (x - 50 * k, y + 20 * k), (x - 16 * k, y + 8 * k), (x + 16 * k, y + 8 * k), (x + 50 * k, y + 20 * k),
               (x + 62 * k, y + 50 * k), (x + 52 * k, y + 250 * k), (x - 52 * k, y + 250 * k)], fill=borde)
    d.rectangle((x - 40 * k, y + 245 * k, x - 6 * k, y + 430 * k), fill=borde)
    d.rectangle((x + 6 * k, y + 245 * k, x + 40 * k, y + 430 * k), fill=borde)
    if guitarra:
        d.ellipse((x - 62 * k, y + 120 * k, x + 28 * k, y + 205 * k), fill=borde)
        d.line((x - 10 * k, y + 158 * k, x + 150 * k, y + 62 * k), fill=borde, width=int(13 * k))


def con_siluetas(fondo, dibujar):
    capa = Image.new("L", (W, H), 0)
    dibujar(ImageDraw.Draw(capa))
    # Un filo de luz alrededor de cada silueta, como si los focos estuvieran detrás.
    filo = capa.filter(ImageFilter.GaussianBlur(7))
    im = Image.composite(Image.new("RGB", (W, H), (255, 214, 158)), fondo, filo.point(lambda v: int(v * 0.34)))
    return Image.composite(Image.new("RGB", (W, H), (9, 9, 12)), im, capa.filter(ImageFilter.GaussianBlur(0.8)))


def piso(d):
    d.rectangle((0, H * 0.9, W, H), fill=255)


calido, frio = (255, 190, 120), (120, 160, 255)
central = luces([(300, 610, 120, calido, 0.75), (980, 680, 120, calido, 0.75), (120, 240, 90, frio, 0.35), (1160, 1040, 90, frio, 0.35)])


def predicador(d):
    piso(d)
    persona(d, 640, 300, 1.15, borde=255)
    d.polygon([(560, 470), (720, 470), (700, 660), (580, 660)], fill=255)
    d.rectangle((545, 458, 735, 474), fill=255)
    d.line((676, 458, 660, 392), fill=255, width=5)


con_siluetas(central, predicador).save(salida / "central.png")
banda = luces([(160, 300, 110, frio, 0.6), (620, 640, 130, calido, 0.8), (1080, 980, 110, frio, 0.6), (420, 480, 70, calido, 0.35)])


def musicos(d):
    piso(d)
    persona(d, 300, 330, 0.95, guitarra=True, borde=255)
    persona(d, 640, 280, 1.1, borde=255)
    d.line((690, 300, 700, 650), fill=255, width=6)
    d.line((690, 300, 655, 282), fill=255, width=10)
    persona(d, 985, 330, 0.95, guitarra=True, borde=255)


con_siluetas(banda, musicos).save(salida / "lateral.png")
aviso = luces([(200, 300, 240, calido, 0.35), (1100, 1000, 240, frio, 0.25)]).filter(ImageFilter.GaussianBlur(14))
d = ImageDraw.Draw(aviso)
d.text((96, 250), "Welcome" if ingles else "Bienvenidos", font=letra(112), fill="white")
d.text((102, 396), "Sunday, 10:00" if ingles else "Domingo, 10:00", font=letra(46), fill=(232, 176, 74))
aviso.save(salida / "anuncios.png")
logo = Image.new("RGBA", (420, 140), (0, 0, 0, 0))
d = ImageDraw.Draw(logo)
d.rounded_rectangle((0, 0, 419, 139), 36, fill=(12, 14, 20, 215))
marca = Image.open(Path(__file__).parent.parent / "assets/logo.png").convert("RGBA").resize((96, 96))
logo.alpha_composite(marca, (24, 22))
d.text((136, 40), "My church" if ingles else "Mi iglesia", font=letra(50), fill="white")
logo.save(salida / "logo.png")
