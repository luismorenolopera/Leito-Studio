//! Piezas básicas de procesamiento de señal.

use std::f32::consts::{PI, TAU};

pub fn db(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

pub fn frecuencia(tono: f32) -> f32 {
    440.0 * 2f32.powf((tono - 69.0) / 12.0)
}

/// Generador xorshift: rápido, repetible y sin memoria dinámica.
#[derive(Clone)]
pub struct Azar(pub u32);

impl Azar {
    pub fn paso(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Filtro de variable de estado (forma TPT), estable aunque el corte cambie en cada muestra.
#[derive(Clone, Copy, Default)]
pub struct Svf {
    e1: f32,
    e2: f32,
}

#[derive(Clone, Copy, Default)]
pub struct CoefSvf {
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl CoefSvf {
    /// `reson` de 0 a 1.
    pub fn nuevo(corte: f32, reson: f32, fs: f32) -> Self {
        let g = (PI * corte.clamp(16.0, fs * 0.45) / fs).tan();
        let k = 2.0 - 1.94 * reson.clamp(0.0, 1.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        CoefSvf { k, a1, a2: g * a1, a3: g * g * a1 }
    }
}

impl Svf {
    /// Devuelve (graves, banda, agudos).
    pub fn paso(&mut self, x: f32, c: &CoefSvf) -> (f32, f32, f32) {
        let v3 = x - self.e2;
        let v1 = c.a1 * self.e1 + c.a2 * v3;
        let v2 = self.e2 + c.a2 * self.e1 + c.a3 * v3;
        self.e1 = 2.0 * v1 - self.e1;
        self.e2 = 2.0 * v2 - self.e2;
        (v2, v1 * c.k, x - c.k * v1 - v2)
    }
}

#[derive(Clone, Copy, Default)]
pub struct CoefBi {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl CoefBi {
    pub fn campana(f: f32, ganancia_db: f32, q: f32, fs: f32) -> Self {
        let a = 10f32.powf(ganancia_db / 40.0);
        let w = TAU * f.min(fs * 0.45) / fs;
        let al = w.sin() / (2.0 * q);
        let a0 = 1.0 + al / a;
        CoefBi { b0: (1.0 + al * a) / a0, b1: -2.0 * w.cos() / a0, b2: (1.0 - al * a) / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - al / a) / a0 }
    }

    pub fn repisa(f: f32, ganancia_db: f32, graves: bool, fs: f32) -> Self {
        let a = 10f32.powf(ganancia_db / 40.0);
        let w = TAU * f.min(fs * 0.45) / fs;
        let (s, c) = w.sin_cos();
        let raiz = 2.0 * a.sqrt() * s / 2.0 * std::f32::consts::SQRT_2;
        let sg = if graves { 1.0 } else { -1.0 };
        let a0 = (a + 1.0) + sg * (a - 1.0) * c + raiz;
        CoefBi {
            b0: a * ((a + 1.0) - sg * (a - 1.0) * c + raiz) / a0,
            b1: sg * 2.0 * a * ((a - 1.0) - sg * (a + 1.0) * c) / a0,
            b2: a * ((a + 1.0) - sg * (a - 1.0) * c - raiz) / a0,
            a1: -sg * 2.0 * ((a - 1.0) + sg * (a + 1.0) * c) / a0,
            a2: ((a + 1.0) + sg * (a - 1.0) * c - raiz) / a0,
        }
    }

    /// Ganancia (lineal) del filtro a la frecuencia `f`, para dibujar la curva.
    pub fn respuesta(&self, f: f32, fs: f32) -> f32 {
        let w = TAU * f / fs;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let n = (self.b0 + self.b1 * c1 + self.b2 * c2).hypot(self.b1 * s1 + self.b2 * s2);
        let d = (1.0 + self.a1 * c1 + self.a2 * c2).hypot(self.a1 * s1 + self.a2 * s2);
        n / d.max(1e-9)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Bicuad {
    z1: f32,
    z2: f32,
}

impl Bicuad {
    /// Acceso directo a una de sus dos memorias, para usarla como filtro de un polo.
    pub fn memoria(&mut self, i: usize) -> &mut f32 {
        if i == 0 { &mut self.z1 } else { &mut self.z2 }
    }

    pub fn paso(&mut self, x: f32, c: &CoefBi) -> f32 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

/// Coeficientes de las cuatro bandas del ecualizador; los usan el motor y el dibujo de la curva.
pub fn bandas_eq(p: &[f32], fs: f32) -> [CoefBi; 4] {
    [
        CoefBi::repisa(p[1], p[0], true, fs),
        CoefBi::campana(p[3], p[2], 0.9, fs),
        CoefBi::campana(p[5], p[4], 0.9, fs),
        CoefBi::repisa(p[7], p[6], false, fs),
    ]
}

/// Corrección de los saltos de sierra y cuadrada, para que no generen frecuencias falsas.
fn polyblep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// Una onda de las de `parametros::ONDAS`. `fase` y `dt` en ciclos.
pub fn onda(tipo: usize, fase: f32, dt: f32) -> f32 {
    let pulso = |ancho: f32| {
        let otra = (fase + 1.0 - ancho).fract();
        let v = if fase < ancho { 1.0 } else { -1.0 };
        v + polyblep(fase, dt) - polyblep(otra, dt) - (2.0 * ancho - 1.0)
    };
    match tipo {
        0 => 2.0 * fase - 1.0 - polyblep(fase, dt),
        1 => pulso(0.5) * 0.8,
        2 => 1.0 - 4.0 * (fase - 0.5).abs(),
        3 => (fase * TAU).sin(),
        _ => pulso(0.25) * 0.8,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Etapa {
    Ataque,
    Caida,
    Soltar,
    Fin,
}

#[derive(Clone, Copy)]
pub struct Adsr {
    pub nivel: f32,
    pub etapa: Etapa,
}

impl Adsr {
    pub fn nuevo() -> Self {
        Adsr { nivel: 0.0, etapa: Etapa::Ataque }
    }

    pub fn soltar(&mut self) {
        if self.etapa != Etapa::Fin {
            self.etapa = Etapa::Soltar;
        }
    }

    pub fn paso(&mut self, c: &CoefAdsr) -> f32 {
        match self.etapa {
            Etapa::Ataque => {
                self.nivel += c.ataque;
                if self.nivel >= 1.0 {
                    self.nivel = 1.0;
                    self.etapa = Etapa::Caida;
                }
            }
            Etapa::Caida => {
                self.nivel = c.sosten + (self.nivel - c.sosten) * c.caida;
                if c.sosten < 1e-4 && self.nivel < 1e-4 {
                    self.etapa = Etapa::Fin;
                }
            }
            Etapa::Soltar => {
                self.nivel *= c.soltar;
                if self.nivel < 1e-4 {
                    self.nivel = 0.0;
                    self.etapa = Etapa::Fin;
                }
            }
            Etapa::Fin => self.nivel = 0.0,
        }
        self.nivel
    }
}

#[derive(Clone, Copy)]
pub struct CoefAdsr {
    ataque: f32,
    caida: f32,
    sosten: f32,
    soltar: f32,
}

impl CoefAdsr {
    pub fn nuevo(a: f32, d: f32, s: f32, r: f32, fs: f32) -> Self {
        let exp = |t: f32| (-5.0 / (t.max(0.001) * fs)).exp();
        CoefAdsr { ataque: 1.0 / (a.max(0.0005) * fs), caida: exp(d), sosten: s, soltar: exp(r) }
    }
}

/// Paneo de potencia constante: 1.0 en el centro.
pub fn paneo(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
}

/// Lee una línea de retardo circular `atras` muestras antes de `pos`, con interpolación.
pub fn leer_linea(linea: &[f32], pos: usize, atras: f32) -> f32 {
    let n = linea.len();
    let atras = atras.clamp(1.0, n as f32 - 2.0);
    let entero = atras as usize;
    let fr = atras - entero as f32;
    let a = linea[(pos + n - entero) % n];
    let b = linea[(pos + n - entero - 1) % n];
    a + (b - a) * fr
}
