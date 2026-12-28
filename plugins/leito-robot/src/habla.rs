//! El habla: una voz convertida en cuadros que dicen cuánta fuerza hay en cada banda, y partida en trozos.

use std::f32::consts::TAU;

pub const BANDAS: usize = 24;
/// Segundos de cada cuadro.
pub const PASO: f32 = 0.005;
const MAXIMO: usize = 60;
const MIN_TROZO: usize = 16;

/// Centro de cada banda: 24 pasos iguales al oído entre 100 y 9000 Hz.
pub fn centro(b: usize) -> f32 {
    100.0 * 90f32.powf(b as f32 / (BANDAS - 1) as f32)
}

#[derive(Clone, Copy, Default)]
pub struct Cuadro {
    pub banda: [f32; BANDAS],
    /// De 0, voz, a 1, puro aire como en una «s».
    pub aire: f32,
}

impl Cuadro {
    pub fn fuerza(&self) -> f32 {
        self.banda.iter().map(|v| v * v).sum::<f32>().sqrt()
    }
}

/// Una palabra o sílaba, en cuadros.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trozo {
    pub inicio: usize,
    /// Donde espera mientras la nota siga apretada: el final de la vocal.
    pub sosten: usize,
    pub fin: usize,
}

#[derive(Default)]
pub struct Habla {
    pub cuadros: Vec<Cuadro>,
    pub trozos: Vec<Trozo>,
    pub nombre: String,
}

/// Pasabanda de segundo orden, con pico 1.
#[derive(Clone, Copy, Default)]
pub struct Filtro {
    b0: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Filtro {
    pub fn banda(b: usize, fs: f32) -> Self {
        let f = centro(b);
        if f > fs * 0.45 {
            return Filtro::default();
        }
        let w = TAU * f / fs;
        // Dos en cadena se cruzan con las vecinas cerca de -3 dB.
        let al = w.sin() / (2.0 * 3.4);
        let a0 = 1.0 + al;
        Filtro { b0: al / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - al) / a0, z1: 0.0, z2: 0.0 }
    }
    pub fn pasar(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.z2 - self.a1 * y;
        self.z2 = -self.b0 * x - self.a2 * y;
        y
    }
}

/// Un archivo WAV en una sola pista.
pub fn leer(ruta: &str) -> Result<(Vec<f32>, f32), String> {
    let mut l = hound::WavReader::open(ruta).map_err(|e| match e {
        hound::Error::IoError(_) => "No se encontró el archivo de la voz".to_string(),
        _ => "Ese archivo no es un WAV que se pueda leer".to_string(),
    })?;
    let e = l.spec();
    let (n, fs) = (e.channels.max(1) as usize, e.sample_rate as f32);
    let tope = MAXIMO * e.sample_rate as usize * n;
    let junto: Vec<f32> = match e.sample_format {
        hound::SampleFormat::Float => l.samples::<f32>().take(tope).map_while(Result::ok).collect(),
        hound::SampleFormat::Int => l.samples::<i32>().take(tope).map_while(Result::ok).map(|v| v as f32 / (1u64 << (e.bits_per_sample.max(1) - 1)) as f32).collect(),
    };
    let x: Vec<f32> = junto.chunks_exact(n).map(|c| c.iter().sum::<f32>() / n as f32).map(|v| if v.is_finite() { v } else { 0.0 }).collect();
    if fs < 8000.0 || x.len() < (fs * 0.05) as usize || x.iter().all(|v| v.abs() < 1e-4) {
        return Err("Ese archivo no tiene voz: está vacío o en silencio".into());
    }
    Ok((x, fs))
}

