// Los sonidos de la guía. Como en el programa, todo se calcula: no hay grabaciones.
'use strict';

const Sonido = (() => {
  let ac, salida, ruido;

  function preparar() {
    if (!ac) {
      ac = new (window.AudioContext || window.webkitAudioContext)();
      salida = ac.createDynamicsCompressor();
      salida.threshold.value = -14;
      const v = ac.createGain();
      v.gain.value = 0.8;
      salida.connect(v).connect(ac.destination);
      ruido = ac.createBuffer(1, ac.sampleRate, ac.sampleRate);
      const d = ruido.getChannelData(0);
      for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    }
    if (ac.state === 'suspended') ac.resume();
    return ac;
  }

  const hz = (tono) => 440 * 2 ** ((tono - 69) / 12);

  function sobre(t, pico, dura, a, ataque = 0.002) {
    const g = ac.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(pico, t + ataque);
    g.gain.exponentialRampToValueAtTime(0.0001, t + ataque + dura);
    g.connect(a || salida);
    return g;
  }

  function soplo(t, dura, tipo, f, q, pico, a) {
    const s = ac.createBufferSource();
    s.buffer = ruido;
    s.loop = true;
    const b = ac.createBiquadFilter();
    b.type = tipo;
    b.frequency.value = f;
    b.Q.value = q;
    s.connect(b).connect(sobre(t, pico, dura, a));
    s.start(t, Math.random() * 0.5);
    s.stop(t + dura + 0.05);
  }

  function onda(tipo, f, t, dura, g) {
    const o = ac.createOscillator();
    o.type = tipo;
    o.frequency.value = f;
    o.connect(g);
    o.start(t);
    o.stop(t + dura);
    return o;
  }

  const golpes = {
    bombo(t, a) {
      const o = onda('sine', 150, t, 0.4, sobre(t, 0.95, 0.32, a));
      o.frequency.setValueAtTime(150, t);
      o.frequency.exponentialRampToValueAtTime(48, t + 0.09);
    },
    aplauso(t, a) {
      [0, 0.012, 0.024].forEach((d) => soplo(t + d, d ? 0.13 : 0.02, 'bandpass', 1500, 1.2, 0.55, a));
    },
    charles(t, a) {
      soplo(t, 0.045, 'highpass', 7500, 0.7, 0.28, a);
    },
    guacharaca(t, a) {
      [0, 0.018, 0.036, 0.054].forEach((d) => soplo(t + d, 0.018, 'bandpass', 4200, 2, 0.4, a));
    },
  };

  const instrumentos = {
    piano(tono, t, dura, a) {
      const g = sobre(t, 0.3, Math.max(0.35, dura * 1.4), a);
      onda('sine', hz(tono), t, dura + 1.2, g);
      onda('sine', hz(tono) * 2, t, dura + 0.6, sobre(t, 0.09, 0.4, a));
      onda('sine', hz(tono) * 7, t, 0.2, sobre(t, 0.03, 0.09, a));
    },
    bajo(tono, t, dura, a) {
      const g = sobre(t, 0.55, Math.max(0.15, dura), a, 0.006);
      onda('triangle', hz(tono), t, dura + 0.3, g);
      onda('sine', hz(tono - 12), t, dura + 0.3, g);
    },
    organo(tono, t, dura, a) {
      const g = ac.createGain();
      g.gain.setValueAtTime(0, t);
      g.gain.linearRampToValueAtTime(0.13, t + 0.01);
      g.gain.setValueAtTime(0.13, t + dura);
      g.gain.linearRampToValueAtTime(0, t + dura + 0.04);
      g.connect(a || salida);
      [[1, 'sine'], [2, 'sine'], [3, 'sine'], [1, 'sawtooth']].forEach(([m, k]) => onda(k, hz(tono) * m, t, dura + 0.06, g));
    },
    acordeon(tono, t, dura, a) {
      const f = ac.createBiquadFilter();
      f.frequency.value = 3200;
      const g = ac.createGain();
      g.gain.setValueAtTime(0, t);
      g.gain.linearRampToValueAtTime(0.09, t + 0.03);
      g.gain.setValueAtTime(0.09, t + dura);
      g.gain.linearRampToValueAtTime(0, t + dura + 0.08);
      f.connect(g).connect(a || salida);
      [-7, 7].forEach((c) => (onda('sawtooth', hz(tono), t, dura + 0.1, f).detune.value = c));
    },
  };

  // Un solo reloj: empezar en un sitio calla lo que sonaba en otro.
  let actual = null;

  function parar() {
    if (!actual) return;
    const a = actual;
    actual = null;
    clearInterval(a.pulso);
    a.alParar && a.alParar();
    avisar(null);
  }

  // Quien quiera saber por dónde va, suene lo que suene.
  let oyente = null;
  const avisar = (k) => oyente && oyente(k);

  /** toca({tempo, pasos, suena(k, t, dur), pinta(k), alParar()}): repite `pasos` semicorcheas. */
  function tocar(op) {
    parar();
    preparar();
    const yo = { ...op };
    let k = 0;
    let t = ac.currentTime + 0.08;
    const porPintar = [];
    const adelantar = () => {
      const dur = 60 / yo.tempo / 4;
      // Con la pestaña oculta el reloj se atrasa; se retoma sin amontonar notas.
      if (t < ac.currentTime - 0.2) t = ac.currentTime + 0.05;
      while (t < ac.currentTime + 0.16) {
        yo.suena(k, t, dur);
        porPintar.push([k, t]);
        k = (k + 1) % yo.pasos;
        t += dur;
      }
    };
    yo.pulso = setInterval(adelantar, 30);
    actual = yo;
    adelantar();
    const pintar = () => {
      if (actual !== yo) return;
      while (porPintar.length && porPintar[0][1] <= ac.currentTime) avisar(porPintar[0][0]), yo.pinta(porPintar.shift()[0]);
      requestAnimationFrame(pintar);
    };
    pintar();
    return yo;
  }

  return {
    preparar,
    tocar,
    parar,
    alAvanzar: (f) => (oyente = f),
    algoSuena: () => !!actual,
    golpes,
    instrumentos,
    hz,
    sonando: (yo) => !!yo && actual === yo,
    golpe(n) {
      preparar();
      golpes[n](ac.currentTime + 0.01);
    },
    nota(ins, tono, dur = 0.3, a) {
      preparar();
      instrumentos[ins](tono, ac.currentTime + 0.01, dur, a);
    },
    /** Una pista de mezcla: volumen y filtro propios, y cuánto está sonando. */
    pista(destino) {
      preparar();
      const entra = ac.createBiquadFilter();
      entra.frequency.value = 20000;
      const v = ac.createGain();
      const m = ac.createAnalyser();
      m.fftSize = 1024;
      entra.connect(v).connect(m);
      m.connect(destino || salida);
      const b = new Float32Array(1024);
      return {
        entra,
        volumen: (x) => v.gain.setTargetAtTime(x, ac.currentTime, 0.02),
        corte: (f, t) => entra.frequency.setTargetAtTime(f, t || ac.currentTime, 0.02),
        nivel() {
          m.getFloatTimeDomainData(b);
          return b.reduce((x, y) => Math.max(x, Math.abs(y)), 0);
        },
      };
    },
  };
})();
