// Los tutoriales. Cada uno monta una mesa de trabajo y revisa los pasos mientras la persona la usa.
'use strict';

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const crear = (html) => {
  const t = document.createElement('template');
  t.innerHTML = html.trim();
  return t.content.firstElementChild;
};

const COLOR = { mostaza: '#f2b23a', coral: '#ee6a55', turquesa: '#3fb8a5', lila: '#8b98ec', rosa: '#d873b8', verde: '#96c95c' };
const ICONO_TOCAR = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 1.5v13l11-6.5z"/></svg>';
const ICONO_PARAR = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 3h10v10H3z"/></svg>';

/** Botón de tocar y parar ligado al reloj. `op()` devuelve lo que hay que tocar. */
function botonTocar(op, alTocar) {
  const b = crear(`<button type="button" class="tocar">${ICONO_TOCAR}<span>Tocar</span></button>`);
  let yo = null;
  const poner = (si) => {
    b.innerHTML = si ? ICONO_PARAR + '<span>Parar</span>' : ICONO_TOCAR + '<span>Tocar</span>';
    b.classList.toggle('sonando', si);
  };
  b.alternar = () => {
    if (Sonido.sonando(yo)) return Sonido.parar();
    const o = op();
    yo = Sonido.tocar({ ...o, alParar: () => (poner(false), o.alParar && o.alParar()) });
    poner(true);
    alTocar && alTocar();
  };
  b.addEventListener('click', b.alternar);
  return b;
}

/** Los cuadros de ritmo del panel Canales. */
class Pasos {
  constructor(sitio, canales, { alCambiar = () => {}, alTocar, tempo = 98, alPaso = () => {}, inicio } = {}) {
    this.canales = canales;
    this.n = 16;
    this.datos = canales.map((_, i) => Array.from({ length: 16 }, (_, k) => !!(inicio && inicio[i][k] === 'x')));
    this.borrador = false;
    this.alCambiar = alCambiar;
    const caja = crear('<div class="pasos"></div>');
    canales.forEach((c, f) => {
      const fila = crear(`<div class="pasos-fila" role="group" aria-label="${c.nombre}" style="--color:${c.color}"><span class="canal">${c.nombre}</span><div class="cuadros"></div></div>`);
      for (let k = 0; k < 16; k++) {
        const b = crear(`<button type="button" class="paso" data-f="${f}" data-k="${k}" aria-pressed="false" aria-label="${c.nombre}, paso ${k + 1}"></button>`);
        fila.lastElementChild.append(b);
      }
      caja.append(fila);
    });
    sitio.append(caja);
    this.caja = caja;
    let pinta = null;
    let pintados = 0;
    const cuadro = (e) => {
      const b = document.elementFromPoint(e.clientX, e.clientY);
      return b && caja.contains(b) && b.dataset.k ? [+b.dataset.f, +b.dataset.k] : null;
    };
    caja.addEventListener('contextmenu', (e) => e.preventDefault());
    caja.addEventListener('pointerdown', (e) => {
      const p = cuadro(e);
      if (!p) return;
      e.target.releasePointerCapture && e.target.hasPointerCapture(e.pointerId) && e.target.releasePointerCapture(e.pointerId);
      const borra = e.button === 2 || this.borrador;
      pinta = { f: p[0], k: p[1], v: borra ? false : !this.datos[p[0]][p[1]], borra };
      pintados = 0;
      this.poner(...p, pinta.v, pinta.borra ? 'borrar' : 'clic');
      pintados++;
    });
    caja.addEventListener('pointermove', (e) => {
      const p = pinta && cuadro(e);
      if (!p || p[0] !== pinta.f || p[1] === pinta.k) return;
      // Con un movimiento rápido el puntero se salta cuadros: se llenan los del medio.
      const paso = Math.sign(p[1] - pinta.k);
      while (pinta.k !== p[1]) {
        pinta.k += paso;
        if (this.datos[pinta.f][pinta.k] === pinta.v) continue;
        pintados++;
        this.poner(pinta.f, pinta.k, pinta.v, pinta.borra ? 'borrar' : pinta.v && pintados >= 4 ? 'arrastrar' : 'clic');
      }
    });
    window.addEventListener('pointerup', () => (pinta = null));
    window.addEventListener('pointercancel', () => (pinta = null));
    // Intro y Espacio llegan como clic sin puntero.
    caja.addEventListener('click', (e) => {
      if (e.detail !== 0 || !e.target.dataset.k) return;
      const [f, k] = [+e.target.dataset.f, +e.target.dataset.k];
      this.poner(f, k, !this.datos[f][k], this.datos[f][k] ? 'borrar' : 'clic');
    });
    caja.addEventListener('keydown', (e) => {
      const d = { ArrowLeft: [0, -1], ArrowRight: [0, 1], ArrowUp: [-1, 0], ArrowDown: [1, 0] }[e.key];
      if (!d || !e.target.dataset.k) return;
      e.preventDefault();
      const b = $(`[data-f="${+e.target.dataset.f + d[0]}"][data-k="${+e.target.dataset.k + d[1]}"]`, caja);
      b && b.focus();
    });
    this.boton = botonTocar(
      () => ({
        tempo,
        pasos: 16,
        suena: (k, t) => canales.forEach((c, f) => this.datos[f][k] && Sonido.golpes[c.golpe](t)),
        pinta: (k) => (this.ir(k), alPaso(k, canales.filter((_, f) => this.datos[f][k]).map((c) => c.golpe))),
        alParar: () => (this.ir(-1), alPaso(-1, [])),
      }),
      alTocar,
    );
    this.pintar();
  }

