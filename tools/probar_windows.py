"""Prueba el programa ya armado en Windows: graba de verdad y mira que el video se vea en la ventana.
Uso: python tools/probar_windows.py carpeta_del_programa carpeta_de_resultados"""
import subprocess
import sys
import time
from pathlib import Path

import av
from PIL import Image, ImageGrab

exe = (Path(sys.argv[1]) / "ADV-Studio.exe").resolve()
res = Path(sys.argv[2]).resolve()
res.mkdir(parents=True, exist_ok=True)
AZUL, NARANJA = (30, 74, 138), (210, 120, 30)
fallas = []


def cerca(a, b, margen=28):
    return all(abs(x - y) <= margen for x, y in zip(a, b))


# 1. Grabar sin ventana, con un fundido de azul a naranja, un overlay y un título.
video = res / "grabacion.mp4"
try:
    codigo = subprocess.run([str(exe), "--prueba", str(video)], timeout=120).returncode
except subprocess.TimeoutExpired:
    codigo = "no terminó en 2 minutos"
nota = video.with_suffix(".txt")
print(nota.read_text(encoding="utf-8") if nota.exists() else "Sin resultado escrito")
if codigo != 0:
    fallas.append(f"la grabación terminó con {codigo}")
else:
    with av.open(str(video)) as c:
        cuadros = [f.to_image() for f in c.decode(video=0)]
        audio = len(c.streams.audio)
    medio = lambda im: im.getpixel((im.width // 2, im.height // 2))
    print("Cuadros:", len(cuadros), "tamaño:", cuadros[0].size, "pistas de audio:", audio,
          "primer color:", medio(cuadros[0]), "último:", medio(cuadros[-1]))
    if not 150 <= len(cuadros) <= 210:
        fallas.append("el video no dura unos 6 segundos")
    ultimo = cuadros[-1]
    esquina = ultimo.getpixel((int(ultimo.width * 0.85), int(ultimo.height * 0.15)))
    abajo = ultimo.crop((0, int(ultimo.height * 0.7), ultimo.width // 2, ultimo.height)).convert("L")
    print("Overlay:", esquina, "brillo máximo del título:", abajo.getextrema()[1])
    ultimo.save(res / "ultimo_cuadro.png")
    if not cerca(esquina, AZUL):
        fallas.append("no se ve el overlay en la grabación")
    if abajo.getextrema()[1] < 220:
        fallas.append("no se ve el título en la grabación")
    if not cerca(medio(cuadros[0]), AZUL) or not cerca(medio(cuadros[-1]), NARANJA):
        fallas.append("los colores grabados no son los esperados")
    if audio != 1:
        fallas.append("falta la pista de audio")

# 2. Abrir la ventana y buscar los dos colores: si aparecen, OBS dibuja encima de GPUI.
p = subprocess.Popen([str(exe), "--colores"])
time.sleep(12)
if p.poll() is not None:
    fallas.append(f"la ventana se cerró sola con {p.returncode}")
else:
    im = ImageGrab.grab()
    im.save(res / "ventana.png")
    chica = im.convert("RGB").resize((im.width // 8, im.height // 8), Image.NEAREST)
    puntos = [chica.getpixel((x, y)) for x in range(chica.width) for y in range(chica.height)]
    for nombre, color in (("Vista previa", NARANJA), ("En vivo", AZUL)):
        parte = sum(cerca(q, color) for q in puntos) / len(puntos)
        print(f"{nombre}: {parte:.1%} de la pantalla")
        if parte < 0.03:
            fallas.append(f"no se ve el video de {nombre}")
    subprocess.run(["taskkill", "/PID", str(p.pid)], check=False)  # cierre normal, como la X
    try:
        if p.wait(20) != 0:
            fallas.append(f"al cerrar terminó con {p.returncode}")
    except subprocess.TimeoutExpired:
        p.kill()
        fallas.append("no se cerró en 20 segundos")

if fallas:
    sys.exit("FALLÓ: " + "; ".join(fallas))
print("Todo bien")
