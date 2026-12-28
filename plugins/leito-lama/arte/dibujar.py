"""Dibuja las capas de la ventana de El Leito Lama y las pasa a PNG al doble de tamaño, con Chrome.

    python plugins/leito-lama/arte/dibujar.py

El gato es el del logo (recursos/leito.svg), sin la boca: esa la dibuja y la mueve el plugin."""
import re, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image

aqui = Path(__file__).parent
logo = (aqui.parents[2] / "recursos" / "leito.svg").read_text(encoding="utf8")
CHROME = sys.argv[1] if len(sys.argv) > 1 else r"C:\Program Files\Google\Chrome\Application\chrome.exe"
ANCHO, ALTO = 420, 640

DEFS = """<defs>
 <linearGradient id="cielo" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2b3a7a"/><stop offset=".42" stop-color="#e0607a"/><stop offset=".72" stop-color="#ffb050"/><stop offset="1" stop-color="#ffe08a"/></linearGradient>
 <linearGradient id="oro" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe9a6"/><stop offset=".45" stop-color="#d79a35"/><stop offset="1" stop-color="#7d4a12"/></linearGradient>
 <linearGradient id="madera" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8a4b26"/><stop offset="1" stop-color="#54290f"/></linearGradient>
 <linearGradient id="tunica" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b93a2c"/><stop offset="1" stop-color="#6d1420"/></linearGradient>
 <linearGradient id="manto" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffcf4a"/><stop offset="1" stop-color="#d98a16"/></linearGradient>
 <linearGradient id="pelo" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fba544"/><stop offset="1" stop-color="#e47c22"/></linearGradient>
 <radialGradient id="borde" cx=".5" cy=".38" r=".75"><stop offset=".45" stop-color="#1a0d18" stop-opacity="0"/><stop offset="1" stop-color="#1a0d18" stop-opacity=".62"/></radialGradient>
 <radialGradient id="halo"><stop offset="0" stop-color="#fff6cf"/><stop offset=".35" stop-color="#ffe596" stop-opacity=".8"/><stop offset="1" stop-color="#ffcf6a" stop-opacity="0"/></radialGradient>
 <filter id="sombra" x="-30%" y="-30%" width="160%" height="170%"><feDropShadow dx="0" dy="5" stdDeviation="5" flood-color="#1a0a12" flood-opacity=".5"/></filter>
</defs>"""

def muro():
    """Piedras en hiladas corridas, con tamaños que cambian pero siempre iguales entre corridas."""
    s, n = [], 7
    for fila, y in enumerate(range(-6, 640, 44)):
        x = -20 - (fila % 2) * 34
        while x < ANCHO:
            n = (n * 73 + 41) % 997
            w = 58 + n % 34
            tono = ["#6b5668", "#74607a", "#604b5e", "#7b6470"][n % 4]
            s.append(f'<rect x="{x+2}" y="{y+2}" width="{w-4}" height="40" rx="9" fill="{tono}"/><path d="M{x+11} {y+7}h{w-24}" stroke="#a58f9f" stroke-opacity=".35" stroke-width="2" stroke-linecap="round"/>')
            x += w
    return "".join(s)

ARCO = "M92 420V150C92 74 140 26 210 26s118 48 118 124v270z"
fondo = f"""<rect width="420" height="640" fill="#3d2d3f"/>{muro()}
<clipPath id="arco"><path d="{ARCO}"/></clipPath>
<path d="{ARCO}" fill="none" stroke="#2a1b2b" stroke-width="26"/><path d="{ARCO}" fill="none" stroke="#a9826a" stroke-width="16"/>
<g clip-path="url(#arco)"><rect x="80" y="10" width="260" height="410" fill="url(#cielo)"/>
 <circle cx="210" cy="150" r="170" fill="url(#halo)"/>
 <path d="M80 300l44-46 34 26 40-60 46 62 38-34 60 58v120H80z" fill="#7a3f74"/><path d="M80 340c60-40 100-20 140-34s80-12 130 20v100H80z" fill="#3f2a5a"/></g>
<g stroke="#ffd166" stroke-width="1.4" fill="none"><path d="M28 0v66M392 0v66"/></g>
<g id="faroles">{"".join(f'<g transform="translate({x} 66)"><circle cy="24" r="42" fill="url(#halo)" opacity=".5"/><path d="M-11 0h22l5 9v30l-5 9h-22l-5-9V9z" fill="url(#oro)"/><rect x="-10" y="11" width="20" height="26" rx="4" fill="#fff0b8"/></g>' for x in (28, 392))}</g>
<rect width="420" height="640" fill="url(#borde)"/>"""