impl Habla {
    pub fn analizar(x: &[f32], fs: f32, corte: f32, nombre: String) -> Self {
        let salto = fs * PASO;
        let mut cuadros = vec![Cuadro::default(); (x.len() as f32 / salto) as usize + 1];
        // Alcanza a tapar el zumbido de una voz grave sin borrar las consonantes.
        let k = 1.0 - (-1.0 / (fs * 0.006)).exp();
        for b in 0..BANDAS {
            let (mut f, mut g) = (Filtro::banda(b, fs), Filtro::banda(b, fs));
            let (mut s, mut t) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let y = g.pasar(f.pasar(*v));
                s += (y * y - s) * k;
                t += (s - t) * k;
                cuadros[(i as f32 / salto) as usize].banda[b] = t.max(0.0).sqrt();
            }
        }
        for c in &mut cuadros {
            let suma = |r: std::ops::Range<usize>| c.banda[r].iter().map(|v| v * v).sum::<f32>();
            // Por encima de unos 3000 Hz contra lo de abajo.
            let (bajo, alto) = (suma(0..17), suma(17..BANDAS));
            c.aire = ((alto / (alto + bajo + 1e-12) - 0.35) / 0.35).clamp(0.0, 1.0);
        }
        let mayor = cuadros.iter().map(Cuadro::fuerza).fold(1e-9, f32::max);
        cuadros.iter_mut().for_each(|c| c.banda.iter_mut().for_each(|v| *v /= mayor));
        let mut h = Habla { cuadros, trozos: vec![], nombre };
        h.partir(corte);
        h
    }

    /// Parte la voz en trozos; con `corte` más alto salen más. Hasta 0,6 solo corta en los silencios, cada vez más cortos:
    /// así una palabra con «t» o «p», que callan un momento, queda entera. De ahí en adelante también donde se debilita.
    pub fn partir(&mut self, corte: f32) {
        let mut e: Vec<f32> = self.cuadros.iter().map(Cuadro::fuerza).collect();
        // Cuántas veces más suave tiene que ser el hueco que lo que lo rodea.
        let fino = (corte - 0.6) / 0.4;
        let veces = if fino > 0.0 { 8.0 * (1.35f32 / 8.0).powf(fino.min(1.0)) } else { f32::MAX };
        let silencio = (((0.6 - corte).max(0.0) * 0.5 + 0.08) / PASO) as usize;
        let mut ultimo = None;
        for k in 0..e.len() {
            if e[k] > 0.02 {
                if let Some(u) = ultimo.replace(k)
                    && k - u <= silencio
                    && fino <= 0.0
                {
                    e[u..k].iter_mut().for_each(|v| *v = v.max(0.021));
                }
            }
        }
        let mut listos = vec![];
        let mut faltan = vec![];
        let mut i = 0;
        while i < e.len() {
            let fin = (i..e.len()).find(|k| (e[*k] > 0.02) != (e[i] > 0.02)).unwrap_or(e.len());
            if e[i] > 0.02 && fin - i >= 6 {
                faltan.push((i, fin));
            }
            i = fin;
        }
        faltan.reverse();
        while let Some((a, b)) = faltan.pop() {
            let mejor = if b - a < 2 * MIN_TROZO {
                None
            } else {
                let mut derecha = vec![0f32; b - a + 1];
                (a..b).rev().for_each(|k| derecha[k - a] = derecha[k - a + 1].max(e[k]));
                let mut izquierda = 0f32;
                (a..b).filter_map(|k| {
                    izquierda = izquierda.max(e[k]);
                    (k >= a + MIN_TROZO && k + MIN_TROZO <= b).then(|| (k, izquierda.min(derecha[k - a]) / e[k].max(1e-6)))
                })
                .max_by(|x, y| x.1.total_cmp(&y.1))
                .filter(|m| m.1 > veces)
            };
            match mejor {
                Some((m, _)) => faltan.extend([(m, b), (a, m)]),
                None => listos.push((a, b)),
            }
        }
        self.trozos = listos.into_iter().take(64).map(|(a, b)| self.trozo(a, b)).collect();
    }

    fn trozo(&self, a: usize, b: usize) -> Trozo {
        let e = |k: usize| self.cuadros[k].fuerza();
        let voz = |k: usize| e(k) * (1.0 - self.cuadros[k].aire);
        let mayor = (a..b).map(e).fold(0.0, f32::max);
        // Empieza justo donde suena, para que caiga a tiempo.
        let inicio = (a..b).find(|k| e(*k) > mayor * 0.12).unwrap_or(a).saturating_sub(1).max(a);
        let canta = (inicio..b).map(voz).fold(0.0, f32::max);
        let sosten = (inicio..b).rev().find(|k| voz(*k) >= canta * 0.7).unwrap_or(inicio);
        Trozo { inicio, sosten, fin: b }
    }

    /// Una voz inventada, para que suene sin cargar nada: «mi, au, ro, bo, ga, to, la, ta».
    pub fn de_fabrica() -> Self {
        type Boca = [f32; 3];
        const A: Boca = [720.0, 1250.0, 2600.0];
        const I: Boca = [290.0, 2200.0, 2950.0];
        const O: Boca = [450.0, 850.0, 2500.0];
        const U: Boca = [320.0, 700.0, 2400.0];
        const M: Boca = [250.0, 1100.0, 2200.0];
        const L: Boca = [340.0, 1200.0, 2700.0];
        // Consonante, vocal y vocal de llegada.
        const SILABAS: [(char, Boca, Boca); 8] = [('m', I, I), (' ', A, U), ('r', O, O), ('b', O, O), ('g', A, A), ('t', O, O), ('l', A, A), ('t', A, A)];
        let mut h = Habla { nombre: "Voz de fábrica".into(), ..Default::default() };
        for (c, desde, hasta) in SILABAS {
            let a = h.cuadros.len();
            const LARGO: usize = 48;
            for i in 0..LARGO {
                let t = i as f32 * PASO;
                // Lo que dura la consonante, desde qué boca se abre y con cuánta voz.
                let (dura, cierra, voz) = match c {
                    'm' => (0.055, M, 0.4),
                    'l' => (0.05, L, 0.5),
                    'r' => (0.035, [400.0, 1300.0, 1900.0], 0.3),
                    'b' => (0.02, [250.0, 700.0, 2100.0], 0.25),
                    'g' => (0.02, [280.0, 1900.0, 2300.0], 0.25),
                    't' => (0.03, [350.0, 1800.0, 2700.0], 0.0),
                    _ => (0.0, desde, 1.0),
                };
                let s = |v: f32| { let v = v.clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) };
                let abre = s((t - dura) / 0.03);
                let viaja = s((t - 0.07) / 0.09);
                let cae = 1.0 - s((i as f32 - (LARGO - 9) as f32) / 9.0);
                let fuerza = (voz + (1.0 - voz) * abre) * cae * s((t + 0.005) / 0.012);
                let mut q = Cuadro::default();
                for (b, v) in q.banda.iter_mut().enumerate() {
                    let f = centro(b);
                    for (n, nivel) in [1.0, 0.7, 0.2].into_iter().enumerate() {
                        let llega = desde[n] + (hasta[n] - desde[n]) * viaja;
                        let f0 = cierra[n] + (llega - cierra[n]) * abre;
                        *v += fuerza * nivel / (1.0 + ((f - f0) / (55.0 + f0 * 0.075)).powi(2));
                    }
                    // El golpe de aire de las consonantes.
                    let golpe = |donde: f32, ancho: f32, dura: f32| (-(f / donde).log2().powi(2) / ancho).exp() * (1.0 - t / dura).clamp(0.0, 1.0);
                    *v += match c {
                        't' => 0.9 * golpe(5200.0, 1.0, 0.045),
                        'g' => 0.5 * golpe(1900.0, 0.3, 0.03),
                        'b' => 0.5 * golpe(400.0, 1.0, 0.025),
                        _ => 0.0,
                    };
                }
                q.aire = if c == 't' { 1.0 - s((t - 0.02) / 0.025) } else { 0.0 };
                h.cuadros.push(q);
            }
            h.trozos.push(Trozo { inicio: a, sosten: a + LARGO - 11, fin: a + LARGO });
            h.cuadros.extend([Cuadro::default(); 4]);
        }
        let mayor = h.cuadros.iter().map(Cuadro::fuerza).fold(1e-9, f32::max);
        h.cuadros.iter_mut().for_each(|c| c.banda.iter_mut().for_each(|v| *v /= mayor));
        h
    }
}

