//! El robot: un zumbido afinado en las notas, al que se le pone la forma de la voz banda por banda.

use crate::habla::{BANDAS, Cuadro, Filtro, Habla, PASO, centro};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Ajustes {
    /// 0 dice la siguiente palabra en cada nota; si no, siempre esa.
    pub palabra: usize,
    /// Qué tan rápido habla. 1 es como se grabó.
    pub velocidad: f32,
    /// Bandas que se corre la voz: hacia arriba suena a cabeza pequeña.
    pub cabeza: f32,
    /// Segundos que tarda en llegar a la nota.
    pub deslizar: f32,
    pub grosor: f32,
    pub aire: f32,
    pub brillo: f32,
}

#[derive(Clone, Copy)]
struct Nota {
    meta: f32,
    tono: f32,
    fuerza: f32,
    fase: [f32; 3],
    volumen: f32,
    apretada: bool,
}

pub struct Robot {
    fs: f32,
    pub habla: Arc<Habla>,
    notas: Vec<Nota>,
    /// Trozo que dice y por dónde va, en cuadros.
    trozo: Option<usize>,
    lugar: f32,
    siguiente: usize,
    /// Muestras desde la última nota: las que entran juntas dicen la misma palabra.
    edad: u32,
    suelta: f32,
    ultimo: f32,
    /// Se está oyendo un trozo desde la ventana.
    probando: bool,
    cuadro: Cuadro,
    nivel: [f32; BANDAS],
    filtros: [[Filtro; 2]; BANDAS],
    peso: [f32; BANDAS],
    ruido: u32,
    rosa: [f32; 3],
    cuenta: u32,
}

const PROBAR: f32 = 48.0;

impl Robot {
    pub fn nuevo(fs: f32, habla: Arc<Habla>) -> Self {
        Robot {
            fs,
            habla,
            notas: Vec::with_capacity(16),
            trozo: None,
            lugar: 0.0,
            siguiente: 0,
            edad: u32::MAX,
            suelta: 0.0,
            ultimo: 60.0,
            probando: false,
            cuadro: Cuadro::default(),
            nivel: [0.0; BANDAS],
            filtros: std::array::from_fn(|b| [Filtro::banda(b, fs); 2]),
            peso: [0.0; BANDAS],
            ruido: 0x2545_f491,
            rosa: [0.0; 3],
            cuenta: 0,
        }
    }

    /// Cambia la voz y devuelve la anterior, para soltarla fuera del hilo del sonido.
    pub fn cambiar_habla(&mut self, h: Arc<Habla>) -> Arc<Habla> {
        self.trozo = None;
        self.siguiente = 0;
        std::mem::replace(&mut self.habla, h)
    }

    pub fn callar(&mut self) {
        self.notas.clear();
        self.trozo = None;
        self.nivel = [0.0; BANDAS];
        self.filtros = std::array::from_fn(|b| [Filtro::banda(b, self.fs); 2]);
        self.siguiente = 0;
    }

    /// Al empezar o saltar en la canción vuelve a la primera palabra.
    pub fn desde_el_principio(&mut self) {
        self.siguiente = 0;
    }

    fn decir(&mut self, k: usize) {
        self.trozo = self.habla.trozos.get(k).map(|t| {
            self.lugar = t.inicio as f32;
            k
        });
        self.edad = 0;
    }

    pub fn apretar(&mut self, tono: f32, fuerza: f32, palabra: usize, desliza: bool) {
        let n = self.habla.trozos.len();
        if n == 0 {
            return;
        }
        let junto = (self.edad as f32) < self.fs * 0.03 && self.notas.iter().any(|x| x.apretada);
        if !junto {
            // Lo que venía sonando se corta: empieza otra palabra.
            let k = if palabra > 0 { (palabra - 1) % n } else { self.siguiente % n };
            self.siguiente = (self.siguiente + 1) % n;
            self.decir(k);
        }
        self.notas.retain(|x| x.meta != tono);
        if self.notas.len() == self.notas.capacity() {
            self.notas.remove(0);
        }
        let desde = if desliza { self.ultimo } else { tono };
        self.notas.push(Nota { meta: tono, tono: desde, fuerza: 0.3 + 0.7 * fuerza, fase: [0.0, 0.33, 0.67], volumen: 0.0, apretada: true });
        self.ultimo = tono;
        self.probando = false;
    }

    pub fn soltar(&mut self, tono: f32) {
        self.notas.iter_mut().filter(|n| n.meta == tono).for_each(|n| n.apretada = false);
    }