rayas = 'fill="none" stroke="#c85a12" stroke-width="7" stroke-linecap="round"'
cuerpo = f"""<g filter="url(#sombra)">
 <path d="M58 440C50 330 92 262 150 246h120c58 16 100 84 92 194z" fill="url(#tunica)"/>
 <path d="M150 246c18 22 38 34 60 34s42-12 60-34l-10-22H160z" fill="url(#pelo)"/>
 <path d="M176 262c10 12 21 18 34 18s24-6 34-18l-6 74c-8 14-48 14-56 0z" fill="#fff1dc"/>
 <path d="M150 243c-34 8-66 40-82 92 70 34 150 60 222 105h72c2-26 0-50-6-70C286 336 200 300 150 243z" fill="url(#manto)"/>
 <path d="M126 262c40 52 124 92 220 134M100 286c50 50 130 86 232 134" fill="none" stroke="#a8620c" stroke-opacity=".55" stroke-width="4" stroke-linecap="round"/>
 <path d="M310 268c26 24 44 66 48 118" fill="none" stroke="#e2604a" stroke-opacity=".5" stroke-width="5" stroke-linecap="round"/>
</g>
<g filter="url(#sombra)">
 <path d="M66 372c10-34 54-30 86-28 18 0 30-6 42-14l14 34c-26 26-66 40-104 40-26 0-44-10-38-32z" fill="url(#pelo)"/>
 <path d="M354 372c-10-34-54-30-86-28-18 0-30-6-42-14l-14 34c26 26 66 40 104 40 26 0 44-10 38-32z" fill="url(#pelo)"/>
 <g {rayas}><path d="M100 350c-5 10-6 18-4 27M126 346c-4 11-4 20-1 29M320 350c5 10 6 18 4 27M294 346c4 11 4 20 1 29"/></g>
 <path d="M208 270c-13-4-24 8-27 26-4 24-6 50 4 66 6 9 16 11 23 8z" fill="#fba544"/><path d="M212 270c13-4 24 8 27 26 4 24 6 50-4 66-6 9-16 11-23 8z" fill="#f79a34"/>
 <path d="M210 272v98" stroke="#a84c10" stroke-width="3" stroke-linecap="round"/>
 <path d="M194 280c-3 10-4 18-4 26M226 280c3 10 4 18 4 26" fill="none" stroke="#c85a12" stroke-width="3" stroke-linecap="round"/>
</g>
<g fill="#6b2f14">{"".join(f'<circle cx="{x}" cy="{y}" r="6.5"/><circle cx="{x-2}" cy="{y-2}" r="2" fill="#d98a52"/>' for x, y in [(168,300),(163,314),(161,329),(163,344),(170,357),(252,300),(257,314),(259,329),(257,344),(250,357)])}</g>"""

# Del logo se quita la boca; lo demás queda igual.
adentro = re.search(r"<svg[^>]*>(.*)</svg>", logo, re.S).group(1)
adentro, n = re.subn(r'\s*<path d="M256 360v14.*?/>', '<path d="M256 356v12" stroke="#7a3410" stroke-width="8" stroke-linecap="round"/>', adentro)
assert n == 1, "cambió la boca del logo"
cabeza = f'<g filter="url(#sombra)"><g transform="translate(94 24) scale(.453)">{adentro}</g></g>'

def tornillo(x, y): return f'<circle cx="{x}" cy="{y}" r="4.5" fill="url(#oro)" stroke="#5b3510"/><path d="M{x-2.5} {y-2}l5 4" stroke="#5b3510" stroke-width="1.4"/>'
panel = f"""<g filter="url(#sombra)">
 <path d="M34 418c-16 0-22 10-22 24v164c0 14 8 22 22 22h352c14 0 22-8 22-22V442c0-14-6-24-22-24z" fill="url(#madera)" stroke="#2b1208" stroke-width="2"/>
 <g fill="none" stroke="#3d1c0a" stroke-opacity=".5" stroke-width="1.5"><path d="M16 452c60-8 90 8 150 0s150-6 238 2M16 500c40-6 60 4 76 2M330 498c30 6 50-4 74 0M16 560c90 8 160-8 230 0s110 6 158-2M16 612c80-6 180 8 388-2"/></g>
 <path d="M96 392h228c14 0 22 8 22 20s-8 22-22 22H96c-14 0-22-8-22-22s8-20 22-20z" fill="url(#oro)" stroke="#5b3510" stroke-width="1.5"/>
 <path d="M98 397h224c10 0 17 6 17 15s-7 17-17 17H98c-10 0-17-8-17-17s7-15 17-15z" fill="#4d1420"/>
</g>
<text x="210" y="420" text-anchor="middle" font-family="Cooper Black,Berlin Sans FB Demi,Candara,sans-serif" font-weight="700" font-size="21" letter-spacing="1.5" fill="#ffd98a">El Leito Lama</text>
{tornillo(24,432)}{tornillo(396,432)}{tornillo(24,614)}{tornillo(396,614)}
<rect x="66" y="444" width="288" height="98" rx="10" fill="url(#oro)" stroke="#3d1c0a"/>
<clipPath id="tabla"><rect x="72" y="450" width="276" height="86" rx="6"/></clipPath>
<g clip-path="url(#tabla)"><rect x="72" y="450" width="276" height="86" fill="#17323a"/>
 <g stroke="#2ba398" stroke-opacity=".35">{"".join(f'<path d="M{72+276*i/12:.1f} 450v86"/>' for i in range(1,12))}{"".join(f'<path d="M72 {450+86*i/4:.1f}h276"/>' for i in range(1,4))}</g>
 <path d="M72 536c50-34 90-20 138-46s90-30 138-40v86z" fill="#2ba398" opacity=".16"/></g>"""

for nombre, dibujo in [("fondo", fondo), ("cuerpo", cuerpo), ("cabeza", cabeza), ("panel", panel)]:
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{ANCHO}" height="{ALTO}" viewBox="0 0 {ANCHO} {ALTO}">{DEFS}{dibujo}</svg>'
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as t:
        t = Path(t)
        (t / "a.html").write_text(f"<!doctype html><meta charset=utf8><style>body{{margin:0;overflow:hidden}}svg{{display:block}}</style>{svg}", encoding="utf8")
        subprocess.run([CHROME, "--headless", "--disable-gpu", "--hide-scrollbars", f"--user-data-dir={t/'p'}", "--force-device-scale-factor=2", "--default-background-color=00000000", f"--window-size={ANCHO},{ALTO}", f"--screenshot={t/'a.png'}", (t / "a.html").as_uri()], check=True, capture_output=True, timeout=60)
        im = Image.open(t / "a.png").convert("RGBA")
        assert im.size == (ANCHO * 2, ALTO * 2), im.size
    if nombre == "fondo":
        im = im.convert("RGB")
    im.save(aqui / f"{nombre}.png", optimize=True)
