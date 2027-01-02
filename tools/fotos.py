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
from ctypes import wintypes
from pathlib import Path

from PIL import ImageGrab

exe, res = (Path(sys.argv[1]) / "ADV-Studio.exe").resolve(), Path(sys.argv[2]).resolve()
ingles = "--english" in sys.argv
esc = res / "escenario"
subprocess.run([sys.executable, str(Path(__file__).parent / "escenario.py"), str(esc)], check=True)
biblia = esc / "biblia.txt"
biblia.write_text("\n".join([  # Reina-Valera 1909, de dominio público
    "Juan 3:14 Y como Moisés levantó la serpiente en el desierto, así es necesario que el Hijo del hombre sea levantado;",
    "Juan 3:15 Para que todo aquel que en él creyere, no se pierda, sino que tenga vida eterna.",
    "Juan 3:16 Porque de tal manera amó Dios al mundo, que ha dado á su Hijo unigénito, para que todo aquel que en él cree, no se pierda, mas tenga vida eterna.",
    "Juan 3:17 Porque no envió Dios á su Hijo al mundo para que condene al mundo, mas para que el mundo sea salvo por él.",
    "Juan 3:18 El que en él cree, no es condenado; mas el que no cree, ya es condenado, porque no creyó en el nombre del unigénito Hijo de Dios.",
    "Salmos 23:1 Jehová es mi pastor; nada me faltará.",
    "Salmos 23:2 En lugares de delicados pastos me hará yacer: Junto á aguas de reposo me pastoreará.",
]), encoding="utf-8")
n = (lambda es, en: en if ingles else es)
img = lambda nombre, archivo: {"type": "image", "name": nombre, "settings": {"file": str(esc / archivo)}}
item = lambda i: {"input": i, "transform": {"pct": 100, "x": 0, "y": 0}, "visible": True}
inputs = [img(n("Cámara central", "Center camera"), "central.png"), img(n("Cámara lateral", "Side camera"), "lateral.png"),
          img(n("Anuncios", "Announcements"), "anuncios.png"), img("Logo", "logo.png"),
          {"type": "wifi", "name": n("Púlpito", "Pulpit"), "settings": {"port": 6980}},
          {"type": "wifi", "name": n("Alabanza", "Worship"), "settings": {"port": 6981}},
          {"type": "wifi", "name": n("Música", "Music"), "settings": {"port": 6982}, "volume": 0.5}]
escenas = [(n("Predicación", "Sermon"), [0]), (n("Alabanza", "Worship"), [1, 0]), (n("Anuncios", "Announcements"), [2]), (n("Bienvenida", "Welcome"), [1])]
pip = {"input": 0, "transform": {"pct": 30, "x": 410, "y": 224}, "visible": True}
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
    im.save(res / f"{nombre}.png")
    b = io.BytesIO()
    im.save(b, "JPEG", quality=82)
    t = base64.b64encode(b.getvalue()).decode()
    for i in range(0, len(t), 4000):
        print(f"IMG:{nombre}:{t[i:i + 4000]}")


clic(130, 510)  # segunda escena a Vista previa
clic(493, 283)  # overlay 1: el logo
clic(-340, 606)  # el primer título guardado
tecla(0x11, 0x4C)  # Ctrl+L
tecla(0x11, 0x52)  # Ctrl+R: grabar, para que haya momentos y clips
time.sleep(3)
foto("produccion")
clic(-88, 390)  # Momentos
foto("momentos")
clic(-684, 34)  # Biblia
clic(560, 204)
tecla(0x11, 0x4C)
tecla(0x11, 0x42)  # Ctrl+B
foto("biblia")
clic(-488, 34)  # Audio
foto("audio")
clic(-585, 34)  # Producción
tecla(0x11, 0x42)
clic(-368, 34)
foto("ajustes")
tecla(0x11, 0x52)
tecla(0x1B)
tecla(0x11, 0x4D)  # Ctrl+M
time.sleep(3)
im = ImageGrab.grab().convert("RGB")
im.save(res / "multiview.png")
foto("multiview")
subprocess.run(["taskkill", "/PID", str(p.pid)], check=False)
time.sleep(4)
p.kill()
(datos / "config.json").unlink()
