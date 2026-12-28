//! Motor de audio de Leito Funk: Wurlitzer, Clavinet con auto-wah, metales disco y solo de talkbox.

use std::f32::consts::TAU;

pub const MODOS: [&str; 4] = ["Wurlitzer", "Clavinet Wah", "Metales Disco", "Talkbox Solo"];
const MAX_VOCES: usize = 12;

#[derive(Clone, Copy)]
pub struct Ajustes {
    pub modo: usize,
    pub brillo: f32,
    pub wah: f32,
    pub mordida: f32,
    pub cuerpo: f32,
    pub tremolo: f32,
    pub deslizar: f32,
}

#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    /// Filtro de variable de estado (Cytomic): devuelve (pasabajos, pasabanda, pasaaltos).
    fn paso(&mut self, x: f32, f: f32, q: f32, fs: f32) -> (f32, f32, f32) {
        let f = f.clamp(30.0, fs * 0.44);
        let g = (std::f32::consts::PI * f / fs).tan();
        let k = 1.0 / q.max(0.5);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1, x - k * v1 - v2)
    }
}

#[derive(Clone, Copy)]
struct Voz {
    activa: bool,
    apretada: bool,
    nota: u8,
    meta: f32,
    tono: f32,
    fuerza: f32,
    edad: u32,
    suelta: u32,
    fase: [f32; 4],
    env_amp: f32,
    env_fil: f32,
    fil: [Svf; 3],
    ruido: u32,
    turno: u64,
}

impl Voz {
    fn nueva(semilla: u32) -> Self {
        Voz {
            activa: false,
            apretada: false,
            nota: 60,
            meta: 60.0,
            tono: 60.0,
            fuerza: 0.0,
            edad: 0,
            suelta: 0,
            fase: [0.0; 4],
            env_amp: 0.0,
            env_fil: 0.0,
            fil: [Svf::default(); 3],
            ruido: semilla | 1,
            turno: 0,
        }
    }

