"""Saca los íconos de una imagen grande del logo: python recursos/iconos.py leito-1024.png"""
import sys
from pathlib import Path
from PIL import Image

aqui = Path(__file__).parent
grande = Image.open(sys.argv[1]).convert("RGBA")
for n in (64, 256, 512):
    grande.resize((n, n), Image.LANCZOS).save(aqui / f"leito-{n}.png", optimize=True)
grande.save(aqui / "leito.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
