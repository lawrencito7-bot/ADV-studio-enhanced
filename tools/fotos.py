"""Fotos del programa en Windows para la documentación: python tools/fotos.py carpeta_del_programa carpeta_de_fotos
Usa imágenes dibujadas por escenario.py en lugar de cámaras y maneja la ventana con el mouse y el teclado."""
import base64
import ctypes
import io
import json
import os
import subprocess
import sys
import time
import urllib.request
from ctypes import wintypes
from pathlib import Path

from PIL import ImageGrab

exe, res = (Path(sys.argv[1]) / "ADV-Studio.exe").resolve(), Path(sys.argv[2]).resolve()
ingles = "--english" in sys.argv
esc = res / "escenario"
subprocess.run([sys.executable, str(Path(__file__).parent / "escenario.py"), str(esc), *sys.argv[3:]], check=True)
n = (lambda es, en: en if ingles else es)
# Juan 3 en la Reina-Valera 1909 y la King James, las dos de dominio público; el resto solo llena la lista.
JUAN = n(
    ["Y como Moisés levantó la serpiente en el desierto, así es necesario que el Hijo del hombre sea levantado;",
     "Para que todo aquel que en él creyere, no se pierda, sino que tenga vida eterna.",
     "Porque de tal manera amó Dios al mundo, que ha dado á su Hijo unigénito, para que todo aquel que en él cree, no se pierda, mas tenga vida eterna.",
     "Porque no envió Dios á su Hijo al mundo para que condene al mundo, mas para que el mundo sea salvo por él.",
     "El que en él cree, no es condenado; mas el que no cree, ya es condenado, porque no creyó en el nombre del unigénito Hijo de Dios."],
    ["And as Moses lifted up the serpent in the wilderness, even so must the Son of man be lifted up:",
     "That whosoever believeth in him should not perish, but have eternal life.",
     "For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life.",
     "For God sent not his Son into the world to condemn the world; but that the world through him might be saved.",
     "He that believeth on him is not condemned: but he that believeth not is condemned already, because he hath not believed in the name of the only begotten Son of God."])
LIBROS = n("Génesis Éxodo Levítico Números Deuteronomio Josué Jueces Rut Salmos Proverbios Isaías Jeremías Daniel Mateo Marcos Lucas Juan Hechos Romanos",
           "Genesis Exodus Leviticus Numbers Deuteronomy Joshua Judges Ruth Psalms Proverbs Isaiah Jeremiah Daniel Matthew Mark Luke John Acts Romans").split()
juan = n("Juan", "John")
biblia = esc / "biblia.txt"
biblia.write_text("\n".join([f"{x} {c}:1 ..." for x in LIBROS for c in range(1, 22) if (x, c) != (juan, 3)]
                            + [f"{juan} 3:{14 + i} {x}" for i, x in enumerate(JUAN)]), encoding="utf-8")
img = lambda nombre, archivo: {"type": "image", "name": nombre, "settings": {"file": str(esc / archivo)}}
item = lambda i: {"input": i, "transform": {"pct": 100, "x": 0, "y": 0}, "visible": True}
inputs = [img(n("Cámara central", "Center camera"), "central.png"), img(n("Cámara lateral", "Side camera"), "lateral.png"),
          img(n("Anuncios", "Announcements"), "anuncios.png"), img("Logo", "logo.png"),
          {"type": "wifi", "name": n("Púlpito", "Pulpit"), "settings": {"port": 6980}},
          {"type": "wifi", "name": n("Alabanza", "Worship"), "settings": {"port": 6981}},
          {"type": "wifi", "name": n("Música", "Music"), "settings": {"port": 6982}, "volume": 0.5},
          {"type": "wifi", "name": n("Coro", "Choir"), "settings": {"port": 6983}, "volume": 0.7},
          {"type": "wifi", "name": n("Piano", "Keys"), "settings": {"port": 6984}, "volume": 0.8}]
escenas = [(n("Predicación", "Sermon"), [0]), (n("Alabanza", "Worship"), [1, 0]), (n("Anuncios", "Announcements"), [2]), (n("Bienvenida", "Welcome"), [1])]
pip = {"input": 0, "transform": {"pct": 30, "x": -410, "y": -224}, "visible": True}
cfg = {"language": n("es", "en"), "bible_path": str(biblia), "master_volume": 1.0, "remote_enabled": True, "remote_pin": "123456",
       "titles": [["Ana Pérez", n("Pastora", "Pastor")], ["Luis Gómez", n("Alabanza", "Worship")], ["Marta Ruiz", n("Invitada", "Guest")]],
       "scenes": [{"name": a, "items": [item(i) if k == 0 else pip for k, i in enumerate(v)]} for a, v in escenas],
       "overlays": ["Logo"] + [None] * 7, "overlay_cfg": [{"pos": "tr", "size": 17, "key": "fade", "ms": 300}]}
