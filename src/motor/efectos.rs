//! Efectos del mezclador. El estado de cada uno se crea fuera del hilo de audio.

use super::dsp::*;
use crate::parametros::TipoEfecto;
use std::f32::consts::TAU;

/// Lo que un efecto puede saber del resto de la mezcla en cada bloque.
pub struct Contexto<'a> {
    pub fs: f32,
    /// Muestras que dura un paso (semicorchea) al tempo actual.
    pub muestras_paso: f32,
    /// Posición en pasos y avance por muestra; el avance es 0 si está parado.
    pub paso: f64,
    pub avance_paso: f64,
    /// Señal de cada pista en el bloque anterior, para la compresión lateral.
    pub laterales: &'a [Vec<[f32; 2]>],
}

pub struct EstadoEfecto {
    pub tipo: TipoEfecto,
    bi: [[Bicuad; 4]; 2],
    svf: [Svf; 2],
    lineas: Vec<Vec<f32>>,
    pos: Vec<usize>,
    memoria: [f32; 12],
    todas: [[f32; 6]; 2],
    fase: f32,
    env: f32,
    contador: f32,
    suave: f32,
}

const PEINES: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const PASATODO: [usize; 4] = [556, 441, 341, 225];

impl EstadoEfecto {
    pub fn nuevo(tipo: TipoEfecto, fs: f32) -> Self {
        let e = fs / 44100.0;
        let largos: Vec<usize> = match tipo {
            // Hasta 16 pasos a 40 ppm.
            TipoEfecto::Retardo => vec![(fs * 6.1) as usize; 2],
            TipoEfecto::Coro => vec![(fs * 0.05) as usize; 2],
            TipoEfecto::Limitador => vec![(fs * 0.003) as usize + 4; 2],
            TipoEfecto::Reverberacion => [0usize, 23]
                .iter()
                .flat_map(|d| PEINES.iter().chain(&PASATODO).map(move |n| ((n + d) as f32 * e) as usize))
                .chain([(fs * 0.2) as usize])
                .collect(),
            _ => vec![],
        };
        EstadoEfecto {
            tipo,
            bi: Default::default(),
            svf: Default::default(),
            pos: vec![0; largos.len()],
            lineas: largos.into_iter().map(|n| vec![0.0; n]).collect(),
            memoria: [0.0; 12],
            todas: [[0.0; 6]; 2],
            fase: 0.0,
            env: 0.0,
            contador: 0.0,
            suave: 0.0,
        }
    }

