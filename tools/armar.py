"""Junta el programa y el motor de OBS en una carpeta lista para usar: python tools/armar.py adv-studio.exe motor.whl salida"""
import shutil
import sys
import zipfile
from pathlib import Path

exe, whl, salida = map(Path, sys.argv[1:4])
RAIZ = "pylibobs/_libs/windows/x86_64/"
SOBRA = ("obs64.exe",)  # el programa OBS completo no hace falta

shutil.rmtree(salida, ignore_errors=True)
salida.mkdir(parents=True)
with zipfile.ZipFile(whl) as z:
    for n in z.namelist():
        if n.startswith(RAIZ) and not n.endswith("/") and n.removeprefix(RAIZ) not in SOBRA:
            destino = salida / n.removeprefix(RAIZ)
            destino.parent.mkdir(parents=True, exist_ok=True)
            destino.write_bytes(z.read(n))
shutil.copy2(exe, salida / "ADV-Studio.exe")
shutil.copy2(Path(__file__).parent.parent / "LICENSE", salida / "LICENSE.txt")
for f in ("obs.dll", "libobs-d3d11.dll", "data/libobs/default.effect", "core/win-dshow/win-dshow.dll"):
    if not (salida / f).is_file():
        sys.exit(f"Falta {f} en el motor")
print("Listo:", salida, round(sum(f.stat().st_size for f in salida.rglob("*") if f.is_file()) / 1e6), "MB")
