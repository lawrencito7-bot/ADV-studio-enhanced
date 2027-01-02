"""Manda tonos que suben y bajan por VBAN a los puertos 6980 a 6984, como si hubiera una consola: python tools/tonos.py segundos"""
import math
import socket
import struct
import sys
import time

s, inicio, n = socket.socket(socket.AF_INET, socket.SOCK_DGRAM), time.perf_counter(), 0
while (t := time.perf_counter() - inicio) < float(sys.argv[1]):
    for i, hz in enumerate((220, 330, 440, 550, 660)):
        fuerza = 9000 * (0.6 + 0.4 * math.sin(t * (2.3 + i)))
        pcm = b"".join(struct.pack("<hh", *([int(fuerza * math.sin((n * 256 + k) * 2 * math.pi * hz / 48000))] * 2)) for k in range(256))
        s.sendto(b"VBAN" + bytes((3, 255, 1, 1)) + b"Consola".ljust(16, b"\0") + struct.pack("<I", n) + pcm, ("127.0.0.1", 6980 + i))
    n += 1
    time.sleep(max(0, inicio + n * 256 / 48000 - time.perf_counter()))
