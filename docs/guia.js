// La página: la portada, el gato, el avance de los tutoriales, el recorrido y los atajos.
'use strict';

/** Leito baila lo que suena: cabeza con el bombo, ojos con el aplauso, orejas con el resto. */
const Gato = (() => {
  const svg = $('#leito');
  // Si el sistema pide menos animaciones, solo se encienden los audífonos, a menos que la persona pida el baile.
  const quieto = matchMedia('(prefers-reduced-motion: reduce)');
  let apagar;
  const mover = (clase) => {
    svg.classList.remove(clase);
    void svg.getBoundingClientRect();
    svg.classList.add(clase);
  };
  return {
    bailar(k, golpes) {
      if (k < 0) return svg.classList.remove('cabeza', 'ojos', 'orejas', 'luz');
      if (golpes.includes('bombo')) {
        svg.classList.add('luz');
        clearTimeout(apagar);
        apagar = setTimeout(() => svg.classList.remove('luz'), 160);
      }
      if (quieto.matches && !svg.classList.contains('baila')) return;
      if (golpes.includes('bombo')) mover('cabeza');
      if (golpes.includes('aplauso')) mover('ojos');
      if (golpes.includes('charles') || golpes.includes('guacharaca')) mover('orejas');
    },
    /** Botón para quien tiene las animaciones apagadas; null si no hace falta. */
    boton() {
      if (!quieto.matches) return '';
      const b = crear('<button type="button" aria-pressed="false">Que Leito baile</button>');
      b.addEventListener('click', () => {
        const si = svg.classList.toggle('baila');
        b.setAttribute('aria-pressed', si);
        if (si && !Sonido.algoSuena()) ritmo.boton.alternar();
      });
      return b;
    },
  };
})();

const portada = $('.mesa-portada');
const ritmo = new Pasos(
  $('.mesa-cuerpo', portada),
  [
    { nombre: 'Bombo', golpe: 'bombo', color: COLOR.mostaza },
    { nombre: 'Aplauso', golpe: 'aplauso', color: COLOR.coral },
    { nombre: 'Guacharaca', golpe: 'guacharaca', color: COLOR.turquesa },
  ],
  { inicio: ['x...x...x...x...', '....x.......x...', 'x.xxx.xxx.xxx.xx'], alPaso: (k, g) => Gato.bailar(k, g) },
);
$('.mesa-barra', portada).append(ritmo.boton, crear('<span class="tenue">98 ppm</span>'), Gato.boton());

// La barra de arriba manda sobre lo que esté sonando, como en el programa.
{
  const boton = $('.transporte-tocar');
  const reloj = $('.reloj b');
  const pintar = (si) => {
    boton.innerHTML = si ? ICONO_PARAR : ICONO_TOCAR;
    boton.setAttribute('aria-label', si ? 'Parar' : 'Tocar');
    boton.classList.toggle('sonando', si);
  };
  boton.addEventListener('click', () => (Sonido.algoSuena() ? Sonido.parar() : ritmo.boton.alternar()));
  Sonido.alAvanzar((k) => {
    pintar(k !== null);
    reloj.textContent = k === null ? '1:01' : `${Math.floor(k / 16) + 1}:${String((k % 16) + 1).padStart(2, '0')}`;
  });
  pintar(false);
}

// ---------- Tutoriales ----------

const Avance = {
  clave: 'leito-avance',
  leer() {
    try {
      return new Set(JSON.parse(localStorage.getItem(this.clave)) || []);
    } catch {
      return new Set();
    }
  },
  anotar(id) {
    const s = this.leer().add(id);
    try {
      localStorage.setItem(this.clave, JSON.stringify([...s]));
    } catch {
      // Sin permiso para guardar, el avance dura lo que dure la página.
    }
  },
};

const voz = $('.voz');
const pestanas = $('.lecciones');
const panel = $('#leccion');
let abierta = null;

