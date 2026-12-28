//! Una voz: una nota que suena, de cualquier instrumento. Todo su estado se reserva al arrancar;
//! disparar una nota no pide memoria.

use super::dsp::*;
use crate::muestras::Muestra;
use crate::parametros::{TipoInstrumento, sin};
use std::f32::consts::TAU;

pub const UNISONO: usize = 7;
/// Alcanza para una cuerda de 20 Hz a 96 kHz.
const LARGO_CUERDA: usize = 8192;

pub struct Voz {
    pub activa: bool,
    pub canal: usize,
    pub tono: u8,
    /// Nota tocada a mano: suena hasta que se suelte la tecla.
    pub en_vivo: bool,
    /// Orden de llegada, para robar la voz más vieja.
    pub turno: u64,
    fuerza: f32,
    tono_actual: f32,
    espera: usize,
    restante: i64,
    edad: u32,
    soltada: bool,
    /// Se está apagando rápido porque otra nota la cortó.
    cortada: bool,
    corta_al_final: bool,
    nivel_corte: f32,
    fases: [[f32; UNISONO]; 2],
    fase_sub: f32,
    fase_lfo: f32,
    amp: Adsr,
    fil: Adsr,
    svf: [Svf; 3],
    coef: CoefSvf,
    azar: Azar,
    ultimo: f32,
    pos: f64,
    linea: Vec<f32>,
    pos_linea: usize,
}

pub struct Disparo {
    pub canal: usize,
    pub tono: u8,
    pub fuerza: f32,
    /// Muestras hasta que empieza, dentro del bloque.
    pub espera: usize,
    /// Muestras que dura; `i64::MAX` si depende de soltar la tecla.
    pub dura: i64,
    pub en_vivo: bool,
    /// Segundos ya transcurridos, para clips de audio que se empiezan por la mitad.
    pub adelanto: f64,
    /// Al terminar la duración se corta, aunque el instrumento siga sonando solo (clips de audio).
    pub corta_al_final: bool,
}

impl Voz {
    pub fn nueva(semilla: u32) -> Self {
        Voz {
            activa: false,
            canal: 0,
            tono: 0,
            en_vivo: false,
            turno: 0,
            fuerza: 0.0,
            tono_actual: 0.0,
            espera: 0,
            restante: 0,
            edad: 0,
            soltada: false,
            cortada: false,
            corta_al_final: false,
            nivel_corte: 1.0,
            fases: [[0.0; UNISONO]; 2],
            fase_sub: 0.0,
            fase_lfo: 0.0,
            amp: Adsr::nuevo(),
            fil: Adsr::nuevo(),
            svf: [Svf::default(); 3],
            coef: CoefSvf::default(),
            azar: Azar(semilla.wrapping_mul(2_654_435_761) | 1),
            ultimo: 0.0,
            pos: 0.0,
            linea: vec![0.0; LARGO_CUERDA],
            pos_linea: 0,
        }
    }

    pub fn iniciar(&mut self, d: &Disparo, turno: u64, desde: Option<f32>, tipo: TipoInstrumento, p: &[f32], muestra: Option<&Muestra>, fs: f32) {
        self.activa = true;
        self.canal = d.canal;
        self.tono = d.tono;
        self.en_vivo = d.en_vivo;
        self.turno = turno;
        self.fuerza = d.fuerza;
        self.tono_actual = desde.unwrap_or(d.tono as f32);
        self.espera = d.espera;
        self.restante = d.dura;
        self.edad = 0;
        self.soltada = false;
        self.cortada = false;
        self.corta_al_final = d.corta_al_final;
        self.nivel_corte = 1.0;
        self.fase_sub = 0.0;
        self.fase_lfo = 0.0;
        self.amp = Adsr::nuevo();
        self.fil = Adsr::nuevo();
        self.svf = [Svf::default(); 3];
        self.ultimo = 0.0;
        self.pos_linea = 0;
        for grupo in &mut self.fases {
            for (i, f) in grupo.iter_mut().enumerate() {
                // La primera voz arranca en cero para que el ataque sea siempre igual.
                *f = if i == 0 { 0.0 } else { self.azar.paso() * 0.5 + 0.5 };
            }
        }
        match tipo {
            TipoInstrumento::Muestra => {
                if let Some(m) = muestra {
                    self.pos = d.adelanto * m.fs as f64;
                }
            }
            TipoInstrumento::Cuerda => self.pulsar(p, fs),
            _ => {}
        }
    }