#[cfg(test)]
pub mod pruebas {
    use super::*;

    /// Cuatro «sílabas»: un zumbido con dos resonancias, separado por silencios; la tercera es puro aire.
    pub fn cuatro(fs: f32) -> Vec<f32> {
        let mut x = vec![0.0; (fs * 1.6) as usize];
        let mut n = 1u32;
        for (k, f) in [(0, 500.0), (1, 1500.0), (2, 0.0), (3, 800.0f32)] {
            let a = (fs * (0.1 + 0.38 * k as f32)) as usize;
            for i in 0..(fs * 0.25) as usize {
                let t = i as f32 / fs;
                n = n.wrapping_mul(1664525).wrapping_add(1013904223);
                let ruido = n as f32 / u32::MAX as f32 * 2.0 - 1.0;
                let env = (t / 0.01).min((0.25 - t) / 0.03).clamp(0.0, 1.0);
                x[a + i] = env * if f == 0.0 { let v = ruido * 0.3; v - x[a + i - 1] * 0.8 } else { (1..60).map(|h| 120.0 * h as f32).filter(|g| *g < fs * 0.4).map(|g| (TAU * g * t).sin() * 0.3 / (1.0 + ((g - f) / 90.0).powi(2))).sum::<f32>() };
            }
        }
        x
    }