    fn azar(&mut self) -> f32 {
        self.ruido ^= self.ruido << 13;
        self.ruido ^= self.ruido >> 17;
        self.ruido ^= self.ruido << 5;
        self.ruido as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

pub struct MotorFunk {
    fs: f32,
    voces: [Voz; MAX_VOCES],
    turno: u64,
    fase_lfo: f32,
    ultimo_tono: f32,
    pub nivel: f32,
    pub nivel_wah: f32,
}

impl MotorFunk {
    pub fn nuevo(fs: f32) -> Self {
        MotorFunk {
            fs,
            voces: std::array::from_fn(|i| Voz::nueva(0x1357_9bdfu32.wrapping_add(i as u32 * 9973))),
            turno: 0,
            fase_lfo: 0.0,
            ultimo_tono: 66.0,
            nivel: 0.0,
            nivel_wah: 0.0,
        }
    }

    pub fn callar(&mut self) {
        for v in &mut self.voces {
            v.activa = false;
            v.apretada = false;
            v.env_amp = 0.0;
            v.env_fil = 0.0;
            v.fil = [Svf::default(); 3];
        }
        self.nivel = 0.0;
        self.nivel_wah = 0.0;
    }

    pub fn apretar(&mut self, nota: u8, fuerza: f32, a: &Ajustes) {
        self.turno += 1;
        let f = fuerza.clamp(0.05, 1.0);
        // Talkbox Solo es monofónico con legato expresivo.
        if a.modo == 3 {
            let v = &mut self.voces[0];
            let legato = v.activa && v.apretada;
            v.activa = true;
            v.apretada = true;
            v.nota = nota;
            v.meta = nota as f32;
            if !legato {
                v.tono = if a.deslizar > 0.02 { self.ultimo_tono } else { nota as f32 };
                v.edad = 0;
                v.env_fil = 1.0;
            } else {
                v.env_fil = v.env_fil.max(0.75);
            }
            v.fuerza = f;
            v.suelta = 0;
            v.turno = self.turno;
            self.ultimo_tono = nota as f32;
            for otra in &mut self.voces[1..] {
                otra.activa = false;
            }
            return;
        }
        let idx = self
            .voces
            .iter()
            .position(|v| !v.activa)
            .or_else(|| self.voces.iter().position(|v| v.nota == nota))
            .or_else(|| self.voces.iter().enumerate().min_by_key(|(_, v)| (v.apretada as u8, v.turno)).map(|(i, _)| i))
            .unwrap_or(0);
        let v = &mut self.voces[idx];
        v.activa = true;
        v.apretada = true;
        v.nota = nota;
        v.meta = nota as f32;
        v.tono = if a.deslizar > 0.02 { self.ultimo_tono } else { nota as f32 };
        v.fuerza = f;
        v.edad = 0;
        v.suelta = 0;
        v.fase = [0.0, 0.25, 0.5, 0.75];
        v.env_amp = 0.0;
        v.env_fil = 1.0;
        v.fil = [Svf::default(); 3];
        v.turno = self.turno;
        self.ultimo_tono = nota as f32;
    }

    pub fn soltar(&mut self, nota: u8, a: &Ajustes) {
        if a.modo == 3 {
            if self.voces[0].nota == nota {
                self.voces[0].apretada = false;
            }
            return;
        }
        for v in &mut self.voces {
            if v.activa && v.nota == nota {
                v.apretada = false;
            }
        }
    }

    pub fn muestra(&mut self, a: &Ajustes) -> [f32; 2] {
        let fs = self.fs;
        let lfo_hz = match a.modo {
            0 => 4.2 + a.tremolo * 3.0,
            1 => 2.5 + a.tremolo * 4.0,
            2 => 5.0,
            _ => 5.6 + a.tremolo * 2.0,
        };
        self.fase_lfo = (self.fase_lfo + lfo_hz / fs).fract();
        let lfo = (self.fase_lfo * TAU).sin();

        let desliz_s = a.deslizar * a.deslizar * 0.25;
        let k_tono = if desliz_s > 0.0005 { 1.0 - (-1.0 / (desliz_s * fs)).exp() } else { 1.0 };

        let (mut izq, mut der) = (0.0f32, 0.0f32);
        let mut max_wah = 0.0f32;

        for v in &mut self.voces {
            if !v.activa {
                continue;
            }
            v.edad = v.edad.saturating_add(1);
            if !v.apretada {
                v.suelta = v.suelta.saturating_add(1);
            }
            v.tono += (v.meta - v.tono) * k_tono;
            let t = v.edad as f32 / fs;

            let (sl, sr, wah_v) = match a.modo {
                0 => sintesis_wurlitzer(v, t, lfo, a, fs),
                1 => sintesis_clavinet(v, t, lfo, a, fs),
                2 => sintesis_metales(v, t, lfo, a, fs),
                _ => sintesis_talkbox(v, t, lfo, a, fs),
            };
            izq += sl;
            der += sr;
            max_wah = max_wah.max(wah_v);

            if !v.apretada && v.env_amp < 5e-4 && v.suelta > (fs * 0.02) as u32 {
                v.activa = false;
            }
        }

        // Calidez analógica de cinta en la salida.
        let drive = 1.0 + a.mordida * 0.9;
        let l = (izq * drive).tanh() * (1.0 / drive.sqrt());
        let r = (der * drive).tanh() * (1.0 / drive.sqrt());
        let pico = l.abs().max(r.abs());
        self.nivel += (pico - self.nivel) * 0.004;
        self.nivel_wah += (max_wah - self.nivel_wah) * 0.01;
        [l, r]
    }
}

/// Modo 0: Piano eléctrico Wurlitzer / Rhodes años 70 con ladrido armónico y trémolo estéreo.
fn sintesis_wurlitzer(v: &mut Voz, t: f32, lfo: f32, a: &Ajustes, fs: f32) -> (f32, f32, f32) {
    let f = hz(v.tono);
    let dt = (f / fs).min(0.45);
    let dt2 = (f * 2.0 / fs).min(0.45);
    let dt3 = (f * 3.0 / fs).min(0.45);
    let dt_camp = (f * 7.04 / fs).min(0.45);
    v.fase[0] = (v.fase[0] + dt).fract();
    v.fase[1] = (v.fase[1] + dt2).fract();
    v.fase[2] = (v.fase[2] + dt3).fract();
    v.fase[3] = (v.fase[3] + dt_camp).fract();

    let caida = 0.65 + a.cuerpo * 2.4;
    let soltar = 0.09 + a.cuerpo * 0.16;
    let at = 1.0 - (-1.0 / (0.0025 * fs)).exp();
    let dec = (-1.0 / (caida * fs)).exp();
    let rel = (-1.0 / (soltar * fs)).exp();
    if v.apretada {
        if v.edad < (0.006 * fs) as u32 {
            v.env_amp += (1.0 - v.env_amp) * at;
        } else {
            v.env_amp = (v.env_amp * dec).max(0.12 * a.cuerpo);
        }
    } else {
        v.env_amp *= rel;
    }

    // Ladrido característico de lengüeta Wurlitzer al tocar fuerte.
    let bark_env = (-t * (10.0 - a.cuerpo * 4.0)).exp();
    let tine_env = (-t * 26.0).exp();
    let s1 = (v.fase[0] * TAU).sin();
    let s2 = (v.fase[1] * TAU).sin();
    let s3 = (v.fase[2] * TAU).sin();
    let camp = (v.fase[3] * TAU).sin() * tine_env * (0.14 + 0.35 * a.brillo) * v.fuerza;
    let golpe = v.azar() * (-t * 140.0).exp() * 0.08 * v.fuerza;

    let crudo = s1 * 0.85 + s2 * (0.28 + 0.42 * bark_env * v.fuerza) + s3 * (0.12 + 0.25 * a.mordida) * bark_env + camp + golpe;
    // Saturación asimétrica suave (calidez de amplificador de tubos Wurlitzer).
    let emp = 1.2 + (a.mordida * 2.6 + a.wah * 0.8) * v.fuerza * (0.4 + 0.6 * bark_env);
    let sat = (crudo * emp + 0.12 * crudo * crudo).tanh() / emp.sqrt();

    let corte = 650.0 + a.brillo * 4800.0 + a.wah * 2800.0 * bark_env * v.fuerza;
    let y = v.fil[0].paso(sat, corte, 0.75 + a.wah * 0.9, fs).0;
    let amp = v.env_amp * v.fuerza * 0.44;
    let pan_l = 1.0 - a.tremolo * 0.38 * (0.5 + 0.5 * lfo);
    let pan_r = 1.0 - a.tremolo * 0.38 * (0.5 - 0.5 * lfo);
    (y * amp * pan_l, y * amp * pan_r, bark_env * a.wah)
}

/// Modo 1: Clavinet funk Hohner D6 con filtro Auto-Wah resonante (sonido disco-funk 70s).
fn sintesis_clavinet(v: &mut Voz, t: f32, lfo: f32, a: &Ajustes, fs: f32) -> (f32, f32, f32) {
    let f = hz(v.tono);
    let dt = (f / fs).min(0.45);
    v.fase[0] = (v.fase[0] + dt).fract();
    v.fase[1] = (v.fase[1] + dt * 1.0018).fract();

    let caida = 0.22 + a.cuerpo * 0.9;
    let soltar = 0.035 + a.cuerpo * 0.07;
    let at = 1.0 - (-1.0 / (0.0012 * fs)).exp();
    let dec = (-1.0 / (caida * fs)).exp();
    let rel = (-1.0 / (soltar * fs)).exp();
    if v.apretada {
        if v.edad < (0.003 * fs) as u32 {
            v.env_amp += (1.0 - v.env_amp) * at;
        } else {
            v.env_amp *= dec;
        }
    } else {
        v.env_amp *= rel;
    }

    // Pulso estrecho + cancelación de pastilla estilo clavinet.
    let p1 = pulso(v.fase[0], 0.16, dt);
    let p2 = pulso(v.fase[1], 0.28, dt) * 0.55;
    let click = v.azar() * (-t * 220.0).exp() * 0.35;
    let mut x = (p1 - p2 * 0.65) * 0.7 + click;
    x = (x * (1.3 + a.mordida * 2.5)).tanh();

    // Envolvente Auto-Wah rápida y funky.
    let wah_dec = (-1.0 / ((0.06 + a.cuerpo * 0.14) * fs)).exp();
    v.env_fil *= wah_dec;
    let barrido = v.env_fil * (0.4 + 0.6 * v.fuerza);
    let f_wah = (280.0 + a.brillo * 1400.0) * 2f32.powf((a.wah * 3.4 * barrido + a.tremolo * 0.35 * lfo).clamp(-1.0, 4.2));
    let q_wah = 1.1 + a.wah * 4.2;
    let (lp, bp, _) = v.fil[0].paso(x, f_wah, q_wah, fs);
    let y = lp * (1.0 - a.wah * 0.45) + bp * (a.wah * 0.85);

    let amp = v.env_amp * v.fuerza * 0.42;
    let ancho = ((v.nota as f32 - 60.0) / 36.0).clamp(-0.35, 0.35);
    (y * amp * (1.0 - ancho), y * amp * (1.0 + ancho), barrido * a.wah)
}

/// Modo 2: Metales disco-funk años 70 (sección de bronces sintéticos con empuje).
fn sintesis_metales(v: &mut Voz, t: f32, lfo: f32, a: &Ajustes, fs: f32) -> (f32, f32, f32) {
    // Pequeño barrido ascendente de afinación en el ataque, típico de metales funk.
    let scoop = -0.32 * (-t * 32.0).exp();
    let vib = lfo * a.tremolo * 0.18 * (t * 2.5).min(1.0);
    let base = v.tono + scoop + vib;
    let det = [0.0, 0.11, -0.11, -12.0];
    let mut izq = 0.0;
    let mut der = 0.0;
    for i in 0..4 {
        let dt = (hz(base + det[i]) / fs).min(0.45);
        v.fase[i] = (v.fase[i] + dt).fract();
        let w = if i == 3 { sierra(v.fase[i], dt) * 0.35 } else { sierra(v.fase[i], dt) * 0.55 + pulso(v.fase[i], 0.35, dt) * 0.25 };
        let pan = match i {
            1 => (1.15, 0.85),
            2 => (0.85, 1.15),
            _ => (1.0, 1.0),
        };
        izq += w * pan.0;
        der += w * pan.1;
    }

    let at = 1.0 - (-1.0 / ((0.012 + (1.0 - a.mordida) * 0.015) * fs)).exp();
    let rel = (-1.0 / ((0.08 + a.cuerpo * 0.18) * fs)).exp();
    if v.apretada {
        v.env_amp += (1.0 - v.env_amp) * at;
    } else {
        v.env_amp *= rel;
    }

    let env_f = (1.0 - (-t * 28.0).exp()) * (0.45 + 0.55 * (-t * (3.5 - a.cuerpo * 1.5)).exp());
    let corte = 500.0 + a.brillo * 3200.0 + a.wah * 4500.0 * env_f * v.fuerza;
    let q = 0.9 + a.wah * 1.6;
    let yl = v.fil[0].paso(izq * 0.45, corte, q, fs).0;
    let yr = v.fil[1].paso(der * 0.45, corte, q, fs).0;
    let amp = v.env_amp * v.fuerza * 0.36;
    (yl * amp, yr * amp, env_f * a.wah)
}

/// Modo 3: Solo Talkbox / Guitarra Wah estilo Daft Punk (portadora rica + 3 formantes vocales).
fn sintesis_talkbox(v: &mut Voz, t: f32, lfo: f32, a: &Ajustes, fs: f32) -> (f32, f32, f32) {
    let vib = lfo * (0.08 + a.tremolo * 0.35) * (t * 3.0).min(1.0);
    let base = v.tono + vib;
    let dt1 = (hz(base) / fs).min(0.45);
    let dt2 = (hz(base + 0.07) / fs).min(0.45);
    let dt_sub = (hz(base - 12.0) / fs).min(0.45);
    v.fase[0] = (v.fase[0] + dt1).fract();
    v.fase[1] = (v.fase[1] + dt2).fract();
    v.fase[2] = (v.fase[2] + dt_sub).fract();

    let at = 1.0 - (-1.0 / (0.005 * fs)).exp();
    let rel = (-1.0 / ((0.06 + a.cuerpo * 0.14) * fs)).exp();
    if v.apretada {
        v.env_amp += (1.0 - v.env_amp) * at;
    } else {
        v.env_amp *= rel;
    }

    // Portadora rica estilo guitarra con overdrive / sinte analógico + ataque de púa.
    let s = sierra(v.fase[0], dt1) * 0.58 + pulso(v.fase[1], 0.25, dt2) * 0.45 + sierra(v.fase[2], dt_sub) * (0.18 + a.cuerpo * 0.25);
    let pick = v.azar() * (-t * 190.0).exp() * 0.25 * v.fuerza;
    let gain = 2.4 + a.mordida * 6.5;
    let dist = ((s + pick) * gain + 0.20 * s * s * gain).tanh();

    // Envolvente vocal ("ow-ah-eh-ee" según ataque, brillo y wah).
    let dec_f = (-1.0 / ((0.12 + a.cuerpo * 0.18) * fs)).exp();
    v.env_fil = (v.env_fil * dec_f).max(0.22);
    let pos = (a.brillo * 0.55 + v.env_fil * a.wah * 0.85 + lfo * a.tremolo * 0.14).clamp(0.0, 1.0);
    // Interpola entre vocales: O (450, 850, 2450) -> A (730, 1250, 2600) -> E (520, 1950, 2750) -> I (350, 2350, 3100)
    let (f1, f2, f3) = formantes(pos);
    let q = 3.0 + a.wah * 3.2;
    let b1 = v.fil[0].paso(dist, f1, q, fs).1 * 1.15;
    let b2 = v.fil[1].paso(dist, f2, q * 1.1, fs).1 * 1.25;
    let b3 = v.fil[2].paso(dist, f3, q * 1.15, fs).1 * 0.72;
    let vocal = (b1 + b2 + b3) * 0.74 + dist * (0.24 * (1.0 - a.wah * 0.45));

    let amp = v.env_amp * v.fuerza * 0.86;
    (vocal * amp * (1.0 + lfo * a.tremolo * 0.08), vocal * amp * (1.0 - lfo * a.tremolo * 0.08), pos)
}

fn formantes(p: f32) -> (f32, f32, f32) {
    const TAB: [(f32, f32, f32); 4] = [
        (430.0, 820.0, 2400.0),  // O
        (740.0, 1240.0, 2620.0), // A
        (530.0, 1920.0, 2780.0), // E
        (360.0, 2380.0, 3150.0), // I
    ];
    let x = p.clamp(0.0, 1.0) * 3.0;
    let i = (x as usize).min(2);
    let k = x - i as f32;
    let (a, b) = (TAB[i], TAB[i + 1]);
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k)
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
    fn todos_los_modos_suenan_y_se_callan() {
        for modo in 0..4 {
            let mut m = MotorFunk::nuevo(48_000.0);
            let a = Ajustes { modo, brillo: 0.65, wah: 0.7, mordida: 0.5, cuerpo: 0.6, tremolo: 0.35, deslizar: 0.25 };
            m.apretar(66, 0.9, &a);
            if modo != 3 {
                m.apretar(69, 0.85, &a);
                m.apretar(73, 0.85, &a);
            }
            let mut pico = 0.0f32;
            for _ in 0..12_000 {
                let s = m.muestra(&a);
                assert!(s[0].is_finite() && s[1].is_finite() && s[0].abs() <= 1.05 && s[1].abs() <= 1.05);
                pico = pico.max(s[0].abs()).max(s[1].abs());
            }
            assert!(pico > 0.08, "modo {modo} muy callado: {pico}");
            m.soltar(66, &a);
            m.soltar(69, &a);
            m.soltar(73, &a);
            for _ in 0..72_000 {
                m.muestra(&a);
            }
            let cola = (0..2400).map(|_| m.muestra(&a)[0].abs()).fold(0.0f32, f32::max);
            assert!(cola < 1e-2, "modo {modo} no se apagó: {cola}");
        }
    }
}