    pub fn soltar(&mut self) {
        self.soltada = true;
        self.amp.soltar();
        self.fil.soltar();
    }

    pub fn cortar(&mut self) {
        self.cortada = true;
    }

    /// Ya no cuenta como nota sonando (sirve para elegir a quién robarle la voz).
    pub fn apagandose(&self) -> bool {
        self.soltada || self.cortada
    }

    /// Suma la voz a `salida`.
    pub fn generar(&mut self, tipo: TipoInstrumento, p: &[f32], muestra: Option<&Muestra>, fs: f32, salida: &mut [[f32; 2]]) {
        let arranque = self.espera.min(salida.len());
        self.espera -= arranque;
        let mut resto = &mut salida[arranque..];
        // Se parte donde la nota termina, para soltarla en la muestra exacta.
        while !resto.is_empty() && self.activa {
            let tramo = if self.soltada { resto.len() } else { (self.restante.max(0) as usize).min(resto.len()) };
            if tramo == 0 {
                if self.corta_al_final {
                    self.cortar();
                    self.restante = i64::MAX;
                } else {
                    self.soltar();
                }
                continue;
            }
            let (ahora, despues) = resto.split_at_mut(tramo);
            match tipo {
                TipoInstrumento::Sinte => self.sinte(p, fs, ahora),
                TipoInstrumento::Fm => self.fm(p, fs, ahora),
                TipoInstrumento::Cuerda => self.cuerda(p, fs, ahora),
                TipoInstrumento::Organo => self.organo(p, fs, ahora),
                TipoInstrumento::Bateria => self.bateria(p, fs, ahora),
                TipoInstrumento::Muestra => match muestra {
                    Some(m) => self.muestra(p, m, fs, ahora),
                    None => self.activa = false,
                },
                TipoInstrumento::Plugin => self.activa = false,
            }
            if !self.soltada && self.restante != i64::MAX {
                self.restante -= tramo as i64;
            }
            resto = despues;
        }
    }

    /// Escribe una muestra con la fuerza de la nota y el apagado rápido si la cortaron.
    fn emitir(&mut self, s: &mut [f32; 2], i: f32, d: f32) {
        if self.cortada {
            self.nivel_corte *= 0.985;
            if self.nivel_corte < 1e-3 {
                self.activa = false;
            }
        }
        let g = self.fuerza * self.nivel_corte;
        s[0] += i * g;
        s[1] += d * g;
        self.edad = self.edad.saturating_add(1);
    }

