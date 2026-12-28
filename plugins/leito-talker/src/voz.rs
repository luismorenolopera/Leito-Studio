//! Motor DSP de Leito Talker: vocoder / talkbox monofónico inspirado en el DigiTech Talker.
//! Combina:
//!   1. Portadora monofónica densa (pulso glotal + sierra + suboctava de pecho + octava brillante)
//!      para que UNA SOLA NOTA suene llena, seca y robótica sin volverse un coro difuso.
//!   2. Banco de 32 bandas formantes con realce de contraste espectral (nitidez vocal).
//!   3. Paso directo de consonantes reales en alta frecuencia (> 2.7 kHz) desde la grabación original,
//!      para que "w", "k", "t", "f", "st", "str", "v" se entiendan con claridad cristalina.
//!   4. Modo legato melismático: las notas ligadas (solapadas) cambian el tono haciendo arpegios
//!      o trinos rápidos estilo Daft Punk SOBRE LA MISMA SÍLABA sin adelantar la letra;
//!      las notas separadas avanzan a la siguiente sílaba.

use std::f32::consts::TAU;
use std::sync::Arc;

pub const BANDAS: usize = 32;
/// 4 ms por cuadro para capturar consonantes rápidas con precisión.
pub const PASO: f32 = 0.004;
const MAX_SEG: usize = 60;
const MIN_TROZO: usize = 18;

/// Frecuencia central de cada una de las 32 bandas (110 Hz a 8200 Hz).
pub fn centro(b: usize) -> f32 {
    110.0 * (8200.0f32 / 110.0).powf(b as f32 / (BANDAS - 1) as f32)
}

#[derive(Clone, Copy, Default)]
pub struct Cuadro {
    pub banda: [f32; BANDAS],
    pub sibilancia: f32,
}

