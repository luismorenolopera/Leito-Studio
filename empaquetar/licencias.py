"""Junta las licencias de las bibliotecas que van dentro del programa: python3 licencias.py SALIDA [DESTINO]"""
import json
import subprocess
import sys
from pathlib import Path

def cargo(*args):
    return subprocess.run(["cargo", *args], check=True, capture_output=True, text=True, encoding="utf8").stdout

destino = sys.argv[2] if len(sys.argv) > 2 else "x86_64-unknown-linux-gnu"
usados = set()
for linea in cargo("tree", "-p", "leito-studio", "-p", "leito-lama", "-p", "leito-robot", "-e", "normal", "--target", destino, "--prefix", "none", "-f", "{p}").splitlines():
    if not linea.strip():
        continue
    nombre, version = linea.split()[:2]
    usados.add((nombre, version.lstrip("v")))
partes, sin_texto = [], []
for p in sorted(json.loads(cargo("metadata", "--format-version", "1"))["packages"], key=lambda p: p["name"]):
    if (p["name"], p["version"]) not in usados or p["source"] is None:
        continue
    carpeta = Path(p["manifest_path"]).parent
    textos = sorted(f for f in carpeta.rglob("*") if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UFL", "OFL")))
    partes.append(f"{'=' * 80}\n{p['name']} {p['version']} ({p.get('license') or 'ver texto'})\n{p.get('repository') or ''}\n")
    if not textos:
        sin_texto.append(p["name"])
    for f in textos:
        partes.append(f"--- {f.relative_to(carpeta)}\n{f.read_text(encoding='utf8', errors='replace').strip()}\n")
Path(sys.argv[1]).write_text("Leito Studio usa estas bibliotecas de código abierto.\n\n" + "\n".join(partes), encoding="utf8")
print(f"{len(usados)} bibliotecas; sin archivo de licencia propio: {', '.join(sin_texto) or 'ninguna'}")