datos = Path(os.environ["APPDATA"]) / "ADV-Studio-Rust"
datos.mkdir(parents=True, exist_ok=True)
(datos / "config.json").write_text(json.dumps({"config": cfg, "inputs": inputs}), encoding="utf-8")

sys.path.insert(0, str(Path(__file__).parent))
u = ctypes.windll.user32
u.SetProcessDPIAware()
subprocess.Popen([sys.executable, str(Path(__file__).parent / "tonos.py"), "90"])
p = subprocess.Popen([str(exe)])
time.sleep(14)
h = u.FindWindowW(None, "ADV Studio")
r = wintypes.RECT()
ctypes.windll.dwmapi.DwmGetWindowAttribute(h, 9, ctypes.byref(r), ctypes.sizeof(r))  # sin la sombra
ancho, alto = r.right - r.left, r.bottom - r.top
print("Ventana:", (r.left, r.top, ancho, alto))


def clic(x, y):
    """En una ventana de 1440 × 860; los negativos cuentan desde la derecha o desde abajo."""
    u.SetCursorPos(r.left + (x if x >= 0 else ancho + x), r.top + (y if y >= 0 else alto + y))
    time.sleep(0.2)
    u.mouse_event(2, 0, 0, 0, 0)
    u.mouse_event(4, 0, 0, 0, 0)
    time.sleep(0.8)


def tecla(*codigos):
    for c in codigos:
        u.keybd_event(c, 0, 0, 0)
    for c in reversed(codigos):
        u.keybd_event(c, 0, 2, 0)
    time.sleep(0.8)


def foto(nombre):
    u.SetCursorPos(r.left + ancho // 2, r.top + alto - 3)
    time.sleep(2.2)  # que se apague la luz del mouse
    im = ImageGrab.grab((r.left, r.top, r.right, r.bottom)).convert("RGB")
    nombre += n("", "_en")
    im.save(res / f"{nombre}.png")
    b = io.BytesIO()
    im.save(b, "JPEG", quality=84)
    t = base64.b64encode(b.getvalue()).decode()
    for vuelta in range(2):  # dos veces: el registro de GitHub a veces pierde una línea
        for i in range(0, len(t), 3000):
            print(f"IMG:{nombre}:{i // 3000}:{len(t)}:{t[i:i + 3000]}", flush=True)


def celular(ruta, datos):
    p = urllib.request.Request("http://127.0.0.1:8765" + ruta, headers={"X-Pin": "123456", "Content-Type": "application/json"}, data=json.dumps(datos).encode())
    urllib.request.urlopen(p, timeout=10).read()


CTRL, F1, F2, F3 = 0x11, 0x70, 0x71, 0x72
clic(130, 468)  # la escena de alabanza a Vista previa
clic(493, 283)  # overlay 1: el logo
clic(1150, 587)  # el primer título guardado
tecla(CTRL, 0x4C)  # Ctrl+L: mostrarlo
tecla(CTRL, 0x52)  # Ctrl+R: grabar, para que haya momentos y clips
time.sleep(6)
foto("produccion")
clic(1396, 521)
foto("estilo")
tecla(0x1B)
tecla(CTRL, 0x4C)
clic(1338, 390)  # Momentos
for _ in range(3):
    tecla(0x0D)  # Enter: corte
    time.sleep(4)
celular("/api/verse", {"act": "search", "ref": f"{juan} 3:16"})
celular("/api/verse", {"act": "show"})
time.sleep(5)
celular("/api/mark", {"name": n("Testimonio", "Testimony")})
tecla(CTRL, 0x47)  # Ctrl+G: guardar un clip
time.sleep(3)
foto("momentos")
tecla(F1)
foto("biblia")
tecla(F3)
foto("audio")
tecla(F2)
celular("/api/verse", {"act": "hide"})
tecla(CTRL, 0x52)
tecla(CTRL, 0x4D)  # Ctrl+M: Multiview
time.sleep(3)
foto("multiview")
subprocess.run(["taskkill", "/PID", str(p.pid)], check=False)
time.sleep(5)
p.kill()
(datos / "config.json").unlink()