  poner(f, k, v, como = 'clic') {
    if (this.datos[f][k] === v) return;
    this.datos[f][k] = v;
    this.pintar();
    if (v) Sonido.golpe(this.canales[f].golpe);
    this.alCambiar(como, f, k);
  }

  pintar() {
    $$('.paso', this.caja).forEach((b) => b.setAttribute('aria-pressed', this.datos[b.dataset.f][b.dataset.k]));
  }

  ir(k) {
    $$('.paso.ahora', this.caja).forEach((b) => b.classList.remove('ahora'));
    if (k >= 0) $$(`[data-k="${k}"]`, this.caja).forEach((b) => b.classList.add('ahora'));
  }
}

/** Una perilla: se arrastra hacia arriba o abajo, o se usan las flechas. */
function perilla({ nombre, valor, texto, alMover, alMenu }) {
  const p = crear(`<div class="perilla"><div class="perilla-cara" tabindex="0" role="slider" aria-label="${nombre}" aria-valuemin="0" aria-valuemax="100"><i></i></div><b>${nombre}</b><span></span></div>`);
  const cara = $('.perilla-cara', p);
  p.poner = (v, avisar = true) => {
    p.valor = Math.max(0, Math.min(1, v));
    cara.style.setProperty('--v', p.valor);
    cara.setAttribute('aria-valuenow', Math.round(p.valor * 100));
    cara.setAttribute('aria-valuetext', texto(p.valor));
    $('span', p).textContent = texto(p.valor);
    avisar && alMover(p.valor);
  };
  cara.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    cara.focus({ preventScroll: true });
    cara.setPointerCapture(e.pointerId);
    const [y, v] = [e.clientY, p.valor];
    const mover = (m) => p.poner(v + (y - m.clientY) / 140);
    const fin = () => (cara.removeEventListener('pointermove', mover), cara.removeEventListener('pointerup', fin), cara.removeEventListener('pointercancel', fin));
    cara.addEventListener('pointermove', mover);
    cara.addEventListener('pointerup', fin);
    cara.addEventListener('pointercancel', fin);
  });
  cara.addEventListener('keydown', (e) => {
    const d = { ArrowUp: 0.05, ArrowRight: 0.05, ArrowDown: -0.05, ArrowLeft: -0.05 }[e.key];
    if (d) e.preventDefault(), p.poner(p.valor + d);
    if (alMenu && (e.key === 'ContextMenu' || e.key === 'Enter')) e.preventDefault(), alMenu();
  });
  cara.addEventListener('contextmenu', (e) => (e.preventDefault(), alMenu && alMenu()));
  p.poner(valor, false);
  return p;
}

const hercios = (f) => (f >= 1000 ? (f / 1000).toFixed(1).replace('.', ',') + ' kHz' : Math.round(f) + ' Hz');
const corteDe = (v) => 120 * (16000 / 120) ** v;

function botonBorrador(alCambiar) {
  const b = crear('<button type="button" class="borrador" aria-pressed="false" title="Para pantallas táctiles: con esto activo, tocar borra">Borrar al tocar</button>');
  b.addEventListener('click', () => {
    const si = b.getAttribute('aria-pressed') !== 'true';
    b.setAttribute('aria-pressed', si);
    alCambiar(si);
  });
  return b;
}

const NOTAS = ['Do', 'Do♯', 'Re', 'Re♯', 'Mi', 'Fa', 'Fa♯', 'Sol', 'Sol♯', 'La', 'La♯', 'Si'];
// Cumbia en La menor: Am, F, C, G. Un compás de 16 pasos cada una.
const ACORDES = [[57, 60, 64], [53, 57, 60], [55, 60, 64], [55, 59, 62]];
const RAICES = [45, 41, 48, 43];
const MELODIA = [[0, 76, 3], [4, 74, 2], [6, 72, 2], [8, 69, 6], [16, 72, 3], [20, 69, 2], [22, 72, 2], [24, 77, 6], [32, 76, 3], [36, 74, 2], [38, 72, 2], [40, 67, 6], [48, 71, 3], [52, 74, 2], [54, 71, 2], [56, 79, 6]];

