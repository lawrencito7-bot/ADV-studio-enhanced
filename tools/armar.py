"""Junta el programa, el motor de OBS y el de voz en una carpeta lista para usar:
python tools/armar.py adv-studio.exe carpeta_de_los_whl salida"""
import shutil
import sys
import zipfile
from pathlib import Path

exe, ruedas, salida = map(Path, sys.argv[1:4])
RAIZ = Path(__file__).parent.parent
# paquete -> (carpeta dentro del paquete, dónde queda, qué archivos)
PARTES = {
    "pylibobs": ("pylibobs/_libs/windows/x86_64/", "", lambda n: n != "obs64.exe"),  # el programa OBS completo no hace falta
    "vosk": ("vosk/", "voz/", lambda n: n.endswith(".dll")),
}

shutil.rmtree(salida, ignore_errors=True)
salida.mkdir(parents=True)
for paquete, (dentro, donde, sirve) in PARTES.items():
    (rueda,) = ruedas.glob(f"{paquete}-*.whl")
    with zipfile.ZipFile(rueda) as z:
        for n in z.namelist():
            corto = n.removeprefix(dentro)
            if n.startswith(dentro) and not n.endswith("/") and sirve(corto):
                destino = salida / donde / corto
                destino.parent.mkdir(parents=True, exist_ok=True)
                destino.write_bytes(z.read(n))
shutil.copy2(exe, salida / "ADV-Studio.exe")
shutil.copy2(RAIZ / "LICENSE", salida / "LICENSE.txt")
for f in ("obs.dll", "libobs-d3d11.dll", "data/libobs/default.effect", "core/win-dshow/win-dshow.dll", "voz/libvosk.dll"):
    if not (salida / f).is_file():
        sys.exit(f"Falta {f} en el motor")
print("Listo:", salida, round(sum(f.stat().st_size for f in salida.rglob("*") if f.is_file()) / 1e6), "MB")
