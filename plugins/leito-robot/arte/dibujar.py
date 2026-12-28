"""Dibuja el fondo de la ventana de Leito Robot y lo pasa a PNG al doble de tamaño, con Chrome.

    python plugins/leito-robot/arte/dibujar.py

Las luces de la cara, la voz y las perillas las pone el plugin encima."""
import subprocess, sys, tempfile
from pathlib import Path
from PIL import Image

aqui = Path(__file__).parent
CHROME = sys.argv[1] if len(sys.argv) > 1 else r"C:\Program Files\Google\Chrome\Application\chrome.exe"
ANCHO, ALTO = 520, 600

def remache(x, y, r=3.5): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="#8fa3b8"/><circle cx="{x-r*.3}" cy="{y-r*.3}" r="{r*.4}" fill="#f4f9ff"/>'
def espejo(s): return s + f'<g transform="translate(520 0) scale(-1 1)">{s}</g>'

taller = "".join(f'<rect x="{(i*131)%560-20}" y="{(i*67)%330}" width="{40+i*37%70}" height="{22+i*29%40}" rx="3" fill="none" stroke="#3a4d6b" stroke-width="1.5" opacity=".55"/>' for i in range(22))
cables = espejo('<path d="M-10 300C60 300 70 250 128 246M-10 326C70 330 84 280 132 268" fill="none" stroke="#111a28" stroke-width="13"/><path d="M-10 298C60 298 70 248 128 244" fill="none" stroke="#e4713a" stroke-width="7"/><path d="M-10 324C70 328 84 278 132 266" fill="none" stroke="#2ba398" stroke-width="7"/>')
oreja = espejo('<path d="M142 128C124 78 126 40 136 20c4-8 13-9 20-3 26 20 46 40 62 62z" fill="url(#lata)" stroke="#51647c" stroke-width="2"/><path d="M152 96c-5-22-4-38 0-50 14 11 25 22 34 33z" fill="#e4713a"/>' + remache(146, 112))
audifono = espejo('<rect x="96" y="150" width="46" height="84" rx="20" fill="url(#naranja)" stroke="#8a3f17" stroke-width="2"/><rect x="108" y="168" width="9" height="48" rx="4.5" fill="#ffd9a8"/><rect x="134" y="158" width="16" height="68" rx="8" fill="#1b2635"/>')
bigotes = espejo('<g fill="none" stroke="#aebfd2" stroke-width="3" stroke-linecap="round"><path d="M128 262l-52-10M130 276l-54 8"/></g>')
dibujo = f"""<defs>
 <linearGradient id="lata" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#eef5fc"/><stop offset=".38" stop-color="#a9bccf"/><stop offset=".5" stop-color="#7f94ab"/><stop offset=".62" stop-color="#b9cadb"/><stop offset="1" stop-color="#677b92"/></linearGradient>
 <linearGradient id="naranja" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffb066"/><stop offset="1" stop-color="#d95f20"/></linearGradient>
 <linearGradient id="caja" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#33445c"/><stop offset="1" stop-color="#222f42"/></linearGradient>
 <radialGradient id="luz" cx=".5" cy=".36" r=".62"><stop offset="0" stop-color="#4d6f9c"/><stop offset="1" stop-color="#1c2738"/></radialGradient>
 <filter id="s" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="6" stdDeviation="7" flood-color="#060a12" flood-opacity=".6"/></filter>
</defs>
<rect width="520" height="600" fill="url(#luz)"/>{taller}{cables}
<g filter="url(#s)">{oreja}
 <path d="M210 322h100l14 34H196z" fill="#5b6f87"/><path d="M204 332h112M200 344h120" stroke="#3a4b60" stroke-width="4"/>
 <path d="M124 176C128 96 186 66 260 66s132 30 136 110v64c0 58-58 88-136 88s-136-30-136-88z" fill="url(#lata)" stroke="#51647c" stroke-width="2"/>
 <path d="M124 190C122 92 184 50 260 50s138 42 136 140" fill="none" stroke="#1b2635" stroke-width="17"/><path d="M124 188C122 92 184 50 260 50s138 42 136 138" fill="none" stroke="url(#naranja)" stroke-width="11"/>
 <g fill="none" stroke="#e4713a" stroke-width="8" stroke-linecap="round"><path d="M260 76v36M232 80l5 26M288 80l-5 26"/></g>
 {remache(170,112)}{remache(350,112)}{remache(172,306)}{remache(348,306)}{remache(260,318)}
</g>
{bigotes}<g filter="url(#s)">{audifono}</g>
<path d="M150 158c0-18 12-28 30-28h160c18 0 30 10 30 28v78c0 34-40 54-110 54s-110-20-110-54z" fill="#0d1420" stroke="#d8e4f0" stroke-width="3"/>
<path d="M162 150c2-6 8-10 18-10h70l-34 70c-20 0-40 0-54-4z" fill="#fff" opacity=".05"/>
<path d="M250 213h20c4 0 6 4 3 7l-9 9c-2 2-6 2-8 0l-9-9c-3-3-1-7 3-7z" fill="#e8636b"/>
<g filter="url(#s)"><rect x="12" y="344" width="496" height="244" rx="14" fill="url(#caja)" stroke="#52688a" stroke-width="1.5"/></g>
<rect x="26" y="368" width="468" height="82" rx="7" fill="#0d1420"/>
{remache(24,356)}{remache(496,356)}{remache(24,576)}{remache(496,576)}
<path d="M40 492h440" stroke="#0d1420" stroke-width="2" opacity=".6"/>"""
svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{ANCHO}" height="{ALTO}" viewBox="0 0 {ANCHO} {ALTO}">{dibujo}</svg>'
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as t:
    t = Path(t)
    (t / "a.html").write_text(f"<!doctype html><meta charset=utf8><style>body{{margin:0;overflow:hidden}}svg{{display:block}}</style>{svg}", encoding="utf8")
    subprocess.run([CHROME, "--headless", "--disable-gpu", "--hide-scrollbars", f"--user-data-dir={t/'p'}", "--force-device-scale-factor=2", f"--window-size={ANCHO},{ALTO}", f"--screenshot={t/'a.png'}", (t / "a.html").as_uri()], check=True, capture_output=True, timeout=60)
    im = Image.open(t / "a.png").convert("RGB")
    assert im.size == (ANCHO * 2, ALTO * 2), im.size
im.save(aqui / "fondo.png", optimize=True)