    #[test]
    fn parte_la_voz_y_reconoce_el_aire() {
        for fs in [22_050.0, 44_100.0, 48_000.0] {
            let h = Habla::analizar(&cuatro(fs), fs, 0.6, "x".into());
            assert_eq!(h.trozos.len(), 4, "{fs}: {:?}", h.trozos);
            for (k, t) in h.trozos.iter().enumerate() {
                let debe = (0.1 + 0.38 * k as f32) / PASO;
                assert!((t.inicio as f32 - debe).abs() <= 4.0 && t.inicio < t.sosten && t.sosten < t.fin, "{fs} {k}: {t:?} y no {debe}");
            }
            let q = |k: usize| h.cuadros[(h.trozos[k].inicio + h.trozos[k].fin) / 2];
            assert!(q(2).aire > 0.6 && q(0).aire < 0.1 && q(1).aire < 0.1, "{fs}: {} {}", q(2).aire, q(0).aire);
            let fuerte = |k: usize| centro((0..BANDAS).max_by(|a, b| q(k).banda[*a].total_cmp(&q(k).banda[*b])).unwrap());
            assert!((400.0..620.0).contains(&fuerte(0)) && (1250.0..1800.0).contains(&fuerte(1)), "{fs}: {} {}", fuerte(0), fuerte(1));
        }
    }

    #[test]
    fn el_corte_da_mas_o_menos_trozos() {
        // Una voz seguida que apenas se debilita a la mitad.
        let fs = 48_000.0;
        let x: Vec<f32> = (0..48_000).map(|i| i as f32 / fs).map(|t| (TAU * 220.0 * t).sin() * if (0.47..0.53).contains(&t) { 0.25 } else { 0.8 }).collect();
        let mut h = Habla::analizar(&x, fs, 0.0, "x".into());
        assert_eq!(h.trozos.len(), 1);
        h.partir(0.9);
        assert_eq!(h.trozos.len(), 2, "{:?}", h.trozos);
        // Un silencio corto, como el de la «t», no parte la palabra si no se le pide.
        let x: Vec<f32> = x.iter().enumerate().map(|(i, v)| if (0.46..0.54).contains(&(i as f32 / fs)) { 0.0 } else { *v }).collect();
        let mut h = Habla::analizar(&x, fs, 0.5, "x".into());
        assert_eq!(h.trozos.len(), 1, "{:?}", h.trozos);
        h.partir(0.7);
        assert_eq!(h.trozos.len(), 2, "{:?}", h.trozos);
    }

    #[test]
    fn la_de_fabrica_sirve() {
        let h = Habla::de_fabrica();
        assert_eq!(h.trozos.len(), 8);
        assert!(h.trozos.iter().all(|t| t.inicio < t.sosten && t.sosten < t.fin && t.fin <= h.cuadros.len()));
        assert!(h.cuadros.iter().all(|c| c.banda.iter().all(|v| (0.0..=1.0).contains(v))));
    }

    #[test]
    fn explica_los_archivos_malos() {
        let c = std::env::temp_dir().join("leito-robot-malo.wav");
        std::fs::write(&c, b"hola").unwrap();
        assert!(leer(c.to_str().unwrap()).unwrap_err().contains("no es un WAV"));
        assert!(leer("no/existe.wav").unwrap_err().contains("No se encontró"));
        let mut e = hound::WavWriter::create(&c, hound::WavSpec { channels: 2, sample_rate: 44_100, bits_per_sample: 24, sample_format: hound::SampleFormat::Int }).unwrap();
        (0..44_100).for_each(|i| (0..2).for_each(|_| e.write_sample(((i as f32 * 0.05).sin() * 4_000_000.0) as i32).unwrap()));
        e.finalize().unwrap();
        let (x, fs) = leer(c.to_str().unwrap()).unwrap();
        assert!(x.len() == 44_100 && fs == 44_100.0 && x.iter().fold(0f32, |a, v| a.max(v.abs())) > 0.45);
    }
}
