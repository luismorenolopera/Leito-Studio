// Una cuadrícula donde se ponen, estiran, mueven y borran bloques. La usan el piano y el arreglo.
'use strict';

class Rejilla {
  /**
   * op: { filas: [{nombre, clase}], cols, grupo, alto, largo(), texto(b), color(b), crear(f, c) -> bloques,
   *       alCambiar(accion, bloque), alTocar(bloque), etiqueta }
   */
  constructor(sitio, op) {
    this.op = op;
    this.bloques = [];
    this.cursor = [op.filaInicial || 0, 0];
    this.elegido = null;
    this.borrador = false;
    sitio.innerHTML = '';
    this.caja = document.createElement('div');
    this.caja.className = 'rejilla';
    this.caja.style.setProperty('--cols', op.cols);
    this.caja.style.setProperty('--filas', op.filas.length);
    this.caja.style.setProperty('--alto', op.alto + 'px');
    this.caja.style.setProperty('--grupo', op.grupo);
    const nombres = document.createElement('div');
    nombres.className = 'rejilla-nombres';
    nombres.innerHTML = op.filas.map((f) => `<span class="${f.clase || ''}">${f.nombre}</span>`).join('');
    this.zona = document.createElement('div');
    this.zona.className = 'rejilla-zona';
    this.zona.tabIndex = 0;
    this.zona.setAttribute('role', 'application');
    this.zona.setAttribute('aria-label', op.etiqueta + '. Flechas para moverte, Intro para poner, Mayús y flechas para alargar, Alt y flechas para mover, Suprimir para borrar.');
    op.filas.forEach((f, i) => {
      const r = document.createElement('i');
      r.className = 'renglon ' + (f.clase || '');
      r.style.top = i * op.alto + 'px';
      this.zona.append(r);
    });
    this.marca = document.createElement('i');
    this.marca.className = 'rejilla-cursor';
    this.aguja = document.createElement('i');
    this.aguja.className = 'aguja';
    this.zona.append(this.marca, this.aguja);
    this.caja.append(nombres, this.zona);
    sitio.append(this.caja);
    this.zona.addEventListener('pointerdown', (e) => this.bajar(e));
    this.zona.addEventListener('contextmenu', (e) => e.preventDefault());
    this.zona.addEventListener('keydown', (e) => this.tecla(e));
    this.pintar();
  }

  celda(e) {
    const r = this.zona.getBoundingClientRect();
    const lim = (x, n) => Math.max(0, Math.min(n - 1, x));
    return [lim(Math.floor((e.clientY - r.top) / this.op.alto), this.op.filas.length), lim(Math.floor(((e.clientX - r.left) / r.width) * this.op.cols), this.op.cols)];
  }

  en(f, c) {
    return this.bloques.find((b) => b.f === f && c >= b.i && c < b.i + b.l);
  }

  avisar(que, b) {
    this.pintar();
    this.op.alCambiar(que, b);
  }

  poner(f, c) {
    const nuevos = this.op.crear(f, c).filter((b) => b.f >= 0 && b.f < this.op.filas.length && !this.en(b.f, b.i));
    nuevos.forEach((b) => (b.l = Math.min(b.l, this.op.cols - b.i)));
    if (!nuevos.length) return;
    this.bloques.push(...nuevos);
    this.elegido = nuevos[0];
    this.op.alTocar(nuevos);
    this.avisar('poner', nuevos[0]);
  }

  borrar(b) {
    this.bloques = this.bloques.filter((x) => x !== b);
    this.avisar('borrar', b);
  }

  bajar(e) {
    this.zona.focus({ preventScroll: true });
    const [f, c] = this.celda(e);
    this.cursor = [f, c];
    const b = this.en(f, c);
    if (e.button === 2 || this.borrador) {
      if (b) this.borrar(b);
      return;
    }
    if (e.button !== 0) return;
    if (!b) return this.poner(f, c);
    e.preventDefault();
    this.elegido = b;
    this.op.alTocar([b]);
    const r = this.zona.getBoundingClientRect();
    const ancho = r.width / this.op.cols;
    const borde = r.left + (b.i + b.l) * ancho - e.clientX;
    const estira = borde < Math.min(12, (b.l * ancho) / 2.5);
    const antes = { ...b };
    this.zona.setPointerCapture(e.pointerId);
    const mover = (m) => {
      const [f2, c2] = this.celda(m);
      if (estira) b.l = Math.max(1, c2 - b.i + 1);
      else {
        if (f2 !== b.f) (b.f = f2), this.op.alTocar([b]);
        b.i = Math.max(0, Math.min(this.op.cols - b.l, antes.i + c2 - c));
      }
      this.pintar();
    };
    const soltar = () => {
      this.zona.removeEventListener('pointermove', mover);
      this.zona.removeEventListener('pointerup', soltar);
      this.zona.removeEventListener('pointercancel', soltar);
      if (b.l !== antes.l) this.avisar('estirar', b);
      else if (b.i !== antes.i || b.f !== antes.f) this.avisar('mover', b);
    };
    this.zona.addEventListener('pointermove', mover);
    this.zona.addEventListener('pointerup', soltar);
    this.zona.addEventListener('pointercancel', soltar);
  }

  tecla(e) {
    const d = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[e.key];
    const [f, c] = this.cursor;
    const b = this.en(f, c);
    const lim = (x, a, z) => Math.max(a, Math.min(z, x));
    if (d) {
      e.preventDefault();
      if (e.shiftKey && b) {
        b.l = lim(b.l + d[1], 1, this.op.cols - b.i);
        if (c >= b.i + b.l) this.cursor[1] = b.i + b.l - 1;
        return this.avisar('estirar', b);
      }
      if (e.altKey && b) {
        const i = b.i;
        const fila = b.f;
        b.i = lim(b.i + d[1], 0, this.op.cols - b.l);
        b.f = lim(b.f + d[0], 0, this.op.filas.length - 1);
        this.cursor = [f + b.f - fila, c + b.i - i];
        this.op.alTocar([b]);
        return this.avisar('mover', b);
      }
      this.cursor = [lim(f + d[0], 0, this.op.filas.length - 1), lim(c + d[1], 0, this.op.cols - 1)];
      this.pintar();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (!b) this.poner(f, c);
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && b) {
      e.preventDefault();
      this.borrar(b);
    }
  }

  pintar() {
    this.zona.querySelectorAll('.bloque').forEach((x) => x.remove());
    const { cols, alto } = this.op;
    this.bloques.forEach((b) => {
      const d = document.createElement('div');
      d.className = 'bloque' + (b === this.elegido ? ' elegido' : '');
      d.style.cssText = `left:${(b.i / cols) * 100}%;width:${(b.l / cols) * 100}%;top:${b.f * alto}px;--color:${this.op.color(b)}`;
      d.textContent = this.op.texto(b);
      this.zona.append(d);
    });
    this.marca.style.cssText = `left:${(this.cursor[1] / cols) * 100}%;top:${this.cursor[0] * alto}px`;
  }

  /** Lleva la aguja a una columna; null la esconde. */
  ir(c) {
    this.aguja.style.display = c === null ? 'none' : 'block';
    if (c !== null) this.aguja.style.left = (c / this.op.cols) * 100 + '%';
  }
}