    fn sinte(&mut self, p: &[f32], fs: f32, salida: &mut [[f32; 2]]) {
        let amp = CoefAdsr::nuevo(p[sin::A], p[sin::D], p[sin::S], p[sin::R], fs);
        let fil = CoefAdsr::nuevo(p[sin::FA], p[sin::FD], p[sin::FS], p[sin::FR], fs);
        let voces = (p[sin::VOCES] as usize).clamp(1, UNISONO);
        let (o1, o2) = (p[sin::ONDA1] as usize, p[sin::ONDA2] as usize);
        let (v1, v2) = (p[sin::VOL1], p[sin::VOL2]);
        let tipo_filtro = p[sin::FILTRO] as usize;
        let destino = p[sin::LFO_DEST] as usize;
        let norma = 0.42 / (voces as f32).sqrt();
        let desliz = if p[sin::DESLIZ] > 0.001 { 1.0 - (-4.0 / (p[sin::DESLIZ] * fs)).exp() } else { 1.0 };

        let mut dt = [[0f32; UNISONO]; 2];
        let mut pan = [(1f32, 1f32); UNISONO];
        for (i, q) in pan.iter_mut().enumerate().take(voces) {
            let lado = if voces == 1 { 0.0 } else { i as f32 / (voces - 1) as f32 * 2.0 - 1.0 };
            *q = paneo(lado * p[sin::ANCHO]);
        }
        let mut dt_sub = 0.0;
        let mut trem = 1.0;
        for (n, s) in salida.iter_mut().enumerate() {
            self.tono_actual += (self.tono as f32 - self.tono_actual) * desliz;
            let env_f = self.fil.paso(&fil);
            if n % 16 == 0 {
                // Lo caro (potencias y tangentes) se recalcula cada 16 muestras.
                self.fase_lfo = (self.fase_lfo + p[sin::LFO_VEL] * 16.0 / fs).fract();
                let lfo = (self.fase_lfo * TAU).sin() * p[sin::LFO_CANT];
                let vib = if destino == 0 { lfo * 1.0 } else { 0.0 };
                trem = if destino == 2 { 1.0 - p[sin::LFO_CANT] * 0.5 + lfo * 0.5 } else { 1.0 };
                let base1 = self.tono_actual + p[sin::OCT1] * 12.0 + vib;
                let base2 = self.tono_actual + p[sin::OCT2] * 12.0 + p[sin::SEMI2] + p[sin::FINO2] / 100.0 + vib;
                for i in 0..voces {
                    let lado = if voces == 1 { 0.0 } else { i as f32 / (voces - 1) as f32 * 2.0 - 1.0 };
                    let des = lado * p[sin::DESAFINAR] / 100.0;
                    dt[0][i] = (frecuencia(base1 + des) / fs).min(0.45);
                    dt[1][i] = (frecuencia(base2 + des) / fs).min(0.45);
                }
                dt_sub = (frecuencia(self.tono_actual - 12.0 + vib) / fs).min(0.45);
                let octavas = p[sin::ENVF] * env_f * 6.0 + if destino == 1 { lfo * 3.0 } else { 0.0 } + (self.fuerza - 0.8) * 0.8;
                self.coef = CoefSvf::nuevo(p[sin::CORTE] * 2f32.powf(octavas), p[sin::RESON], fs);
            }
            let (mut l, mut r) = (0.0, 0.0);
            for i in 0..voces {
                let [f1, f2] = &mut self.fases;
                let mut v = 0.0;
                if v1 > 0.0 {
                    v += onda(o1, f1[i], dt[0][i]) * v1;
                }
                if v2 > 0.0 {
                    v += onda(o2, f2[i], dt[1][i]) * v2;
                }
                f1[i] = (f1[i] + dt[0][i]).fract();
                f2[i] = (f2[i] + dt[1][i]).fract();
                l += v * pan[i].0;
                r += v * pan[i].1;
            }
            let centro = (self.fase_sub * TAU).sin() * p[sin::SUB] * 1.6 + self.azar.paso() * p[sin::RUIDO] * 0.7;
            self.fase_sub = (self.fase_sub + dt_sub).fract();
            l = l * norma + centro * 0.42;
            r = r * norma + centro * 0.42;
            if tipo_filtro < 3 {
                let elegir = |t: (f32, f32, f32)| match tipo_filtro {
                    0 => t.0,
                    1 => t.1,
                    _ => t.2,
                };
                l = elegir(self.svf[0].paso(l, &self.coef));
                r = elegir(self.svf[1].paso(r, &self.coef));
            }
            let a = self.amp.paso(&amp) * trem;
            self.emitir(s, l * a, r * a);
        }
        if self.amp.etapa == Etapa::Fin {
            self.activa = false;
        }
    }

    fn fm(&mut self, p: &[f32], fs: f32, salida: &mut [[f32; 2]]) {
        let amp = CoefAdsr::nuevo(p[7], p[8], p[9], p[10], fs);
        let dt = frecuencia(self.tono as f32) / fs;
        let (ca, cb) = ((-3.0 / (p[2] * fs)).exp(), (-3.0 / (p[5] * fs)).exp());
        let (mut ea, mut eb) = ((-3.0 * self.edad as f32 / (p[2] * fs)).exp(), (-3.0 * self.edad as f32 / (p[5] * fs)).exp());
        // Los agudos llevan menos índice, para que no chillen.
        let escala = (1.0 - (self.tono as f32 - 60.0) / 90.0).clamp(0.25, 1.3) * (0.4 + 0.6 * self.fuerza);
        for s in salida {
            let f = &mut self.fases[0];
            let mb = (f[2] * TAU).sin() * p[4] * eb * escala;
            let ma = (f[1] * TAU + self.ultimo * p[6] * 2.0).sin();
            self.ultimo = ma;
            let ma = ma * p[1] * ea * escala;
            let izq = (f[0] * TAU + ma + mb).sin();
            let der = (f[3] * TAU + ma - mb * p[11] + p[11] * 0.6).sin();
            f[0] = (f[0] + dt).fract();
            f[3] = f[0];
            f[1] = (f[1] + dt * p[0]).fract();
            f[2] = (f[2] + dt * p[3]).fract();
            ea *= ca;
            eb *= cb;
            let a = self.amp.paso(&amp) * 0.42;
            self.emitir(s, izq * a, der * a);
        }
        if self.amp.etapa == Etapa::Fin {
            self.activa = false;
        }
    }