    pub fn procesar(&mut self, p: &[f32], cx: &Contexto, bloque: &mut [[f32; 2]]) {
        let fs = cx.fs;
        match self.tipo {
            // Los procesa el motor directamente.
            TipoEfecto::Plugin => {}
            TipoEfecto::Ecualizador => {
                let b = bandas_eq(p, fs);
                for s in bloque {
                    for (c, v) in s.iter_mut().enumerate() {
                        for (i, k) in b.iter().enumerate() {
                            *v = self.bi[c][i].paso(*v, k);
                        }
                    }
                }
            }
            TipoEfecto::Filtro => {
                self.fase = (self.fase + p[3] * bloque.len() as f32 / fs).fract();
                let corte = p[1] * 2f32.powf((self.fase * TAU).sin() * p[4] * 3.0);
                // El corte se acerca poco a poco para que girar la perilla no haga escalones.
                self.suave = if self.suave == 0.0 { corte } else { self.suave + (corte - self.suave) * 0.2 };
                let k = CoefSvf::nuevo(self.suave, p[2], fs);
                for s in bloque {
                    for (c, v) in s.iter_mut().enumerate() {
                        let t = self.svf[c].paso(*v, &k);
                        *v = [t.0, t.1, t.2][p[0] as usize];
                    }
                }
            }
            TipoEfecto::Compresor => {
                let (at, re) = ((-1.0 / (p[2] * 0.001 * fs)).exp(), (-1.0 / (p[3] * 0.001 * fs)).exp());
                let pend = 1.0 - 1.0 / p[1];
                let ganancia = db(p[4]);
                let lateral = cx.laterales.get(p[5] as usize).filter(|_| p[5] >= 1.0);
                for (i, s) in bloque.iter_mut().enumerate() {
                    let clave = lateral.and_then(|l| l.get(i)).unwrap_or(s);
                    let nivel = clave[0].abs().max(clave[1].abs());
                    let k = if nivel > self.env { at } else { re };
                    self.env = nivel + (self.env - nivel) * k;
                    let sobra = (20.0 * self.env.max(1e-6).log10() - p[0]).max(0.0);
                    let g = db(-sobra * pend) * ganancia;
                    s[0] *= g;
                    s[1] *= g;
                }
            }
            TipoEfecto::Limitador => {
                let (g, techo) = (db(p[0]), db(p[1]));
                let re = (-1.0 / (p[2] * 0.001 * fs)).exp();
                let n = self.lineas[0].len();
                // La reducción llega a su valor antes de que el pico salga de la línea.
                let at = (-6.0 / n as f32).exp();
                for s in bloque {
                    let x = [s[0] * g, s[1] * g];
                    let pico = x[0].abs().max(x[1].abs());
                    let meta = if pico > techo { 1.0 - techo / pico } else { 0.0 };
                    // `env` guarda el pico reciente; `suave`, la reducción aplicada.
                    self.env = meta.max(self.env * re);
                    self.suave += (self.env - self.suave) * if self.env > self.suave { 1.0 - at } else { 1.0 };
                    let q = self.pos[0];
                    for c in 0..2 {
                        let viejo = std::mem::replace(&mut self.lineas[c][q], x[c]);
                        s[c] = (viejo * (1.0 - self.suave)).clamp(-techo, techo);
                    }
                    self.pos[0] = (q + 1) % n;
                }
            }
            TipoEfecto::Distorsion => {
                let (e, sal) = (db(p[1]), db(p[4]));
                let k = CoefSvf::nuevo(p[2], 0.0, fs);
                for s in bloque {
                    for (c, v) in s.iter_mut().enumerate() {
                        let x = *v * e;
                        let y = match p[0] as usize {
                            0 => x.tanh(),
                            1 => x.clamp(-1.0, 1.0),
                            _ => (x * 1.3).sin(),
                        };
                        let y = self.svf[c].paso(y, &k).0;
                        *v = (*v * (1.0 - p[3]) + y * p[3]) * if p[3] > 0.0 { 1.0 + (sal - 1.0) * p[3] } else { 1.0 };
                    }
                }
            }
            TipoEfecto::Triturador => {
                let niveles = 2f32.powf(p[0] - 1.0);
                for s in bloque {
                    self.contador += 1.0;
                    if self.contador >= p[1] {
                        self.contador -= p[1];
                        self.memoria[0] = (s[0] * niveles).round() / niveles;
                        self.memoria[1] = (s[1] * niveles).round() / niveles;
                    }
                    for c in 0..2 {
                        s[c] += (self.memoria[c] - s[c]) * p[2];
                    }
                }
            }
            TipoEfecto::Coro => {
                let n = self.lineas[0].len();
                for s in bloque {
                    self.fase = (self.fase + p[0] / fs).fract();
                    self.contador = (self.contador + p[0] * 1.31 / fs).fract();
                    let q = self.pos[0];
                    for c in 0..2 {
                        let m = ((self.fase + c as f32 * 0.25) * TAU).sin() * 0.5 + 0.5;
                        let m2 = ((self.contador + 0.4 + c as f32 * 0.3) * TAU).sin() * 0.5 + 0.5;
                        let l = &self.lineas[c];
                        let hum = (leer_linea(l, q, fs * (0.004 + 0.011 * p[1] * m)) + leer_linea(l, q, fs * (0.009 + 0.012 * p[1] * m2))) * 0.6;
                        self.lineas[c][q] = s[c] + hum * p[2] * 0.8;
                        s[c] = s[c] * (1.0 - p[3] * 0.5) + hum * p[3];
                    }
                    self.pos[0] = (q + 1) % n;
                }
            }
            TipoEfecto::Fase => {
                for s in bloque {
                    self.fase = (self.fase + p[0] / fs).fract();
                    for c in 0..2 {
                        let m = ((self.fase + c as f32 * 0.2) * TAU).sin() * 0.5 + 0.5;
                        let f = 220.0 * 2f32.powf(m * p[1] * 4.0);
                        let t = std::f32::consts::PI * f / fs;
                        let a = (t - 1.0) / (t + 1.0);
                        let mut x = s[c] + self.memoria[c] * p[2];
                        for z in &mut self.todas[c] {
                            let y = a * x + *z;
                            *z = x - a * y;
                            x = y;
                        }
                        self.memoria[c] = x;
                        s[c] = s[c] * (1.0 - p[3] * 0.5) + x * p[3] * 0.5 * 1.4;
                    }
                }
            }
            TipoEfecto::Retardo => {
                let n = self.lineas[0].len();
                let meta = (p[0] * cx.muestras_paso).clamp(2.0, n as f32 - 4.0);
                if self.suave == 0.0 {
                    self.suave = meta;
                }
                let k = CoefSvf::nuevo(p[2], 0.0, fs);
                let ping = p[3] > 0.5;
                for s in bloque {
                    self.suave += (meta - self.suave) * 0.0004;
                    let q = self.pos[0];
                    let e = [leer_linea(&self.lineas[0], q, self.suave), leer_linea(&self.lineas[1], q, self.suave)];
                    let f = [self.svf[0].paso(e[0], &k).0, self.svf[1].paso(e[1], &k).0];
                    if ping {
                        self.lineas[0][q] = (s[0] + s[1]) * 0.5 + f[1] * p[1];
                        self.lineas[1][q] = f[0];
                    } else {
                        self.lineas[0][q] = s[0] + f[0] * p[1];
                        self.lineas[1][q] = s[1] + f[1] * p[1];
                    }
                    self.pos[0] = (q + 1) % n;
                    s[0] += f[0] * p[4];
                    s[1] += f[1] * p[4];
                }
            }
            TipoEfecto::Reverberacion => {
                let sosten = 0.7 + 0.285 * p[0];
                let amort = p[1] * 0.5;
                let k = CoefSvf::nuevo(p[3], 0.0, fs);
                let previa = p[2] * 0.001 * fs;
                for s in bloque {
                    let q = self.pos[24];
                    let entrada = self.svf[0].paso((s[0] + s[1]) * 0.018, &k).2;
                    let x = if previa > 1.0 { leer_linea(&self.lineas[24], q, previa) } else { entrada };
                    self.lineas[24][q] = entrada;
                    self.pos[24] = (q + 1) % self.lineas[24].len();
                    let mut hum = [0.0; 2];
                    for (c, h) in hum.iter_mut().enumerate() {
                        let base = c * 12;
                        for i in 0..8 {
                            let l = &mut self.lineas[base + i];
                            let q = &mut self.pos[base + i];
                            let y = l[*q];
                            *h += y;
                            // Los ocho filtros de amortiguación viven en `bi`, para no crear otro campo.
                            let z = &mut self.bi[c][i / 2];
                            let mem = z.memoria(i % 2);
                            *mem = y * (1.0 - amort) + *mem * amort;
                            l[*q] = x + *mem * sosten;
                            *q = (*q + 1) % l.len();
                        }
                        for i in 8..12 {
                            let l = &mut self.lineas[base + i];
                            let q = &mut self.pos[base + i];
                            let y = l[*q];
                            l[*q] = *h + y * 0.5;
                            *h = y - *h;
                            *q = (*q + 1) % l.len();
                        }
                    }
                    for c in 0..2 {
                        s[c] = s[c] * (1.0 - p[4] * 0.6) + hum[c] * p[4] * 2.5;
                    }
                }
            }
            TipoEfecto::Estereo => {
                let k = CoefSvf::nuevo(p[1], 0.0, fs);
                for s in bloque {
                    let m = (s[0] + s[1]) * 0.5;
                    let l = (s[0] - s[1]) * 0.5 * p[0];
                    let l = if p[1] > 21.0 { self.svf[0].paso(l, &k).2 } else { l };
                    *s = [m + l, m - l];
                }
            }
            TipoEfecto::Compuerta => {
                let k = 1.0 - (-1.0 / (fs * (0.0008 + p[2] * 0.03))).exp();
                for (i, s) in bloque.iter_mut().enumerate() {
                    let ciclo = ((cx.paso + cx.avance_paso * i as f64) / p[0] as f64).rem_euclid(1.0) as f32;
                    let meta = if cx.avance_paso == 0.0 || ciclo < p[1] { 1.0 } else { 1.0 - p[3] };
                    self.env += (meta - self.env) * k;
                    s[0] *= self.env;
                    s[1] *= self.env;
                }
            }
        }
        // Un valor no finito dentro de un filtro no se va solo: se reinicia el efecto.
        if self.suave.is_nan() || self.env.is_nan() {
            self.suave = 0.0;
            self.env = 0.0;
        }
    }
}