const PARTES = {
  ritmo(k, t, dur, a) {
    const p = k % 16;
    if (p % 4 === 0) Sonido.golpes.bombo(t, a);
    if (p === 4 || p === 12) Sonido.golpes.aplauso(t, a);
    if (p % 4 !== 1) Sonido.golpes.guacharaca(t, a);
  },
  bajo(k, t, dur, a) {
    const r = RAICES[Math.floor(k / 16) % 4];
    const x = { 0: r, 6: r, 8: r + 7, 12: r + 12 }[k % 16];
    if (x) Sonido.instrumentos.bajo(x, t, dur * 3, a);
  },
  organo(k, t, dur, a) {
    if (k % 4 === 2) ACORDES[Math.floor(k / 16) % 4].forEach((n) => Sonido.instrumentos.organo(n, t, dur * 1.2, a));
  },
  melodia(k, t, dur, a) {
    MELODIA.filter((m) => m[0] === k % 64).forEach((m) => Sonido.instrumentos.acordeon(m[1], t, dur * m[2], a));
  },
};

const TUTORIALES = [
  {
    id: 'ritmo',
    titulo: 'Tu primer ritmo',
    minutos: 2,
    entrada: 'Un patrón es un trozo corto que se repite. Los cuadros son sus 16 pasos: cada grupo de cuatro es un tiempo.',
    foto: 'arreglo',
    programa: 'Elige <b>Archivo → Nuevo con batería básica</b>. Los cuadros están abajo, en <b>Canales</b> (<kbd>F6</kbd>). Deja el modo <b>Patrón</b> arriba para que se repita mientras lo editas y pulsa <kbd>Espacio</kbd>.',
    montar(mesa, T) {
      const s = { arrastro: false, borro: false, toco: false };
      const p = new Pasos(
        mesa.cuerpo,
        [
          { nombre: 'Bombo redondo', golpe: 'bombo', color: COLOR.mostaza },
          { nombre: 'Aplauso', golpe: 'aplauso', color: COLOR.coral },
          { nombre: 'Charles cerrado', golpe: 'charles', color: COLOR.turquesa },
          { nombre: 'Guacharaca', golpe: 'guacharaca', color: COLOR.rosa },
        ],
        {
          alCambiar(como) {
            if (como === 'arrastrar') s.arrastro = true;
            if (como === 'borrar') s.borro = true;
            T.revisar();
          },
          alTocar: () => ((s.toco = true), T.revisar()),
          alPaso: (k, g) => Gato.bailar(k, g),
        },
      );
      mesa.barra.append(p.boton, botonBorrador((v) => (p.borrador = v)));
      const hay = (f, ks) => ks.every((k) => p.datos[f][k - 1]);
      const poner = (f, ks) => ks.forEach((k) => p.poner(f, k - 1, true));
      return [
        { texto: 'Haz clic en los pasos <b>1, 5, 9 y 13</b> del <b>Bombo redondo</b>.', ver: () => hay(0, [1, 5, 9, 13]), hacer: () => poner(0, [1, 5, 9, 13]) },
        { texto: 'Pulsa <b>Tocar</b>. No hace falta parar: lo que cambies se oye en la vuelta siguiente.', ver: () => s.toco, hacer: () => p.boton.alternar() },
        { texto: 'Pon el <b>Aplauso</b> en los pasos <b>5 y 13</b>.', ver: () => hay(1, [5, 13]), hacer: () => poner(1, [5, 13]) },
        { texto: 'Mantén pulsado y <b>arrastra</b> sobre el <b>Charles cerrado</b> para pintar varios de una vez.', ver: () => s.arrastro || p.datos[2].filter(Boolean).length >= 6, hacer: () => poner(2, [1, 3, 5, 7, 9, 11, 13, 15]) },
        { texto: 'Borra uno con <b>clic derecho</b>. En pantalla táctil, activa <b>Borrar al tocar</b>.', ver: () => s.borro, hacer: () => { const f = p.datos.findLastIndex((x) => x.some(Boolean)); p.poner(f, p.datos[f].lastIndexOf(true), false, 'borrar'); } },
      ];
    },
  },
  {
    id: 'piano',
    titulo: 'Una melodía en el piano',
    minutos: 3,
    entrada: 'En el piano, más arriba es más agudo y más a la derecha es más tarde. El largo del bloque es lo que dura la nota.',
    foto: 'piano',
    programa: 'Elige un canal, por ejemplo <b>Piano eléctrico</b>, y pulsa <kbd>F7</kbd>. Con <b>Escala</b> las notas de afuera se oscurecen, y en <b>Herramientas</b> puedes arpegiar o rasguear los acordes.',
    montar(mesa, T) {
      const s = { toco: false, estiro: false, movio: false, acorde: false };
      const tono = (f) => 72 - f;
      const filas = Array.from({ length: 17 }, (_, f) => {
        const n = tono(f) % 12;
        return { nombre: n === 0 ? `Do ${tono(f) / 12 - 1}` : NOTAS[n], clase: NOTAS[n].includes('♯') ? 'negra' : '' };
      });
      const selector = crear('<label class="selector">Acorde <select><option value="0">Nota sola</option><option value="0,4,7">Mayor</option><option value="0,3,7">Menor</option></select></label>');
      const acorde = $('select', selector);
      const r = new Rejilla(mesa.cuerpo, {
        etiqueta: 'Piano de 16 pasos',
        filas,
        cols: 16,
        grupo: 4,
        alto: 21,
        filaInicial: 3,
        texto: (b) => NOTAS[tono(b.f) % 12],
        color: () => COLOR.verde,
        crear: (f, c) => acorde.value.split(',').map((d) => ({ f: f - +d, i: c, l: acorde.value === '0' ? 1 : 4 })),
        alTocar: (bs) => bs.forEach((b) => Sonido.nota('piano', tono(b.f), 0.25)),
        alCambiar(que) {
          if (que === 'estirar') s.estiro = true;
          if (que === 'mover') s.movio = true;
          if (que === 'poner' && acorde.value === '0,3,7') s.acorde = true;
          T.revisar();
        },
      });
      const tocar = botonTocar(
        () => ({
          tempo: 98,
          pasos: 16,
          suena: (k, t, dur) => {
            if (k % 4 === 0) Sonido.golpes.charles(t);
            r.bloques.filter((b) => b.i === k).forEach((b) => Sonido.instrumentos.piano(tono(b.f), t, dur * b.l));
          },
          pinta: (k) => r.ir(k),
          alParar: () => r.ir(null),
        }),
        () => ((s.toco = true), T.revisar()),
      );
      r.ir(null);
      mesa.barra.append(tocar, selector, botonBorrador((v) => (r.borrador = v)));
      const primera = () => r.bloques[0] || r.poner(3, 0) || r.bloques[0];
      return [
        { texto: 'Haz clic en cualquier cuadro para <b>poner una nota</b>. Suena al ponerla.', ver: () => r.bloques.length > 0, hacer: () => r.poner(3, 0) },
        { texto: 'Arrastra el <b>borde derecho</b> de la nota para <b>alargarla</b>.', ver: () => s.estiro, hacer: () => { const b = primera(); b.l = Math.min(4, 16 - b.i); r.avisar('estirar', b); } },
        { texto: 'Agárrala por el <b>centro</b> y <b>muévela</b> a otro lugar.', ver: () => s.movio, hacer: () => { const b = primera(); b.i = b.i ? 0 : 4; r.op.alTocar([b]); r.avisar('mover', b); } },
        {
          texto: 'En <b>Acorde</b> elige <b>Menor</b> y haz clic: salen tres notas de una vez.',
          ver: () => s.acorde,
          hacer: () => {
            acorde.value = '0,3,7';
            const c = [8, 9, 10, 11, 12, 0, 4].find((c) => [15, 12, 8].every((f) => !r.en(f, c))) ?? 12;
            r.poner(15, c);
            s.acorde = true;
            T.revisar();
          },
        },
        { texto: 'Pulsa <b>Tocar</b> y sigue poniendo notas hasta que te guste.', ver: () => s.toco, hacer: () => tocar.alternar() },
      ];
    },
  },
  {
    id: 'arreglo',
    titulo: 'De un patrón a una canción',
    minutos: 3,
    entrada: 'En el arreglo pones tus patrones en el tiempo. Aquí cada columna es un compás. Lo habitual es empezar con poco e ir sumando.',
    foto: 'arreglo',
    programa: 'Pulsa <kbd>F5</kbd> para ver el <b>Arreglo</b>, elige el patrón en <b>Poner</b> y haz clic en una pista. Cambia arriba a <b>Canción</b> para oírla de principio a fin. Con <b>+</b>, junto al nombre del patrón, creas otro.',
    montar(mesa, T) {
      const s = { toco: false };
      const tipos = { ritmo: ['Ritmo', COLOR.mostaza], bajo: ['Bajo', COLOR.lila], melodia: ['Melodía', COLOR.rosa] };
      const poner = crear(`<fieldset class="opciones"><legend>Poner</legend>${Object.entries(tipos).map(([k, [n, c]], i) => `<label style="--color:${c}"><input type="radio" name="patron" value="${k}" ${i ? '' : 'checked'}><span>${n}</span></label>`).join('')}</fieldset>`);
      const elegido = () => $('input:checked', poner).value;
      const elegir = (k) => ($(`input[value=${k}]`, poner).checked = true);
      const r = new Rejilla(mesa.cuerpo, {
        etiqueta: 'Arreglo de 8 compases',
        filas: [1, 2, 3].map((n) => ({ nombre: 'Pista ' + n })),
        cols: 8,
        grupo: 1,
        alto: 54,
        texto: (b) => tipos[b.tipo][0],
        color: (b) => tipos[b.tipo][1],
        crear: (f, c) => [{ f, i: c, l: 1, tipo: elegido() }],
        alTocar() {},
        alCambiar: () => T.revisar(),
      });
      r.caja.classList.add('de-arreglo');
      r.ir(null);
      const cubre = (tipo, desde, hasta) => {
        for (let c = desde; c < hasta; c++) if (!r.bloques.some((b) => b.tipo === tipo && c >= b.i && c < b.i + b.l)) return false;
        return true;
      };
      const tocar = botonTocar(
        () => ({
          tempo: 98,
          pasos: 128,
          suena(k, t, dur) {
            const c = Math.floor(k / 16);
            new Set(r.bloques.filter((b) => c >= b.i && c < b.i + b.l).map((b) => b.tipo)).forEach((n) => PARTES[n](k, t, dur));
          },
          pinta: (k) => r.ir(k / 16),
          alParar: () => r.ir(null),
        }),
        () => ((s.toco = true), T.revisar()),
      );
      mesa.barra.append(tocar, poner, botonBorrador((v) => (r.borrador = v)));
      const meter = (tipo, f, i, l) => {
        r.bloques = r.bloques.filter((b) => b.tipo !== tipo && (b.f !== f || b.i + b.l <= i || b.i >= i + l));
        const b = { f, i, l, tipo };
        r.bloques.push(b);
        r.avisar('poner', b);
      };
      return [
        { texto: 'Con <b>Ritmo</b> elegido, haz clic en el <b>compás 1</b> de la <b>Pista 1</b>.', ver: () => cubre('ritmo', 0, 1), hacer: () => meter('ritmo', 0, 0, 1) },
        { texto: 'Estira su borde derecho hasta el <b>compás 8</b>: el patrón se repite solo.', ver: () => cubre('ritmo', 0, 8), hacer: () => meter('ritmo', 0, 0, 8) },
        { texto: 'Elige <b>Bajo</b> y ponlo en la <b>Pista 2</b> del <b>compás 3 al 8</b>.', ver: () => cubre('bajo', 2, 8), hacer: () => (elegir('bajo'), meter('bajo', 1, 2, 6)) },
        { texto: 'Pon la <b>Melodía</b> en la <b>Pista 3</b> del <b>compás 5 al 8</b>.', ver: () => cubre('melodia', 4, 8), hacer: () => (elegir('melodia'), meter('melodia', 2, 4, 4)) },
        { texto: 'Pulsa <b>Tocar</b> y oye cómo entra cada parte.', ver: () => s.toco, hacer: () => tocar.alternar() },
      ];
    },
  },
  {
    id: 'mezcla',
    titulo: 'Que todo se oiga',
    minutos: 3,
    entrada: 'Esta mezcla está mal a propósito: el órgano tapa lo demás. Mezclar casi siempre empieza por bajar lo que sobra.',
    foto: 'mezclador',
    programa: 'El mezclador se abre con <kbd>F9</kbd>. Elige una pista y a la derecha, en <b>Efectos de pista</b>, agrégale hasta seis. <b>S</b> silencia y <b>O</b> deja solo esa pista. Si la <b>Maestra</b> se pone roja, baja las pistas.',
    montar(mesa, T) {
      const s = { toco: false, solo: false, filtro: false };
      const pistas = [
        { id: 'ritmo', nombre: 'Batería', color: COLOR.mostaza, v: 0.7 },
        { id: 'bajo', nombre: 'Bajo', color: COLOR.lila, v: 0.7 },
        { id: 'organo', nombre: 'Órgano', color: COLOR.verde, v: 1 },
      ];
      const caja = crear('<div class="mezclador"></div>');
      const aplicar = () => {
        const hay = pistas.some((p) => p.solo);
        pistas.forEach((p) => p.a && p.a.volumen(p.silencio || (hay && !p.solo) ? 0 : p.v ** 2 * (p.id === 'organo' ? 2.6 : 1)));
      };
      const usar = () => {
        pistas.forEach((p) => (p.a ||= Sonido.pista()));
        if (s.filtro) pistas[2].a.corte(corteDe(corte.valor));
        aplicar();
      };
      pistas.forEach((p) => {
        const t = crear(`<div class="tira" style="--color:${p.color}"><b>${p.nombre}</b><div class="tira-letras"><button type="button" aria-pressed="false" aria-label="Silenciar ${p.nombre}">S</button><button type="button" aria-pressed="false" aria-label="Solo ${p.nombre}">O</button></div><div class="fader"><div class="medidor"><i></i></div><input type="range" min="0" max="100" value="${p.v * 100}" aria-label="Volumen de ${p.nombre}"></div></div>`);
        const [bs, bo] = $$('button', t);
        const alternar = (b, k) => {
          p[k] = !p[k];
          b.setAttribute('aria-pressed', p[k]);
          if (k === 'solo' && p.solo) s.solo = true;
          aplicar();
          T.revisar();
        };
        bs.addEventListener('click', () => alternar(bs, 'silencio'));
        bo.addEventListener('click', () => alternar(bo, 'solo'));
        p.fader = $('input', t);
        p.fader.addEventListener('input', () => ((p.v = p.fader.value / 100), aplicar(), T.revisar()));
        p.medidor = $('.medidor i', t);
        p.botonSolo = bo;
        caja.append(t);
      });
      const efectos = crear('<div class="efectos"><b>Efectos de Órgano</b><button type="button" class="agregar">+ Agregar efecto</button></div>');
      const corte = perilla({
        nombre: 'Corte',
        valor: 1,
        texto: (v) => hercios(corteDe(v)),
        alMover(v) {
          pistas[2].a && pistas[2].a.corte(corteDe(v));
          T.revisar();
        },
      });
      const agregar = $('.agregar', efectos);
      agregar.addEventListener('click', () => {
        s.filtro = true;
        const e = crear('<div class="efecto"><span>Filtro con LFO</span></div>');
        e.append(corte);
        agregar.replaceWith(e);
        T.revisar();
      });
      caja.append(efectos);
      mesa.cuerpo.append(caja);
      const tocar = botonTocar(
        () => (
          usar(),
          {
            tempo: 98,
            pasos: 64,
            suena: (k, t, dur) => pistas.forEach((p) => PARTES[p.id](k, t, dur, p.a.entra)),
            pinta() {},
            alParar: () => pistas.forEach((p) => (p.medidor.style.transform = 'scaleY(0)')),
          }
        ),
        () => {
          s.toco = true;
          T.revisar();
          const mide = () => {
            if (!tocar.classList.contains('sonando')) return;
            pistas.forEach((p) => {
              p.pico = Math.max(p.a.nivel(), (p.pico || 0) * 0.92);
              p.medidor.style.transform = `scaleY(${Math.min(1, p.pico)})`;
              p.medidor.classList.toggle('rojo', p.pico > 0.95);
            });
            requestAnimationFrame(mide);
          };
          setTimeout(mide, 0);
        },
      );
      mesa.barra.append(tocar);
      return [
        { texto: 'Pulsa <b>Tocar</b>. El órgano está tan fuerte que tapa el ritmo.', ver: () => s.toco, hacer: () => tocar.alternar() },
        { texto: 'Baja el control del <b>Órgano</b> más o menos <b>a la mitad</b>.', ver: () => pistas[2].v <= 0.6, hacer: () => { pistas[2].fader.value = 50; pistas[2].fader.dispatchEvent(new Event('input')); } },
        { texto: 'Pulsa la <b>O</b> del <b>Bajo</b> para oírlo solo.', ver: () => s.solo, hacer: () => pistas[1].solo || pistas[1].botonSolo.click() },
        { texto: 'Vuelve a pulsarla para que regresen los demás.', ver: () => s.solo && !pistas.some((p) => p.solo), hacer: () => pistas.forEach((p) => p.solo && p.botonSolo.click()) },
        { texto: 'Usa <b>+ Agregar efecto</b> y baja el <b>Corte</b> a menos de <b>2 kHz</b>: el órgano se vuelve más suave.', ver: () => s.filtro && corteDe(corte.valor) < 2000, hacer: () => (s.filtro || agregar.click(), corte.poner(0.5)) },
      ];
    },
  },
  {
    id: 'automatizacion',
    titulo: 'Controles que se mueven solos',
    minutos: 2,
    entrada: 'Una automatización es una curva que mueve un control mientras suena la canción. Sirve para que una parte crezca sin agregarle notas.',
    foto: 'automatizacion',
    programa: 'Haz <b>clic derecho</b> sobre cualquier perilla y elige <b>Automatizar en el arreglo</b>. La curva aparece como un bloque más; ábrelo para mover sus puntos. Funciona también con los controles de los plugins.',
    montar(mesa, T) {
      const s = { creada: false, toco: false, nuevo: false };
      const [W, H] = [640, 180];
      let puntos = [[0, 0.75], [1, 0.75]];
      const caja = crear('<div class="automata"></div>');
      const corte = perilla({
        nombre: 'Corte',
        valor: 0.75,
        texto: (v) => hercios(corteDe(v)),
        alMover: (v) => !s.creada && ((puntos = puntos.map((p) => [p[0], v])), pintar()),
        alMenu: () => (menu.hidden = false, $('button', menu).focus()),
      });
      const menu = crear('<div class="menu" hidden><button type="button">Automatizar en el arreglo</button></div>');
      const lado = crear('<div class="automata-control"></div>');
      lado.append(corte, menu, crear('<small>En pantalla táctil, mantén pulsada la perilla o toca aquí: <button type="button" class="enlace">abrir su menú</button></small>'));
      $('.enlace', lado).addEventListener('click', () => (menu.hidden = false));
      const lienzo = crear(`<svg class="curva" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="Curva del corte en cuatro compases"><g class="guias">${[1, 2, 3].map((i) => `<path d="M${(i * W) / 4} 0V${H}"/>`).join('')}</g><path class="relleno"/><path class="linea"/><path class="aguja-svg"/></svg>`);
      const asas = crear('<div class="asas"></div>');
      const plano = crear('<div class="plano vacio"></div>');
      plano.append(lienzo, asas);
      caja.append(lado, plano);
      mesa.cuerpo.append(caja);
      const valor = (x) => {
        const i = puntos.findIndex((p) => p[0] >= x);
        if (i <= 0) return puntos[Math.max(0, i)][1];
        const [a, b] = [puntos[i - 1], puntos[i]];
        return a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0] || 1);
      };
      function pintar() {
        const d = puntos.map(([x, y], i) => `${i ? 'L' : 'M'}${x * W} ${(1 - y) * H}`).join('');
        $('.linea', lienzo).setAttribute('d', d);
        $('.relleno', lienzo).setAttribute('d', `${d}V${H}H0Z`);
        const foco = [...asas.children].indexOf(document.activeElement);
        asas.innerHTML = '';
        if (!s.creada) return;
        puntos.forEach((p, i) => {
          const a = crear(`<button type="button" style="left:${p[0] * 100}%;top:${(1 - p[1]) * 100}%" aria-label="Punto ${i + 1}: ${hercios(corteDe(p[1]))}. Flechas para moverlo."></button>`);
          a.addEventListener('pointerdown', (e) => agarrar(e, p));
          a.addEventListener('contextmenu', (e) => (e.preventDefault(), e.stopPropagation(), i && i < puntos.length - 1 && (puntos.splice(i, 1), pintar(), T.revisar())));
          a.addEventListener('keydown', (e) => {
            const q = { ArrowUp: [0, 0.05], ArrowDown: [0, -0.05], ArrowLeft: [-0.05, 0], ArrowRight: [0.05, 0] }[e.key];
            if (q) e.preventDefault(), llevar(p, p[0] + q[0], p[1] + q[1]), T.revisar();
          });
          asas.append(a);
        });
        if (foco >= 0) asas.children[foco] && asas.children[foco].focus();
      }
      function llevar(p, x, y) {
        const i = puntos.indexOf(p);
        if (i > 0 && i < puntos.length - 1) p[0] = Math.max(puntos[i - 1][0] + 0.01, Math.min(puntos[i + 1][0] - 0.01, x));
        p[1] = Math.max(0, Math.min(1, y));
        pintar();
      }
      function agarrar(e, p) {
        if (e.button !== 0) return;
        e.preventDefault();
        e.stopPropagation();
        const r = plano.getBoundingClientRect();
        const mover = (m) => llevar(p, (m.clientX - r.left) / r.width, 1 - (m.clientY - r.top) / r.height);
        const fin = () => (window.removeEventListener('pointermove', mover), window.removeEventListener('pointerup', fin), window.removeEventListener('pointercancel', fin), T.revisar());
        window.addEventListener('pointermove', mover);
        window.addEventListener('pointerup', fin);
        window.addEventListener('pointercancel', fin);
      }
      const agregar = (x, y) => {
        const p = [x, y];
        puntos.push(p);
        puntos.sort((a, b) => a[0] - b[0]);
        s.nuevo = true;
        pintar();
        return p;
      };
      plano.addEventListener('contextmenu', (e) => e.preventDefault());
      plano.addEventListener('pointerdown', (e) => {
        if (!s.creada || e.button !== 0) return;
        const r = plano.getBoundingClientRect();
        agarrar(e, agregar(Math.max(0.01, Math.min(0.99, (e.clientX - r.left) / r.width)), 1 - (e.clientY - r.top) / r.height));
      });
      const crearla = () => ((s.creada = true), (menu.hidden = true), plano.classList.remove('vacio'), pintar(), T.revisar());
      $('button', menu).addEventListener('click', crearla);
      let pista;
      const tocar = botonTocar(
        () => (
          (pista ||= Sonido.pista()),
          pista.volumen(0.9),
          {
            tempo: 98,
            pasos: 64,
            suena(k, t, dur) {
              pista.corte(corteDe(valor(k / 64)), t);
              ['bajo', 'organo', 'melodia'].forEach((n) => PARTES[n](k, t, dur, pista.entra));
              PARTES.ritmo(k, t, dur);
            },
            pinta(k) {
              $('.aguja-svg', lienzo).setAttribute('d', `M${(k / 64) * W} 0V${H}`);
              corte.poner(valor(k / 64), false);
            },
            alParar: () => $('.aguja-svg', lienzo).removeAttribute('d'),
          }
        ),
        () => ((s.toco = true), T.revisar()),
      );
      mesa.barra.append(tocar);
      pintar();
      return [
        { texto: 'Haz <b>clic derecho</b> en la perilla <b>Corte</b> y elige <b>Automatizar en el arreglo</b>.', ver: () => s.creada, hacer: crearla },
        { texto: 'Baja el <b>primer punto</b>, a la izquierda, casi hasta el fondo.', ver: () => puntos[0][1] < 0.3, hacer: () => llevar(puntos[0], 0, 0.12) || T.revisar() },
        { texto: 'Haz clic sobre la curva para <b>agregar un punto</b>, y muévelo a tu gusto.', ver: () => s.nuevo, hacer: () => (agregar(0.6, 0.35), T.revisar()) },
        { texto: 'Pulsa <b>Tocar</b>: la canción empieza apagada y se va abriendo.', ver: () => s.toco, hacer: () => tocar.alternar() },
      ];
    },
  },
  {
    id: 'plugins',
    titulo: 'Usar un plugin VST',
    minutos: 1,
    entrada: 'Los plugins son instrumentos y efectos hechos por otras personas. Este es un simulacro: en el programa aparecen los que tengas instalados.',
    programa: 'En Linux el programa busca en <code>~/.vst3</code>, <code>/usr/lib/vst3</code> y carpetas parecidas; en Windows, donde los ponen los instaladores. <a href="https://surge-synthesizer.github.io">Surge XT</a> es un buen sinte gratuito para empezar.',
    montar(mesa, T) {
      const s = {};
      const caja = crear(`<div class="simulacro">
        <div class="sim-lado"><div class="sim-hojas" role="tablist"><button type="button" role="tab" aria-selected="true">Sonidos</button><button type="button" role="tab" aria-selected="false">Plugins</button></div>
        <div class="sim-lista"><p>Bombo redondo</p><p>Caja firme</p><p>Aplauso</p><p>Guacharaca</p></div></div>
        <div class="sim-canales"><b>Canales</b><p style="--color:${COLOR.mostaza}">Bombo redondo</p><p style="--color:${COLOR.coral}">Aplauso</p></div>
        <div class="sim-panel"><b>Instrumento</b><p>Elige un canal para ver sus controles.</p></div></div>`);
      mesa.cuerpo.append(caja);
      const [sonidos, plugins] = $$('[role=tab]', caja);
      const lista = $('.sim-lista', caja);
      const original = lista.innerHTML;
      const hoja = (p) => {
        sonidos.setAttribute('aria-selected', !p);
        plugins.setAttribute('aria-selected', p);
        if (!p) return (lista.innerHTML = original);
        lista.innerHTML = s.busco ? '<p><button type="button" class="mas" aria-label="Agregar Surge XT">+</button> Surge XT <small>VST3</small></p><p class="tenue">Efectos</p><p><button type="button" class="mas" aria-label="Agregar Surge XT Effects" disabled>+</button> Surge XT Effects <small>VST3</small></p>' : '<button type="button" class="buscar">Buscar plugins</button><p class="tenue">Todavía no has buscado.</p>';
        const b = $('.buscar', lista);
        b && b.addEventListener('click', buscar);
        const m = $('.mas', lista);
        m && m.addEventListener('click', agregar);
      };
      sonidos.addEventListener('click', () => hoja(false));
      plugins.addEventListener('click', () => ((s.hoja = true), hoja(true), T.revisar()));
      const buscar = () => {
        lista.innerHTML = '<p class="tenue">1 de 2: Surge XT.vst3</p><div class="sim-avance"><i></i></div>';
        setTimeout(() => ((s.busco = true), hoja(true), T.revisar()), 900);
      };
      const panel = $('.sim-panel', caja);
      let brillo = 0.5;
      const agregar = () => {
        if (s.canal) return;
        s.canal = true;
        $('.sim-canales', caja).append(crear(`<p class="nuevo" style="--color:${COLOR.lila}">Surge XT</p>`));
        panel.innerHTML = '<b>Surge XT</b><button type="button" class="abrir">Abrir ventana</button>';
        $('.abrir', panel).addEventListener('click', abrir);
        Sonido.nota('acordeon', 69, 0.4);
        T.revisar();
      };
      const abrir = () => {
        if ($('.sim-ventana', caja)) return;
        s.ventana = true;
        const v = crear('<div class="sim-ventana" role="dialog" aria-label="Ventana de Surge XT"><header>Surge XT<button type="button" aria-label="Cerrar la ventana">×</button></header><div class="sim-perillas"></div></div>');
        let pista;
        ['Corte', 'Resonancia', 'Ataque'].forEach((n, i) =>
          $('.sim-perillas', v).append(
            perilla({
              nombre: n,
              valor: i ? 0.3 : brillo,
              texto: (x) => Math.round(x * 100) + ' %',
              alMover(x) {
                if (!i) brillo = x;
                const ahora = performance.now();
                if (ahora - (s.ultimo || 0) > 180) {
                  s.ultimo = ahora;
                  pista ||= Sonido.pista();
                  pista.volumen(0.9);
                  pista.corte(corteDe(brillo));
                  Sonido.nota('acordeon', 57, 0.2, pista.entra);
                }
                s.movio = true;
                T.revisar();
              },
            }),
          ),
        );
        $('header button', v).addEventListener('click', () => v.remove());
        caja.append(v);
        T.revisar();
      };
      return [
        { texto: 'Abre la hoja <b>Plugins</b>, a la izquierda.', ver: () => s.hoja, hacer: () => plugins.click() },
        { texto: 'Pulsa <b>Buscar plugins</b>. Solo hace falta la primera vez.', ver: () => s.busco, hacer: buscar },
        { texto: 'Pulsa el <b>+</b> de <b>Surge XT</b>: queda en un canal nuevo.', ver: () => s.canal, hacer: agregar },
        { texto: 'Pulsa <b>Abrir ventana</b> para ver los controles del plugin.', ver: () => s.ventana, hacer: abrir },
        { texto: 'Arrastra una de sus perillas hacia arriba o hacia abajo.', ver: () => s.movio, hacer: () => (abrir(), $('.sim-ventana .perilla', caja).poner(0.85)) },
      ];
    },
  },
];