    /// Llena la cuerda con el golpe inicial (Karplus-Strong).
    fn pulsar(&mut self, p: &[f32], fs: f32) {
        let largo = ((fs / frecuencia(self.tono as f32 + p[5] * 12.0)) as usize).clamp(4, LARGO_CUERDA - 4);
        let mut suave = 0.0;
        let brillo = 0.08 + 0.92 * p[0] * p[0];
        self.linea.fill(0.0);
        for i in 0..largo {
            suave += (self.azar.paso() - suave) * brillo;
            self.linea[i] = suave;
        }
        // Pulsar en un punto anula los armónicos que tienen un nodo ahí.
        let corr = ((largo as f32 * p[2]) as usize).max(1);
        for i in (corr..largo).rev() {
            self.linea[i] -= self.linea[i - corr] * 0.9;
        }
        let pico = self.linea[..largo].iter().fold(1e-6f32, |m, v| m.max(v.abs()));
        let media = self.linea[..largo].iter().sum::<f32>() / largo as f32;
        for v in &mut self.linea[..largo] {
            *v = (*v - media) / pico;
        }
        self.pos_linea = largo;
    }

    fn cuerda(&mut self, p: &[f32], fs: f32, salida: &mut [[f32; 2]]) {
        let f = frecuencia(self.tono as f32 + p[5] * 12.0);
        // El promedio de dos muestras atrasa media muestra: se descuenta para que afine.
        let periodo = (fs / f - 0.5).clamp(3.0, LARGO_CUERDA as f32 - 4.0);
        let dura = if self.soltada { p[4].min(p[1]) } else { p[1] };
        let perdida = 0.001f32.powf(1.0 / (f * dura));
        let cuerpo = [CoefSvf::nuevo(110.0, 0.7, fs), CoefSvf::nuevo(230.0, 0.7, fs)];
        for s in salida {
            let a = leer_linea(&self.linea, self.pos_linea, periodo);
            let nuevo = (a + self.ultimo) * 0.5 * perdida;
            self.ultimo = a;
            self.linea[self.pos_linea] = nuevo;
            self.pos_linea = (self.pos_linea + 1) % LARGO_CUERDA;
            let c1 = self.svf[0].paso(a, &cuerpo[0]).1;
            let c2 = self.svf[1].paso(a, &cuerpo[1]).1;
            let v = (a + (c1 + c2) * p[3] * 1.5) * 0.5;
            self.emitir(s, v, v);
        }
        if self.edad as f32 > fs * 0.05 && (self.soltada && self.edad_soltada(fs, p[4]) || self.edad as f32 > fs * p[1] * 1.6) {
            self.activa = false;
        }
    }

    /// La cuerda no tiene envolvente: se cuenta cuánto lleva soltada con la de volumen.
    fn edad_soltada(&mut self, fs: f32, soltar: f32) -> bool {
        self.pos += 64.0;
        self.pos > (fs * soltar * 1.5) as f64 + 64.0
    }