impl Cuadro {
    pub fn fuerza(&self) -> f32 {
        self.banda.iter().map(|v| v * v).sum::<f32>().sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trozo {
    /// Cuadro inicial y final.
    pub inicio: usize,
    pub sosten: usize,
    pub fin: usize,
    /// Muestra inicial y final en `consonantes` (a `fs_cons` Hz) para inyectar el ataque real.
    pub m_ini: usize,
    pub m_fin: usize,
}

#[derive(Default)]
pub struct VozAnalizada {
    pub cuadros: Vec<Cuadro>,
    pub trozos: Vec<Trozo>,
    /// Señal pasaaltos (> 2.7 kHz) de la voz original para conservar las consonantes reales.
    pub consonantes: Vec<f32>,
    pub fs_cons: f32,
    pub nombre: String,
}

#[derive(Clone, Copy, Default)]
pub struct BicuadBanda {
    b0: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BicuadBanda {
    pub fn nueva(b: usize, fs: f32, q: f32) -> Self {
        let f = centro(b);
        if f > fs * 0.45 {
            return Self::default();
        }
        let w = TAU * f / fs;
        let al = w.sin() / (2.0 * q);
        let a0 = 1.0 + al;
        BicuadBanda { b0: al / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - al) / a0, z1: 0.0, z2: 0.0 }
    }

    #[inline]
    pub fn pasar(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.z2 - self.a1 * y;
        self.z2 = -self.b0 * x - self.a2 * y;
        y
    }
}

pub fn leer_wav(ruta: &str) -> Result<(Vec<f32>, f32), String> {
    let mut l = hound::WavReader::open(ruta).map_err(|_| "No se pudo abrir el archivo WAV de voz".to_string())?;
    let e = l.spec();
    let (n, fs) = (e.channels.max(1) as usize, e.sample_rate as f32);
    let tope = MAX_SEG * e.sample_rate as usize * n;
    let junto: Vec<f32> = match e.sample_format {
        hound::SampleFormat::Float => l.samples::<f32>().take(tope).map_while(Result::ok).collect(),
        hound::SampleFormat::Int => l
            .samples::<i32>()
            .take(tope)
            .map_while(Result::ok)
            .map(|v| v as f32 / (1u64 << (e.bits_per_sample.max(1) - 1)) as f32)
            .collect(),
    };
    let x: Vec<f32> = junto
        .chunks_exact(n)
        .map(|c| c.iter().sum::<f32>() / n as f32)
        .map(|v| if v.is_finite() { v } else { 0.0 })
        .collect();
    if fs < 8000.0 || x.len() < (fs * 0.05) as usize {
        return Err("Archivo de voz vacío o inválido".into());
    }
    Ok((x, fs))
}

/// Pasaaltos de 2º orden (~2900 Hz) para extraer consonantes fricativas/oclusivas reales.
fn extraer_consonantes(x: &[f32], fs: f32) -> Vec<f32> {
    let f = 2900.0f32.min(fs * 0.42);
    let w = TAU * f / fs;
    let al = w.sin() / (2.0 * 0.707);
    let cosw = w.cos();
    let a0 = 1.0 + al;
    let b0 = ((1.0 + cosw) * 0.5) / a0;
    let b1 = -(1.0 + cosw) / a0;
    let b2 = b0;
    let a1 = (-2.0 * cosw) / a0;
    let a2 = (1.0 - al) / a0;
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut out = Vec::with_capacity(x.len());
    for &s in x {
        let y = b0 * s + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1;
        x1 = s;
        y2 = y1;
        y1 = y;
        out.push(y);
    }
    out
}

impl VozAnalizada {
    pub fn analizar(x: &[f32], fs: f32, corte: f32, nombre: String) -> Self {
        let salto = fs * PASO;
        let mut cuadros = vec![Cuadro::default(); (x.len() as f32 / salto) as usize + 1];
        let k = 1.0 - (-1.0 / (fs * 0.0045)).exp();
        for b in 0..BANDAS {
            let (mut f, mut g) = (BicuadBanda::nueva(b, fs, 3.8), BicuadBanda::nueva(b, fs, 3.8));
            let (mut s, mut t) = (0.0f32, 0.0f32);
            for (i, &v) in x.iter().enumerate() {
                let y = g.pasar(f.pasar(v));
                s += (y * y - s) * k;
                t += (s - t) * k;
                cuadros[(i as f32 / salto) as usize].banda[b] = t.max(0.0).sqrt();
            }
        }
        for c in &mut cuadros {
            let suma = |r: std::ops::Range<usize>| c.banda[r].iter().map(|v| v * v).sum::<f32>();
            let (bajo, alto) = (suma(0..22), suma(22..BANDAS));
            c.sibilancia = ((alto / (alto + bajo + 1e-12) - 0.25) / 0.45).clamp(0.0, 1.0);
        }
        let mayor = cuadros.iter().map(Cuadro::fuerza).fold(1e-9, f32::max);
        for c in &mut cuadros {
            for v in &mut c.banda {
                *v /= mayor;
            }
        }
        let consonantes = extraer_consonantes(x, fs);
        let mut v = VozAnalizada { cuadros, trozos: vec![], consonantes, fs_cons: fs, nombre };
        v.partir(corte);
        v
    }

    pub fn partir(&mut self, corte: f32) {
        let mut e: Vec<f32> = self.cuadros.iter().map(Cuadro::fuerza).collect();
        let fino = (corte - 0.6) / 0.4;
        let veces = if fino > 0.0 { 8.0 * (1.35f32 / 8.0).powf(fino.min(1.0)) } else { f32::MAX };
        let silencio = (((0.6 - corte).max(0.0) * 0.5 + 0.08) / PASO) as usize;
        let mut ultimo = None;
        for k in 0..e.len() {
            if e[k] > 0.018 {
                if let Some(u) = ultimo.replace(k)
                    && k - u <= silencio
                    && fino <= 0.0
                {
                    e[u..k].iter_mut().for_each(|v| *v = v.max(0.019));
                }
            }
        }
        let mut listos = vec![];
        let mut faltan = vec![];
        let mut i = 0;
        while i < e.len() {
            let fin = (i..e.len()).find(|k| (e[*k] > 0.018) != (e[i] > 0.018)).unwrap_or(e.len());
            if e[i] > 0.018 && fin - i >= 6 {
                faltan.push((i, fin));
            }
            i = fin;
        }
        faltan.reverse();
        while let Some((a, b)) = faltan.pop() {
            let mejor = if b - a < 2 * MIN_TROZO {
                None
            } else {
                let mut der = vec![0f32; b - a + 1];
                (a..b).rev().for_each(|k| der[k - a] = der[k - a + 1].max(e[k]));
                let mut izq = 0f32;
                (a..b)
                    .filter_map(|k| {
                        izq = izq.max(e[k]);
                        (k >= a + MIN_TROZO && k + MIN_TROZO <= b).then(|| (k, izq.min(der[k - a]) / e[k].max(1e-6)))
                    })
                    .max_by(|x, y| x.1.total_cmp(&y.1))
                    .filter(|m| m.1 > veces)
            };
            match mejor {
                Some((m, _)) => faltan.extend([(m, b), (a, m)]),
                None => listos.push((a, b)),
            }
        }
        self.trozos = listos.into_iter().take(64).map(|(a, b)| self.crear_trozo(a, b)).collect();
    }

    fn crear_trozo(&self, a: usize, b: usize) -> Trozo {
        let e = |k: usize| self.cuadros[k].fuerza();
        let vocal = |k: usize| e(k) * (1.0 - self.cuadros[k].sibilancia * 0.85);
        let mayor = (a..b).map(e).fold(0.0, f32::max);
        let inicio = (a..b).find(|k| e(*k) > mayor * 0.06).unwrap_or(a).saturating_sub(2).max(a);
        let pico_v = (inicio..b).map(vocal).fold(0.0, f32::max);
        // Punto de sostén en el núcleo estable de la vocal (no al final donde ya cae).
        let sosten = (inicio..b).rev().find(|k| vocal(*k) >= pico_v * 0.72).unwrap_or(inicio);
        let salto = (self.fs_cons * PASO).max(1.0);
        let m_ini = ((inicio as f32 * salto) as usize).min(self.consonantes.len());
        let m_fin = ((b as f32 * salto) as usize).min(self.consonantes.len());
        Trozo { inicio, sosten, fin: b, m_ini, m_fin }
    }

    pub fn de_fabrica() -> Self {
        // Sílabas sintéticas básicas separadas por >180 ms de silencio para partirse en 4 trozos.
        let fs = 48_000.0;
        let mut x = vec![0.0f32; 72_000];
        for (k, f0) in [600.0f32, 1400.0, 900.0, 1900.0].into_iter().enumerate() {
            let off = k * 17_000 + 800;
            for i in 0..6500 {
                let t = i as f32 / fs;
                let env = (t / 0.01).min((0.135 - t) / 0.02).clamp(0.0, 1.0);
                let s: f32 = (1..35).map(|h| 130.0 * h as f32).map(|g| (TAU * g * t).sin() / (1.0 + ((g - f0) / 110.0).powi(2))).sum();
                x[off + i] = s * env * 0.25;
            }
        }
        Self::analizar(&x, fs, 0.5, "Talker fábrica".into())
    }
}

#[derive(Clone, Copy)]
pub struct AjustesTalker {
    pub palabra: usize,
    pub velocidad: f32,
    /// Desplazamiento de formantes (-6 a +6 bandas).
    pub formante: f32,
    /// Tiempo de deslizamiento de tono (portamento).
    pub deslizar: f32,
    /// Nivel de suboctava de pecho (cuerpo masculino robótico tipo Talker).
    pub pecho: f32,
    /// Claridad de consonantes reales inyectadas + nitidez formante.
    pub diccion: f32,
    /// Brillo espectral + textura digital 90s (DigiTech Talker ~30 kHz).
    pub brillo: f32,
}

pub struct Talker {
    fs: f32,
    pub voz: Arc<VozAnalizada>,
    /// Pila de notas apretadas para legato monofónico perfecto.
    pila: Vec<(u8, f32)>,
    meta_tono: f32,
    tono: f32,
    fuerza: f32,
    env_amp: f32,
    fase: [f32; 4],
    trozo: Option<usize>,
    lugar: f32,
    pos_cons: f64,
    siguiente: usize,
    filtros: [[BicuadBanda; 2]; BANDAS],
    peso: [f32; BANDAS],
    cuadro: Cuadro,
    pub nivel: f32,
    ruido: u32,
    cuenta: u32,
    retencion_dig: [f32; 2],
    fase_dig: f32,
}

impl Talker {
    pub fn nuevo(fs: f32, voz: Arc<VozAnalizada>) -> Self {
        Talker {
            fs,
            voz,
            pila: Vec::with_capacity(8),
            meta_tono: 54.0,
            tono: 54.0,
            fuerza: 0.9,
            env_amp: 0.0,
            fase: [0.0, 0.25, 0.5, 0.13],
            trozo: None,
            lugar: 0.0,
            pos_cons: 0.0,
            siguiente: 0,
            filtros: std::array::from_fn(|b| [BicuadBanda::nueva(b, fs, 3.6); 2]),
            peso: [0.0; BANDAS],
            cuadro: Cuadro::default(),
            nivel: 0.0,
            ruido: 0x9e37_79b9,
            cuenta: 0,
            retencion_dig: [0.0; 2],
            fase_dig: 0.0,
        }
    }

    pub fn cambiar_voz(&mut self, nueva: Arc<VozAnalizada>) -> Arc<VozAnalizada> {
        self.trozo = None;
        self.siguiente = 0;
        std::mem::replace(&mut self.voz, nueva)
    }

    pub fn callar(&mut self) {
        self.pila.clear();
        self.env_amp = 0.0;
        self.trozo = None;
        self.siguiente = 0;
        self.filtros = std::array::from_fn(|b| [BicuadBanda::nueva(b, self.fs, 3.6); 2]);
    }

    pub fn desde_el_principio(&mut self) {
        self.siguiente = 0;
    }

    pub fn apretar(&mut self, nota: u8, vel: f32, a: &AjustesTalker) {
        let n = self.voz.trozos.len();
        if n == 0 {
            return;
        }
        let habia_nota = !self.pila.is_empty();
        self.pila.retain(|(k, _)| *k != nota);
        self.pila.push((nota, vel.clamp(0.1, 1.0)));
        self.meta_tono = nota as f32;
        self.fuerza = 0.35 + 0.65 * vel.clamp(0.1, 1.0);

        if !habia_nota {
            // Nota separada: avanza a la siguiente sílaba/palabra.
            if a.deslizar < 0.015 {
                self.tono = nota as f32;
            }
            let k = if a.palabra > 0 { (a.palabra - 1) % n } else { self.siguiente % n };
            self.siguiente = (self.siguiente + 1) % n;
            if let Some(t) = self.voz.trozos.get(k) {
                self.trozo = Some(k);
                self.lugar = t.inicio as f32;
                self.pos_cons = t.m_ini as f64;
            }
        }
        // Si ya había una nota apretada (legato!), NO avanza de sílaba:
        // permite hacer los arpegios/melismas rápidos de 1/16 de Daft Punk sobre la misma vocal.
    }

    pub fn soltar(&mut self, nota: u8) {
        self.pila.retain(|(k, _)| *k != nota);
        if let Some(&(ultima, vel)) = self.pila.last() {
            self.meta_tono = ultima as f32;
            self.fuerza = 0.35 + 0.65 * vel;
        }
    }

    fn azar(&mut self) -> f32 {
        self.ruido ^= self.ruido << 13;
        self.ruido ^= self.ruido >> 17;
        self.ruido ^= self.ruido << 5;
        self.ruido as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    fn actualizar_bandas(&mut self, a: &AjustesTalker) {
        let dt = 16.0 / self.fs;
        let apretada = !self.pila.is_empty();
        let mut meta = Cuadro::default();
        let mut fin_cola = true;

        if let Some(t) = self.trozo.and_then(|k| self.voz.trozos.get(k)) {
            let paso = (dt / PASO) * a.velocidad;
            if apretada {
                // Avanza hasta el núcleo de sostén; si sigue apretada, respira suavemente alrededor del núcleo.
                self.lugar = (self.lugar + paso).min(t.sosten as f32);
            } else {
                // Al soltar, recorre rápidamente la consonante final ("rk", "t", "s", "r") y corta limpio.
                if self.lugar < t.sosten as f32 {
                    self.lugar = t.sosten as f32;
                    let salto = (self.voz.fs_cons * PASO).max(1.0);
                    self.pos_cons = ((t.sosten as f32 * salto) as f64).min(t.m_fin as f64);
                }
                self.lugar += paso * 1.45;
            }
            fin_cola = self.lugar >= (t.fin - 1) as f32;
            let i = (self.lugar as usize).min(t.fin.saturating_sub(1));
            let j = (i + 1).min(t.fin.saturating_sub(1));
            let fr = self.lugar.fract();
            let (x, y) = (&self.voz.cuadros[i], &self.voz.cuadros[j]);
            let mayor = self.voz.cuadros[t.inicio..=t.sosten.min(self.voz.cuadros.len() - 1)]
                .iter()
                .step_by(2)
                .map(Cuadro::fuerza)
                .fold(1e-3, f32::max);
            let norm = mayor.powf(-0.72);
            // Realce de contraste formante: afila picos vocales (F1, F2, F3) y limpia el zumbido entre bandas.
            let contraste = 1.0 + a.diccion * 0.45;
            for b in 0..BANDAS {
                let crudo = ((x.banda[b] + (y.banda[b] - x.banda[b]) * fr) * norm).clamp(0.0, 2.2);
                meta.banda[b] = crudo.powf(contraste);
            }
            meta.sibilancia = x.sibilancia + (y.sibilancia - x.sibilancia) * fr;
        }

        // Compuerta apretada estilo Daft Punk: ataque inmediato y corte seco tras la consonante final.
        let k_sube = 1.0 - (-dt / 0.0022).exp();
        let k_baja = 1.0 - (-dt / 0.009).exp();
        if apretada {
            self.env_amp += (1.0 - self.env_amp) * k_sube;
        } else if !fin_cola {
            self.env_amp += (0.65 - self.env_amp) * k_baja;
        } else {
            self.env_amp -= self.env_amp * (1.0 - (-dt / 0.0055).exp());
        }

        let f0 = hz(self.tono);
        let k_env = 1.0 - (-dt / 0.0032).exp();
        self.cuadro.sibilancia += (meta.sibilancia - self.cuadro.sibilancia) * k_env;
        for b in 0..BANDAS {
            let de = b as f32 - a.formante;
            let v = if de < 0.0 || de > (BANDAS - 1) as f32 {
                0.0
            } else {
                let i = (de as usize).min(BANDAS - 2);
                meta.banda[i] + (meta.banda[i + 1] - meta.banda[i]) * (de - i as f32)
            };
            self.cuadro.banda[b] += (v - self.cuadro.banda[b]) * k_env;
            let f = centro(b);
            let tilt = (f / 850.0).powf((a.brillo - 0.35) * 0.95);
            self.peso[b] = self.cuadro.banda[b] * (f / f0).clamp(0.35, 6.0).sqrt() * tilt;
        }
    }

    pub fn muestra(&mut self, a: &AjustesTalker) -> [f32; 2] {
        if self.cuenta == 0 {
            self.cuenta = 16;
            self.actualizar_bandas(a);
        }
        self.cuenta -= 1;

        if self.env_amp < 1e-4 && self.pila.is_empty() {
            self.nivel *= 0.995;
            return [0.0; 2];
        }

        let k_tono = if a.deslizar > 0.002 {
            1.0 - (-1.0 / (a.deslizar * 0.16 * self.fs)).exp()
        } else {
            1.0
        };
        self.tono += (self.meta_tono - self.tono) * k_tono;

        // Portadora glotal densa estilo DigiTech Talker:
        // Fundamental (sierra + pulso glotal estrecho) + Suboctava de pecho + Octava alta armónica.
        let dt0 = (hz(self.tono) / self.fs).min(0.45);
        let dt_sub = (dt0 * 0.5).min(0.45);
        let dt_hi = (dt0 * 2.0).min(0.45);
        let dt_det = (dt0 * 1.0035).min(0.45);
        self.fase[0] = (self.fase[0] + dt0).fract();
        self.fase[1] = (self.fase[1] + dt_sub).fract();
        self.fase[2] = (self.fase[2] + dt_hi).fract();
        self.fase[3] = (self.fase[3] + dt_det).fract();

        let glotal = sierra(self.fase[0], dt0) * 0.58
            + pulso(self.fase[0], 0.22, dt0) * 0.42
            + sierra(self.fase[3], dt_det) * 0.25;
        let sub = (sierra(self.fase[1], dt_sub) * 0.65 + pulso(self.fase[1], 0.30, dt_sub) * 0.35) * a.pecho * 0.85;
        let oct_alta = pulso(self.fase[2], 0.18, dt_hi) * (0.18 + a.brillo * 0.22);

        // Excitación ligeramente saturada para llenar todas las bandas formantes incluso en una sola nota.
        let portadora = ((glotal + sub + oct_alta) * 1.35).tanh();

        // Consonante real pasaaltos sincronizada desde la voz grabada + refuerzo sibilante limpio.
        let mut cons_real = 0.0f32;
        if let Some(t) = self.trozo.and_then(|k| self.voz.trozos.get(k))
            && !self.voz.consonantes.is_empty()
        {
            let paso_c = (self.voz.fs_cons as f64 / self.fs as f64) * a.velocidad as f64;
            let idx = self.pos_cons as usize;
            if idx + 1 < t.m_fin {
                let fr = self.pos_cons.fract() as f32;
                cons_real = self.voz.consonantes[idx] * (1.0 - fr) + self.voz.consonantes[idx + 1] * fr;
                let tope_sosten = (t.sosten as f64 * (self.voz.fs_cons * PASO) as f64).min(t.m_fin as f64);
                if self.pila.is_empty() || self.pos_cons < tope_sosten {
                    self.pos_cons += paso_c;
                }
            }
        }

        let sib = self.cuadro.sibilancia;
        let ruido_sib = self.azar() * sib * (0.16 + 0.22 * a.diccion);
        let exc = portadora * (1.0 - sib * 0.65) + ruido_sib;

        let (mut l, mut r) = (0.0f32, 0.0f32);
        for b in 0..BANDAS {
            let [f, g] = &mut self.filtros[b];
            let y = g.pasar(f.pasar(exc)) * self.peso[b];
            // Imagen estéreo súper centrada y firme como la voz principal de HBFS (microapertura arriba).
            let lado = if b < 14 { 0.0 } else if b % 2 == 0 { 0.14 } else { -0.14 };
            let y = if b % 2 == 0 { y } else { -y };
            l += y * (1.0 - lado);
            r += y * (1.0 + lado);
        }

        // Inyecta SOLO consonantes sordas reales (sibilancias y ataque inicial de 25 ms),
        // nunca la vocal hablada, para que el tono sea 100% robótico y afinado sin fuga de voz seca.
        let env_ataque = if let Some(t) = self.trozo.and_then(|k| self.voz.trozos.get(k)) {
            let cuadros_desde_ini = (self.lugar - t.inicio as f32).max(0.0);
            (1.0 - cuadros_desde_ini / 6.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mascara_sorda = (sib * 1.15 + env_ataque * 0.45).clamp(0.0, 1.0);
        let inyeccion = cons_real * mascara_sorda * (0.25 + 0.55 * a.diccion);
        l = (l * 2.15 + inyeccion) * self.env_amp * self.fuerza;
        r = (r * 2.15 + inyeccion) * self.env_amp * self.fuerza;

        // Sutil carácter digital años 90 (~29 kHz / 13-bit estilo pedal DigiTech Talker).
        let tasa_dig = 29_500.0 / self.fs;
        self.fase_dig += tasa_dig;
        if self.fase_dig >= 1.0 {
            self.fase_dig -= 1.0;
            let q = 4096.0;
            self.retencion_dig[0] = (l * q).round() / q;
            self.retencion_dig[1] = (r * q).round() / q;
        }
        let mezcla_dig = 0.35 * a.brillo;
        let out_l = (l * (1.0 - mezcla_dig) + self.retencion_dig[0] * mezcla_dig).tanh();
        let out_r = (r * (1.0 - mezcla_dig) + self.retencion_dig[1] * mezcla_dig).tanh();

        self.nivel += (out_l.abs().max(out_r.abs()) - self.nivel) * 0.004;
        [out_l, out_r]
    }
}

fn hz(tono: f32) -> f32 {
    440.0 * 2f32.powf((tono - 69.0) / 12.0)
}

fn blep(f: f32, dt: f32) -> f32 {
    if f < dt {
        let t = f / dt;
        t + t - t * t - 1.0
    } else if f > 1.0 - dt {
        let t = (f - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

fn sierra(f: f32, dt: f32) -> f32 {
    2.0 * f - 1.0 - blep(f, dt)
}

fn pulso(f: f32, ancho: f32, dt: f32) -> f32 {
    let x = if f < ancho { 1.0 } else { -1.0 };
    x + blep(f, dt) - blep((f - ancho).rem_euclid(1.0), dt)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn legato_mantiene_silaba_y_separada_avanza() {
        let v = Arc::new(VozAnalizada::de_fabrica());
        assert_eq!(v.trozos.len(), 4);
        let mut t = Talker::nuevo(48_000.0, v);
        let a = AjustesTalker { palabra: 0, velocidad: 1.0, formante: 0.0, deslizar: 0.1, pecho: 0.6, diccion: 0.7, brillo: 0.6 };

        // Nota 1 -> sílaba 0
        t.apretar(54, 0.9, &a);
        assert_eq!(t.trozo, Some(0));
        for _ in 0..2400 {
            let s = t.muestra(&a);
            assert!(s[0].is_finite() && s[1].is_finite());
        }
        // Nota 2 en legato (sin soltar la 54) -> sigue en sílaba 0!
        t.apretar(57, 0.9, &a);
        assert_eq!(t.trozo, Some(0));
        for _ in 0..2400 {
            t.muestra(&a);
        }
        // Soltamos ambas -> silencio, y la próxima nota avanza a sílaba 1.
        t.soltar(54);
        t.soltar(57);
        for _ in 0..12_000 {
            t.muestra(&a);
        }
        t.apretar(61, 0.9, &a);
        assert_eq!(t.trozo, Some(1));
    }
}
