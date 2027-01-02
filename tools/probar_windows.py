"""Prueba el programa ya armado en Windows: graba de verdad, escucha una voz y maneja la ventana desde la red.
Uso: python tools/probar_windows.py carpeta_del_programa carpeta_de_resultados [audio_con_un_versículo.wav]
Con mediamtx.exe en la carpeta mediamtx también prueba a transmitir."""
import base64
import ctypes
import io
import json
import math
import socket
import struct
import subprocess
import sys
import threading
import time
import urllib.request
from pathlib import Path

import av
from PIL import Image, ImageGrab

exe = (Path(sys.argv[1]) / "ADV-Studio.exe").resolve()
res = Path(sys.argv[2]).resolve()
res.mkdir(parents=True, exist_ok=True)
AZUL, NARANJA = (30, 74, 138), (210, 120, 30)
REGISTRO = Path.home() / "AppData/Roaming/ADV-Studio-Rust/registro.txt"
fallas = []


def cerca(a, b, margen=28):
    return all(abs(x - y) <= margen for x, y in zip(a, b))


def revisar(bien, problema):
    if not bien:
        fallas.append(problema)


def foto(nombre, im):
    """Guarda una imagen y deja una copia chica en el registro, para verla sin bajar nada."""
    im.save(res / f"{nombre}.png")
    b = io.BytesIO()
    im.convert("RGB").resize((1280, im.height * 1280 // im.width)).save(b, "JPEG", quality=60)
    t = base64.b64encode(b.getvalue()).decode()
    for i in range(0, len(t), 3000):
        print(f"IMG:{nombre}:{i // 3000}:{len(t)}:{t[i:i + 3000]}", flush=True)


def correr(modo, ruta, espera, dice=""):
    try:
        codigo = subprocess.run([str(exe), modo, str(ruta)], timeout=espera).returncode
    except subprocess.TimeoutExpired:
        codigo = f"no terminó en {espera} segundos"
    nota = ruta / "prueba.txt" if ruta.is_dir() else ruta.with_suffix(".txt")
    texto = nota.read_text(encoding="utf-8") if nota.exists() else "Sin resultado escrito"
    print(texto)
    revisar(dice in texto, f"{modo} no dijo «{dice}»")
    revisar(codigo == 0, f"{modo} terminó con {codigo}")
    if codigo != 0:
        print("--- registro de", modo, "---")
        print("\n".join(REGISTRO.read_text(encoding="utf-8", errors="replace").splitlines()[-60:]) if REGISTRO.exists() else "no hay")
        print("---")
    return codigo == 0


def consola_wifi(parar):
    """Como WiFi Audio Sender: un tono de 440 Hz en paquetes VBAN estéreo de 16 bits."""
    s, n, k = socket.socket(socket.AF_INET, socket.SOCK_DGRAM), 0, 0
    inicio = time.perf_counter()
    while not parar.is_set():
        pcm = b"".join(struct.pack("<hh", *([int(9000 * math.sin((k + i) * 2 * math.pi * 440 / 48000))] * 2)) for i in range(256))
        s.sendto(b"VBAN" + bytes((3, 255, 1, 1)) + b"Consola".ljust(16, b"\0") + struct.pack("<I", n) + pcm, ("127.0.0.1", 6980))
        n, k = n + 1, k + 256
        time.sleep(max(0, inicio + k / 48000 - time.perf_counter()))


# 1. Grabar sin ventana: fundido de azul a naranja, overlay, título, audio por la red, un clip y capítulos.
carpeta = res / "grabar"
carpeta.mkdir(exist_ok=True)
parar = threading.Event()
threading.Thread(target=consola_wifi, args=(parar,), daemon=True).start()
if correr("--prueba", carpeta, 120):
    (video,) = carpeta.glob("culto-*.mp4")
    with av.open(str(video)) as c:
        cuadros = [f.to_image() for f in c.decode(video=0)]
        audio = len(c.streams.audio)
        capitulos = [x["metadata"].get("title", "") for x in c.chapters()] if hasattr(c, "chapters") else None
    with av.open(str(video)) as c:
        muestras = [abs(float(v)) for f in c.decode(audio=0) for v in f.to_ndarray()[0][::50]]
    fuerza = math.sqrt(sum(v * v for v in muestras) / len(muestras))
    medio = lambda im: im.getpixel((im.width // 2, im.height // 2))
    ultimo = cuadros[-1]
    esquina = ultimo.getpixel((int(ultimo.width * 0.85), int(ultimo.height * 0.15)))
    abajo = ultimo.crop((0, int(ultimo.height * 0.7), ultimo.width // 2, ultimo.height)).convert("L")
    print("Cuadros:", len(cuadros), cuadros[0].size, "pistas de audio:", audio, "fuerza del audio:", round(fuerza, 3),
          "primer color:", medio(cuadros[0]), "último:", medio(ultimo), "overlay:", esquina,
          "brillo del título:", abajo.getextrema()[1], "capítulos dentro del MP4:", capitulos)
    foto("ultimo_cuadro", ultimo)
    revisar(200 <= len(cuadros) <= 290, "el video no dura unos 8 segundos")
    revisar(cerca(esquina, AZUL), "no se ve el overlay en la grabación")
    revisar(abajo.getextrema()[1] >= 220, "no se ve el título en la grabación")
    revisar(cerca(medio(cuadros[0]), AZUL) and cerca(medio(ultimo), NARANJA), "los colores grabados no son los esperados")
    revisar(audio == 1 and fuerza > 0.05, "no se grabó el audio que llegó por la red")
    revisar(capitulos is None or "Testimonio" in capitulos, "faltan los capítulos dentro del MP4")
    notas = video.with_suffix(".capitulos.txt")
    print("Capítulos para YouTube:", notas.read_text(encoding="utf-8") if notas.exists() else "ninguno (el video es muy corto)")
    clips = list((carpeta / "clips").glob("*.mp4"))
    revisar(len(clips) == 1, "no se guardó el clip")
    for clip in clips:
        with av.open(str(clip)) as c:
            n = sum(1 for _ in c.decode(video=0))
        print("Clip:", clip.name, n, "cuadros")
        revisar(n > 60, "el clip quedó muy corto")
parar.set()

# 2. Una voz cita un versículo y el programa lo sugiere.
if len(sys.argv) > 3:
    correr("--prueba-voz", Path(sys.argv[3]).resolve(), 240)

# 3. Transmitir a dos servidores a la vez (RTMP y SRT) y recibirlo del otro lado.
servidor = Path("mediamtx/mediamtx.exe").resolve()
if servidor.exists():
    with open(res / "mediamtx.txt", "w") as nota:
        m = subprocess.Popen([str(servidor)], cwd=servidor.parent, stdout=nota, stderr=nota)
    recibido = {}

    def recibir(nombre):
        fin = time.time() + 40
        while time.time() < fin and nombre not in recibido:
            try:
                with av.open(f"rtsp://127.0.0.1:8554/{nombre}", options={"rtsp_transport": "tcp"}, timeout=5) as c:
                    for i, f in enumerate(c.decode(video=0)):
                        if i == 30:
                            im = f.to_image()
                            recibido[nombre] = (im.size, im.getpixel((300, 300)), len(c.streams.audio))
                            break
            except Exception:  # noqa: BLE001 - todavía no llega
                time.sleep(0.5)

    hilos = [threading.Thread(target=recibir, args=(n,), daemon=True) for n in ("live/uno", "dos")]
    [h.start() for h in hilos]
    carpeta = res / "transmitir"
    carpeta.mkdir(exist_ok=True)
    correr("--prueba-transmitir", carpeta, 120, "No se pudo conectar con el servidor")
    [h.join(5) for h in hilos]
    print("Recibido en los servidores:", recibido)
    for n in ("live/uno", "dos"):
        revisar(n in recibido and cerca(recibido[n][1], AZUL) and recibido[n][2] == 1, f"no llegó la transmisión a {n}")
    m.kill()

# 4. La ventana: que los videos se vean encima de la interfaz y que obedezca al celular.
p = subprocess.Popen([str(exe), "--colores"])
time.sleep(12)


def pedir(ruta, datos=None):
    r = urllib.request.Request("http://127.0.0.1:8765" + ruta, headers={"X-Pin": "123456", "Content-Type": "application/json"},
                               data=None if datos is None else json.dumps(datos).encode())
    with urllib.request.urlopen(r, timeout=10) as f:
        return f.status, f.read()


def parte(im, color):
    chica = im.convert("RGB").resize((im.width // 8, im.height // 8), Image.NEAREST)
    puntos = [chica.getpixel((x, y)) for x in range(chica.width) for y in range(chica.height)]
    return sum(cerca(q, color) for q in puntos) / len(puntos)


def tecla(*codigos):
    for c in codigos:
        ctypes.windll.user32.keybd_event(c, 0, 0, 0)
    for c in reversed(codigos):
        ctypes.windll.user32.keybd_event(c, 0, 2, 0)
    time.sleep(3)


if p.poll() is not None:
    fallas.append(f"la ventana se cerró sola con {p.returncode}")
else:
    im = ImageGrab.grab()
    foto("ventana", im)
    for nombre, color in (("Vista previa", NARANJA), ("En vivo", AZUL)):
        n = parte(im, color)
        print(f"{nombre}: {n:.1%} de la pantalla")
        revisar(n >= 0.03, f"no se ve el video de {nombre}")
    try:
        estado = json.loads(pedir("/api/state")[1])
        print("Escenas desde el celular:", [(s["name"], s["live"]) for s in estado["scenes"]])
        cuadro = b""
        for _ in range(20):
            codigo, cuadro = pedir("/api/frame")
            if codigo == 200:
                break
            time.sleep(0.3)
        vivo = Image.open(io.BytesIO(cuadro))
        print("Imagen en el celular:", vivo.size, vivo.getpixel((200, 100)))
        revisar(cerca(vivo.getpixel((200, 100)), AZUL), "el celular no ve lo que está al aire")
        estado = json.loads(pedir("/api/scene", {"mode": "cut"})[1])
        revisar(estado["scenes"][1]["live"], "el celular no pudo cambiar la escena")
        time.sleep(2)
        codigo, cuadro = pedir("/api/frame")
        revisar(cerca(Image.open(io.BytesIO(cuadro)).getpixel((200, 100)), NARANJA), "después del corte el celular no ve la escena nueva")
    except Exception as e:  # noqa: BLE001
        fallas.append(f"el control desde el celular falló: {e!r}")
    tecla(0x11, 0x4D)  # Ctrl+M: Multiview
    im = ImageGrab.grab()
    foto("multiview", im)
    print(f"Con el Multiview abierto: azul {parte(im, AZUL):.1%}, naranja {parte(im, NARANJA):.1%}")
    tecla(0x1B)
    foto("despues", ImageGrab.grab())
    revisar(p.poll() is None, "se cerró al usar el Multiview")
    subprocess.run(["taskkill", "/PID", str(p.pid)], check=False)  # cierre normal, como la X
    try:
        codigo = p.wait(20)
        revisar(codigo == 0, f"al cerrar terminó con {codigo}")
    except subprocess.TimeoutExpired:
        p.kill()
        fallas.append("no se cerró en 20 segundos")

if REGISTRO.exists():
    print("--- registro ---", *REGISTRO.read_text(encoding="utf-8", errors="replace").splitlines()[:60], sep="\n")
if fallas:
    sys.exit("FALLÓ: " + "; ".join(fallas))
print("Todo bien")