    /// Dice un trozo una vez, para oírlo desde la ventana.
    pub fn probar(&mut self, k: usize) {
        self.notas.clear();
        self.notas.push(Nota { meta: PROBAR, tono: PROBAR, fuerza: 0.9, fase: [0.0, 0.33, 0.67], volumen: 0.0, apretada: true });
        self.probando = true;
        self.decir(k);
    }

    /// Lo que se oye en cada banda y qué trozo dice, para dibujarlo.
    pub fn cara(&self) -> (&[f32; BANDAS], Option<usize>) {
        (&self.nivel, self.trozo.filter(|_| !self.notas.is_empty()))
    }

    fn azar(&mut self) -> f32 {
        self.ruido ^= self.ruido << 13;
        self.ruido ^= self.ruido >> 17;
        self.ruido ^= self.ruido << 5;
        self.ruido as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// Cada 16 muestras: avanza la palabra y calcula la fuerza de cada banda.
    fn avanzar(&mut self, a: &Ajustes) {
        let dt = 16.0 / self.fs;
        self.edad = self.edad.saturating_add(16);
        let k = 1.0 - (-dt / (a.deslizar.max(0.0005) * 0.35)).exp();
        self.notas.iter_mut().for_each(|n| n.tono += (n.meta - n.tono) * k);
        let apretada = self.notas.iter().any(|n| n.apretada);
        self.suelta = if apretada { 0.0 } else { self.suelta + dt };
        let mut meta = Cuadro::default();
        let mut acabo = true;
        if let Some(t) = self.trozo.and_then(|k| self.habla.trozos.get(k)) {
            let paso = dt / PASO * a.velocidad;
            self.lugar += paso;
            if self.probando && self.lugar >= t.sosten as f32 {
                self.notas.iter_mut().for_each(|n| n.apretada = false);
            } else if apretada {
                self.lugar = self.lugar.min(t.sosten as f32);
            } else if self.lugar < t.sosten as f32 && self.suelta <= dt {
                // Si la sueltan antes, salta al final de la palabra.
                self.lugar = t.sosten as f32;
            }
            acabo = self.lugar >= (t.fin - 1) as f32 || self.suelta > 0.14;
            let (i, k) = (self.lugar as usize, self.lugar.fract());
            let (x, y) = (&self.habla.cuadros[i.min(t.fin - 1)], &self.habla.cuadros[(i + 1).min(t.fin - 1)]);
            // Las palabras suaves se acercan a las fuertes.
            let mayor = self.habla.cuadros[t.inicio..=t.sosten].iter().step_by(4).map(Cuadro::fuerza).fold(1e-3, f32::max);
            let g = mayor.powf(-0.6);
            for (m, (p, q)) in meta.banda.iter_mut().zip(x.banda.iter().zip(&y.banda)) {
                *m = (p + (q - p) * k) * g;
            }
            meta.aire = x.aire + (y.aire - x.aire) * k;
        }
        // Al soltar la última nota se alcanza a oír el final de la palabra; si sigue otra, se va enseguida.
        let baja = 1.0 - (-dt / 0.012).exp();
        let sube = 1.0 - (-dt / 0.0025).exp();
        for n in &mut self.notas {
            if n.apretada || (!apretada && !acabo) { n.volumen += (1.0 - n.volumen) * sube } else { n.volumen -= n.volumen * baja }
        }
        self.notas.retain(|n| n.apretada || n.volumen > 1e-3);
        let grave = self.notas.iter().map(|n| n.tono).fold(127.0, f32::min);
        let f0 = hz(grave);
        let s = 1.0 - (-dt / 0.004).exp();
        self.cuadro.aire += (meta.aire - self.cuadro.aire) * s;
        for b in 0..BANDAS {
            let de = b as f32 - a.cabeza;
            let v = if de < 0.0 || de > (BANDAS - 1) as f32 { 0.0 } else { let i = (de as usize).min(BANDAS - 2); meta.banda[i] + (meta.banda[i + 1] - meta.banda[i]) * (de - i as f32) };
            self.cuadro.banda[b] += (v - self.cuadro.banda[b]) * s;
            // Una sierra se debilita hacia arriba; esto la empareja, y el brillo inclina el resultado.
            let f = centro(b);
            self.peso[b] = self.cuadro.banda[b] * (f / f0).max(0.3).sqrt() * (f / 900.0).powf((a.brillo - 0.35) * 0.9);
        }
    }

    pub fn muestra(&mut self, a: &Ajustes) -> [f32; 2] {
        if self.cuenta == 0 {
            self.cuenta = 16;
            self.avanzar(a);
        }
        self.cuenta -= 1;
        if self.notas.is_empty() && self.nivel.iter().all(|v| *v < 1e-5) {
            return [0.0; 2];
        }
        let w = self.azar();
        // Ruido rosado: la misma fuerza en cada octava.
        self.rosa[0] = 0.99765 * self.rosa[0] + w * 0.0990460;
        self.rosa[1] = 0.96300 * self.rosa[1] + w * 0.2965164;
        self.rosa[2] = 0.57000 * self.rosa[2] + w * 1.0526913;
        let rosa = (self.rosa.iter().sum::<f32>() + w * 0.1848) * 0.22;
        let mut x = 0.0;
        let mut mayor = 0f32;
        let cuantas = (self.notas.iter().filter(|n| n.volumen > 0.05).count().max(1) as f32).sqrt();
        for n in &mut self.notas {
            let f = hz(n.tono) / self.fs;
            let abre = 1.0 + a.grosor * 0.011;
            let mut s = 0.0;
            for (k, (fase, m)) in n.fase.iter_mut().zip([1.0, abre, 1.0 / abre]).enumerate() {
                let p = (f * m).min(0.4);
                *fase = (*fase + p).fract();
                s += sierra(*fase, p) * if k == 0 { 1.0 - 0.4 * a.grosor } else { 0.75 * a.grosor };
            }
            x += s * n.volumen * n.fuerza;
            mayor = mayor.max(n.volumen * n.fuerza);
        }
        let aire = self.cuadro.aire * a.aire.min(0.5) * 2.0;
        let soplo = aire * (0.5 + a.aire) + 0.03 * a.aire;
        let x = x / cuantas * (1.0 - aire * 0.9) + rosa * soplo * mayor;
        let (mut l, mut r) = (0.0, 0.0);
        for b in 0..BANDAS {
            let [f, g] = &mut self.filtros[b];
            let y = g.pasar(f.pasar(x)) * self.peso[b];
            self.nivel[b] += (y.abs() - self.nivel[b]) * 0.002;
            // Los graves quedan en el centro; arriba, las bandas se turnan los lados.
            let lado = if b < 6 { 0.0 } else if b % 2 == 0 { 0.35 } else { -0.35 };
            // Alternar el signo evita que las bandas vecinas se anulen.
            let y = if b % 2 == 0 { y } else { -y };
            l += y * (1.0 - lado);
            r += y * (1.0 + lado);
        }
        [l, r].map(|v| (v * 1.9).tanh())
    }
}

fn hz(tono: f32) -> f32 {
    440.0 * 2f32.powf((tono - 69.0) / 12.0)
}

/// Diente de sierra con el salto suavizado, para que no aparezcan tonos falsos.
fn sierra(f: f32, p: f32) -> f32 {
    let mut x = 2.0 * f - 1.0;
    if f < p {
        let t = f / p;
        x -= t + t - t * t - 1.0;
    } else if f > 1.0 - p {
        let t = (f - 1.0) / p;
        x -= t * t + t + t + 1.0;
    }
    x
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::f32::consts::TAU;

    const A: Ajustes = Ajustes { palabra: 0, velocidad: 1.0, cabeza: 0.0, deslizar: 0.0, grosor: 0.0, aire: 0.5, brillo: 0.35 };

    fn nuevo(fs: f32) -> Robot {
        Robot::nuevo(fs, Arc::new(Habla::de_fabrica()))
    }
    fn oir(r: &mut Robot, a: &Ajustes, seg: f32) -> Vec<f32> {
        (0..(seg * r.fs) as usize).map(|_| r.muestra(a)).map(|v| (v[0] + v[1]) * 0.5).collect()
    }
    fn hay(x: &[f32], fs: f32, f: f32) -> f32 {
        let (a, b) = x.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, v)| { let t = (TAU as f64 * f as f64 * i as f64 / fs as f64) as f32; (a + v * t.cos(), b + v * t.sin()) });
        (a * a + b * b).sqrt() / x.len() as f32
    }
    fn pico(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |p, v| p.max(v.abs()))
    }

    #[test]
    fn afina_sostiene_y_se_calla() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            for tono in [40.0, 52.0, 64.0, 76.0] {
                let mut r = nuevo(fs);
                r.apretar(tono, 1.0, 0, false);
                oir(&mut r, &A, 0.4);
                // Mucho después de lo que dura la sílaba, la vocal sigue.
                let x = oir(&mut r, &A, 0.6);
                let h = if tono < 60.0 { 2.0 } else { 1.0 };
                let (bien, mal) = (hay(&x, fs, hz(tono) * h), hay(&x, fs, hz(tono) * h * 1.03));
                assert!(bien > mal * 8.0, "{fs} {tono}: {bien} {mal}");
                assert!((0.12..0.99).contains(&pico(&x)), "{fs} {tono}: {}", pico(&x));
                r.soltar(tono);
                oir(&mut r, &A, 0.5);
                assert!(pico(&oir(&mut r, &A, 0.1)) < 1e-3);
            }
        }
    }

    #[test]
    fn cada_nota_dice_la_siguiente_y_un_acorde_la_misma() {
        let mut r = nuevo(48_000.0);
        let mut dichas = vec![];
        for i in 0..10 {
            let t = 50.0 + i as f32;
            [0.0, 4.0, 7.0].iter().for_each(|d| r.apretar(t + d, 0.8, 0, false));
            oir(&mut r, &A, 0.1);
            dichas.push(r.cara().1.unwrap());
            [0.0, 4.0, 7.0].iter().for_each(|d| r.soltar(t + d));
            oir(&mut r, &A, 0.02);
        }
        assert_eq!(dichas, [0, 1, 2, 3, 4, 5, 6, 7, 0, 1]);
        r.desde_el_principio();
        r.apretar(60.0, 1.0, 0, false);
        assert_eq!(r.cara().1, Some(0));
        oir(&mut r, &A, 0.1);
        r.apretar(61.0, 1.0, 6, false);
        assert_eq!(r.cara().1, Some(5));
    }

    #[test]
    fn las_palabras_suenan_distinto() {
        // La «i» de la primera tiene su segunda resonancia mucho más arriba que la «o» de la tercera.
        let canta = |palabra: usize, cabeza: f32| {
            let mut r = nuevo(48_000.0);
            let a = Ajustes { palabra, cabeza, ..A };
            r.apretar(45.0, 1.0, palabra, false);
            oir(&mut r, &a, 0.35);
            oir(&mut r, &a, 0.4)
        };
        let banda = |x: &[f32], f: f32| (-3..=3).map(|k| hay(x, 48_000.0, ((f / 110.0).round() + k as f32) * 110.0)).fold(0.0, f32::max);
        let (mi, ro) = (canta(1, 0.0), canta(3, 0.0));
        assert!(banda(&mi, 2200.0) > banda(&ro, 2200.0) * 2.5, "{} {}", banda(&mi, 2200.0), banda(&ro, 2200.0));
        assert!(banda(&ro, 850.0) > banda(&mi, 850.0) * 2.5);
        // Con la cabeza más pequeña todo sube.
        assert!(banda(&canta(3, 4.0), 1700.0) > banda(&ro, 1700.0) * 2.0);
    }

    #[test]
    fn una_voz_grabada_se_afina_a_la_nota() {
        let h = Habla::analizar(&crate::habla::pruebas::cuatro(44_100.0), 44_100.0, 0.6, "x".into());
        let mut r = Robot::nuevo(48_000.0, Arc::new(h));
        r.apretar(57.0, 1.0, 1, false);
        oir(&mut r, &A, 0.3);
        let x = oir(&mut r, &A, 0.5);
        // Se grabó con la voz en 120 Hz y ahora canta en 220.
        assert!(hay(&x, 48_000.0, 440.0) > hay(&x, 48_000.0, 480.0) * 20.0);
        // La que es puro aire no tiene nota.
        r.soltar(57.0);
        oir(&mut r, &A, 0.4);
        r.apretar(57.0, 1.0, 3, false);
        oir(&mut r, &A, 0.1);
        let x = oir(&mut r, &A, 0.1);
        assert!(pico(&x) > 0.02);
    }

    #[test]
    fn oir_un_trozo_termina_solo_y_los_extremos_no_lo_danan() {
        let mut r = nuevo(48_000.0);
        r.probar(3);
        assert!(pico(&oir(&mut r, &A, 0.2)) > 0.1);
        oir(&mut r, &A, 0.6);
        assert!(pico(&oir(&mut r, &A, 0.1)) < 1e-3);
        for k in [0.0f32, 1.0] {
            let a = Ajustes { palabra: 0, velocidad: 0.5 + 1.5 * k, cabeza: 12.0 * k - 6.0, deslizar: k, grosor: k, aire: k, brillo: k };
            for t in 0..40 {
                r.apretar((t * 37 % 128) as f32, 1.0, 0, k > 0.0);
                assert!(oir(&mut r, &a, 0.05).iter().all(|v| v.is_finite() && v.abs() <= 1.0));
            }
        }
        // Sin trozos no hace nada.
        let mut r = Robot::nuevo(48_000.0, Arc::new(Habla::default()));
        r.apretar(60.0, 1.0, 0, false);
        r.probar(0);
        oir(&mut r, &A, 0.2);
    }
}