function pintarPestanas() {
  const hechos = Avance.leer();
  pestanas.innerHTML = '';
  TUTORIALES.forEach((t, i) => {
    const b = crear(`<button type="button" role="tab" id="t-${t.id}" aria-controls="leccion" aria-selected="${t.id === abierta}" tabindex="${t.id === abierta ? 0 : -1}"><span class="numero">${hechos.has(t.id) ? '✓' : i + 1}</span><span>${t.titulo}<small>${hechos.has(t.id) ? 'Terminado' : t.minutos + ' min'}</small></span></button>`);
    b.classList.toggle('hecho', hechos.has(t.id));
    b.addEventListener('click', () => (abrir(t.id), $('#tutoriales').scrollIntoView()));
    pestanas.append(b);
  });
}

pestanas.addEventListener('keydown', (e) => {
  const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
  if (!d) return;
  e.preventDefault();
  const i = TUTORIALES.findIndex((t) => t.id === abierta);
  abrir(TUTORIALES[(i + d + TUTORIALES.length) % TUTORIALES.length].id);
  $(`#t-${abierta}`).focus();
});

function abrir(id) {
  Sonido.parar();
  abierta = id;
  const n = TUTORIALES.findIndex((t) => t.id === id);
  const t = TUTORIALES[n];
  pintarPestanas();
  panel.setAttribute('aria-labelledby', 't-' + id);
  panel.innerHTML = `<div class="guion"><h3>${t.titulo}</h3><p>${t.entrada}</p><ol></ol><div class="guion-botones"><button type="button" class="muestrame">Hazlo por mí</button><button type="button" class="reiniciar">Empezar de nuevo</button></div></div>
    <div class="taller"><div class="mesa"><div class="mesa-barra"></div><div class="mesa-cuerpo"></div></div><div class="cierre" hidden></div></div>`;
  let hechos = 0;
  let pasos = [];
  const T = {
    revisar() {
      if (!pasos.length) return;
      const antes = hechos;
      while (hechos < pasos.length && pasos[hechos].ver()) hechos++;
      if (hechos !== antes) pintar(true);
    },
  };
  const mesa = { cuerpo: $('.mesa-cuerpo', panel), barra: $('.mesa-barra', panel) };
  pasos = t.montar(mesa, T);
  const lista = $('ol', panel);
  lista.innerHTML = pasos.map((p) => `<li>${p.texto}</li>`).join('');
  const muestra = $('.muestrame', panel);
  const pintar = (hablar) => {
    [...lista.children].forEach((li, i) => {
      li.classList.toggle('hecho', i < hechos);
      i === hechos ? li.setAttribute('aria-current', 'step') : li.removeAttribute('aria-current');
    });
    const fin = hechos === pasos.length;
    muestra.hidden = fin;
    if (hablar) voz.textContent = fin ? `Terminaste: ${t.titulo}.` : `Paso ${hechos} listo. Sigue: ${lista.children[hechos].textContent}`;
    if (!fin) return;
    Avance.anotar(t.id);
    pintarPestanas();
    const c = $('.cierre', panel);
    const sigue = TUTORIALES[n + 1];
    c.innerHTML = `<h4>¡Listo! Así se hace en el programa</h4><p>${t.programa}</p>${t.foto ? `<img src="capturas/${t.foto}.webp" width="1440" height="860" loading="lazy" alt="Leito Studio: ${t.titulo.toLowerCase()}">` : ''}${sigue ? `<button type="button" class="boton">Seguir con «${sigue.titulo}»</button>` : '<a class="boton" href="#instalar">Instalar Leito Studio</a>'}`;
    c.hidden = false;
    const b = $('button', c);
    b && b.addEventListener('click', () => (abrir(sigue.id), $('#tutoriales').scrollIntoView(), panel.focus({ preventScroll: true })));
  };
  muestra.addEventListener('click', () => {
    const p = pasos[hechos];
    if (!p) return;
    p.hacer();
    T.revisar();
  });
  $('.reiniciar', panel).addEventListener('click', () => abrir(id));
  pintar(false);
}

{
  const hechos = Avance.leer();
  abrir((TUTORIALES.find((t) => !hechos.has(t.id)) || TUTORIALES[0]).id);
}

// ---------- Descargas ----------

// Los botones apuntan a la página de descargas; si GitHub responde, bajan el archivo directamente.
fetch('https://api.github.com/repos/luismorenolopera/Leito-Studio/releases/latest')
  .then((r) => (r.ok ? r.json() : { assets: [] }))
  .then(({ assets }) =>
    $$('[data-archivo]').forEach((a) => {
      const f = assets.find((x) => x.name.endsWith(a.dataset.archivo));
      if (f) a.href = f.browser_download_url;
    }),
  )
  .catch(() => {});