    fn organo(&mut self, p: &[f32], fs: f32, salida: &mut [[f32; 2]]) {
        const RAZONES: [f32; 6] = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0];
        let amp = CoefAdsr::nuevo(p[9], 0.1, 1.0, p[10], fs);
        let suma: f32 = p[..6].iter().sum::<f32>().max(1.0);
        let dt = frecuencia(self.tono as f32) / fs;
        for s in salida {
            self.fase_lfo = (self.fase_lfo + p[8] / fs).fract();
            let lfo = (self.fase_lfo * TAU).sin() * p[7];
            let paso = dt * (1.0 + lfo * 0.006);
            let mut v = 0.0;
            for (i, r) in RAZONES.iter().enumerate() {
                let f = &mut self.fases[0][i];
                *f = (*f + paso * r).fract();
                if p[i] > 0.0 && dt * r < 0.45 {
                    v += (*f * TAU).sin() * p[i];
                }
            }
            let perc = (-(self.edad as f32) / (0.12 * fs)).exp() * p[6];
            let f = &mut self.fases[0][6];
            *f = (*f + dt * 3.0).fract();
            v = v / suma + (*f * TAU).sin() * perc * 0.5;
            let a = self.amp.paso(&amp) * 0.5;
            self.emitir(s, v * a * (1.0 + lfo * 0.15), v * a * (1.0 - lfo * 0.15));
        }
        if self.amp.etapa == Etapa::Fin {
            self.activa = false;
        }
    }

    fn bateria(&mut self, p: &[f32], fs: f32, salida: &mut [[f32; 2]]) {
        const METAL: [f32; 6] = [2.0, 3.0, 4.16, 5.43, 6.79, 8.21];
        let pieza = p[0] as usize;
        let afinar = 2f32.powf((p[1] + self.tono as f32 - 60.0) / 12.0);
        let (caida, brillo, golpe) = (p[2], p[3], p[4]);
        // Caída base (en segundos) y filtro de ruido de cada pieza.
        let (seg, corte, res) = match pieza {
            0 => (0.32, 3000.0, 0.1),
            1 => (0.16, 1200.0 + 2500.0 * brillo, 0.1),
            2 => (0.18, 900.0 + 900.0 * brillo, 0.55),
            3 => (0.045, 6000.0 + 4000.0 * brillo, 0.2),
            4 => (0.32, 6000.0 + 4000.0 * brillo, 0.2),
            5 => (0.28, 800.0, 0.2),
            6 => (1.1, 4500.0 + 3000.0 * brillo, 0.1),
            7 => (0.22, 1800.0 + 1500.0 * brillo, 0.5),
            8 => (0.10, 3200.0 + 2800.0 * brillo, 0.55),
            9 => (0.22, 1400.0 + 1500.0 * brillo, 0.3),
            10 => (0.045, 3000.0, 0.2),
            _ => (0.06, 5000.0 + 3500.0 * brillo, 0.35),
        };
        let seg = seg * caida;
        let filtro = CoefSvf::nuevo(corte * afinar.sqrt(), res, fs);
        let empuje = 1.0 + p[5] * 6.0;
        let norma = 1.0 / empuje.sqrt().max(1.0);
        for s in salida {
            let t = self.edad as f32 / fs;
            let env = (-t * 4.0 / seg).exp();
            let ruido = self.azar.paso();
            let ff = &mut self.fases[0];
            let mut avanzar = |i: usize, f: f32| {
                ff[i] = (ff[i] + (f * afinar / fs).min(0.45)).fract();
                ff[i]
            };
            let v = match pieza {
                0 => {
                    let f = 47.0 * (1.0 + golpe * 7.0 * (-t * 38.0).exp() + 0.6 * (-t * 9.0).exp());
                    let cuerpo = (avanzar(0, f) * TAU).sin() * env;
                    let clic = self.svf[0].paso(ruido, &filtro).0 * (-t * 260.0).exp() * brillo * 1.4;
                    (cuerpo * 1.15 + clic) * 0.9
                }
                1 => {
                    let a = (avanzar(0, 185.0 * (1.0 + 0.6 * golpe * (-t * 60.0).exp())) * TAU).sin();
                    let b = (avanzar(1, 332.0) * TAU).sin();
                    let piel = (a * 0.7 + b * 0.35) * (-t * 22.0 / caida).exp();
                    let bordona = self.svf[0].paso(ruido, &filtro);
                    piel * (1.1 - brillo * 0.5) + (bordona.2 * 0.6 + bordona.1 * 0.4) * env * (0.45 + brillo * 0.5)
                }
                2 => {
                    // Tres palmadas casi juntas y una cola.
                    let r = (0..3).map(|i| t - i as f32 * 0.011).filter(|x| *x >= 0.0).map(|x| (-x * 190.0).exp()).fold(0.0, f32::max);
                    let cola = if t > 0.03 { (-(t - 0.03) * 4.0 / seg).exp() * 0.6 } else { 0.0 };
                    self.svf[0].paso(ruido, &filtro).1 * (r * (0.5 + golpe) + cola) * 1.9
                }
                3 | 4 | 6 => {
                    let mut m = 0.0;
                    for (i, r) in METAL.iter().enumerate() {
                        m += if avanzar(i, 205.0 * r) < 0.5 { 0.17 } else { -0.17 };
                    }
                    let mezcla = m * (0.4 + golpe * 0.6) + ruido * 0.5;
                    let ataque = if pieza == 6 { 0.65 + 0.35 * (-t * 14.0).exp() } else { 1.0 };
                    self.svf[0].paso(mezcla, &filtro).2 * env * ataque * 0.8
                }
                5 => {
                    let f = 105.0 * (1.0 + golpe * 1.1 * (-t * 24.0).exp());
                    let c = (avanzar(0, f) * TAU).sin() * env;
                    c + self.svf[0].paso(ruido, &filtro).0 * (-t * 70.0).exp() * brillo * 0.5
                }
                7 => {
                    let a = if avanzar(0, 540.0) < 0.5 { 0.5 } else { -0.5 };
                    let b = if avanzar(1, 802.0) < 0.5 { 0.5 } else { -0.5 };
                    self.svf[0].paso(a + b, &filtro).1 * (env * 0.6 + (-t * 60.0).exp() * golpe) * 1.3
                }
                8 => {
                    // El trinche contra las ranuras: muchos golpecitos que se aceleran.
                    let raspado = avanzar(0, (62.0 + 70.0 * t / seg.max(0.01)) * (0.7 + golpe * 0.6));
                    let diente = (1.0 - raspado).powi(3);
                    let forma = (t * 220.0).min(1.0) * (-(t / seg).powi(2) * 1.6).exp();
                    let f = self.svf[0].paso(ruido, &filtro);
                    (f.1 * 1.3 + f.2 * 0.35) * diente * forma * 1.7
                }
                9 => {
                    let f = 205.0 * (1.0 + golpe * 0.35 * (-t * 45.0).exp());
                    let c = (avanzar(0, f) * TAU).sin() + (avanzar(1, f * 1.52) * TAU).sin() * 0.28 * (-t * 25.0).exp();
                    c * env * 0.85 + self.svf[0].paso(ruido, &filtro).1 * (-t * 90.0).exp() * brillo
                }
                10 => ((avanzar(0, 2450.0) * TAU).sin() + (avanzar(1, 3900.0) * TAU).sin() * 0.2) * env * 0.7,
                _ => {
                    let forma = (t / 0.012).min(1.0) * env;
                    self.svf[0].paso(ruido, &filtro).2 * forma * 0.75
                }
            };
            let v = (v * empuje).tanh() * norma;
            self.emitir(s, v, v);
            if env < 2e-4 && t > 0.05 {
                self.activa = false;
            }
        }
    }

    fn muestra(&mut self, p: &[f32], m: &Muestra, fs: f32, salida: &mut [[f32; 2]]) {
        let n = m.datos.len();
        let (ini, fin) = ((p[2] * n as f32) as f64, (p[3] * n as f32) as f64);
        let largo = fin - ini;
        if largo < 2.0 {
            self.activa = false;
            return;
        }
        let (modo, reves) = (p[4] as usize, p[5] > 0.5);
        let paso = m.fs as f64 / fs as f64 * 2f64.powf((self.tono as f64 - p[0] as f64 + p[1] as f64) / 12.0);
        let amp = CoefAdsr::nuevo(p[6], 1.0, 1.0, p[7], fs);
        for s in salida {
            if self.pos >= largo {
                if modo == 2 {
                    self.pos %= largo;
                } else {
                    self.activa = false;
                    return;
                }
            }
            let x = if reves { fin - 1.0 - self.pos } else { ini + self.pos }.clamp(0.0, (n - 1) as f64);
            let (i, fr) = (x as usize, x.fract() as f32);
            let (a, b) = (m.datos[i], m.datos[(i + 1).min(n - 1)]);
            // Un fundido cortísimo al final evita el chasquido si la muestra termina en seco.
            let cola = if modo == 2 { 1.0 } else { ((largo - self.pos) / 96.0).min(1.0) as f32 };
            // En "Una vez" la muestra suena entera aunque la nota sea corta.
            let env = if modo == 0 && self.soltada && !self.cortada { 1.0 } else { self.amp.paso(&amp) } * cola;
            self.emitir(s, (a[0] + (b[0] - a[0]) * fr) * env, (a[1] + (b[1] - a[1]) * fr) * env);
            self.pos += paso;
        }
        if self.amp.etapa == Etapa::Fin && modo != 0 {
            self.activa = false;
        }
    }
}