// ---------- Recorrido por la ventana ----------

const ZONAS = [
  [25, 2.2, 'Transporte', 'Tocar, grabar y metrónomo. <b>Patrón</b> repite el trozo que editas; <b>Canción</b> toca el arreglo completo. Aquí también se cambia el tempo.'],
  [7, 40, 'Sonidos, archivos y plugins', 'Clic en un sonido para oírlo y <b>+</b> para agregarlo en un canal nuevo. En <b>Archivos</b> están tus WAV y proyectos.'],
  [48, 34, 'Arreglo y piano', 'La canción en el tiempo, de izquierda a derecha. Con <b>Piano</b> (<kbd>F7</kbd>) esta zona muestra las notas del canal elegido.'],
  [45, 82, 'Canales y mezclador', 'Cada fila es un sonido del patrón, con su volumen, su paneo y sus 16 pasos. <kbd>F9</kbd> cambia al mezclador.'],
  [88, 22, 'Controles', 'Las perillas del canal elegido, o los efectos de su pista. Clic derecho en una perilla para automatizarla.'],
  [94, 2.2, 'Medidor', 'Cuánto procesador se usa, cuántas notas suenan y la forma del sonido que sale.'],
];
const foto = $('.recorrido-foto');
const texto = $('.recorrido-texto');
const mostrar = (i) => {
  $$('button', foto).forEach((b, k) => b.setAttribute('aria-pressed', k === i));
  texto.innerHTML = `<h3>${ZONAS[i][2]}</h3><p>${ZONAS[i][3]}</p>`;
};
ZONAS.forEach(([x, y, n], i) => {
  const b = crear(`<button type="button" style="left:${x}%;top:${y}%" aria-pressed="false" aria-label="${n}">${i + 1}</button>`);
  b.addEventListener('click', () => mostrar(i));
  foto.append(b);
});
mostrar(0);

// ---------- Atajos ----------

const ATAJOS = [
  ['Espacio', 'Tocar o parar'],
  ['F5', 'Ver el arreglo'],
  ['F7', 'Ver el piano'],
  ['F6', 'Ver los canales'],
  ['F9', 'Ver el mezclador'],
  ['F10', 'Ver las conexiones'],
  ['F8', 'Grabar la entrada de audio, o terminar'],
  ['Z a M, Q a P', 'Tocar notas con el teclado'],
  ['RePág, AvPág', 'Cambiar la octava'],
  ['Clic', 'Poner una nota, un paso o un bloque'],
  ['Clic derecho', 'Borrar; sobre una perilla, abrir su menú'],
  ['Ctrl + arrastrar', 'Seleccionar varios'],
  ['Ctrl + C, Ctrl + X, Ctrl + V', 'Copiar, cortar, pegar'],
  ['Ctrl + D', 'Duplicar la selección'],
  ['Ctrl + A', 'Seleccionar todo'],
  ['Supr', 'Borrar la selección'],
  ['Ctrl + Z, Ctrl + Y', 'Deshacer, rehacer'],
  ['Ctrl + N, Ctrl + O, Ctrl + S', 'Nuevo, abrir, guardar'],
  ['Ctrl + R', 'Exportar la canción a WAV'],
  ['Rueda', 'Desplazar arriba y abajo'],
  ['Mayús + rueda', 'Desplazar de lado'],
  ['Ctrl + rueda', 'Acercar o alejar'],
  ['Mayús + arrastrar en la regla', 'Repetir una región'],
];
const simple = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
const cuerpo = $('#atajos tbody');
cuerpo.innerHTML = ATAJOS.map(([t, h]) => `<tr><td>${t.replace(/[^,+]+/g, (x) => ` <kbd>${x.trim()}</kbd> `)}</td><td>${h}</td></tr>`).join('');
$('#atajos input').addEventListener('input', (e) => {
  const q = simple(e.target.value.trim());
  let n = 0;
  [...cuerpo.rows].forEach((r, i) => {
    r.hidden = !simple(ATAJOS[i].join(' ')).includes(q);
    n += !r.hidden;
  });
  $('.sin-atajos').hidden = n > 0;
});
