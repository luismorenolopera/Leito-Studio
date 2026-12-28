//! La voz: un pulso como el de las cuerdas vocales, que pasa por cinco resonancias. Mover las resonancias cambia la vocal.

use std::f32::consts::TAU;

/// Frecuencia, volumen en dB y ancho de cada resonancia, de «u» a «i». Son medidas típicas de una voz de tenor.
const VOCALES: [[(f32, f32, f32); 5]; 5] = [
    [(350.0, 0.0, 40.0), (600.0, -14.0, 60.0), (2700.0, -17.0, 100.0), (2900.0, -14.0, 120.0), (3300.0, -26.0, 120.0)],
    [(400.0, 0.0, 40.0), (800.0, -8.0, 80.0), (2600.0, -12.0, 100.0), (2800.0, -12.0, 120.0), (3000.0, -26.0, 120.0)],
    [(650.0, 0.0, 80.0), (1080.0, -6.0, 90.0), (2650.0, -7.0, 120.0), (2900.0, -8.0, 130.0), (3250.0, -22.0, 140.0)],
    [(400.0, 0.0, 70.0), (1700.0, -10.0, 80.0), (2600.0, -12.0, 100.0), (3200.0, -14.0, 120.0), (3580.0, -20.0, 120.0)],
    [(290.0, 0.0, 40.0), (1870.0, -11.0, 90.0), (2800.0, -14.0, 100.0), (3250.0, -18.0, 120.0), (3540.0, -28.0, 120.0)],
];

/// Lo que se puede cambiar mientras canta.
#[derive(Clone, Copy)]
pub struct Gestos {
    /// 0 es «u», 0,5 es «a» y 1 es «i».
    pub vocal: f32,
    /// Canto de garganta: baja una octava y deja silbando un armónico, que se escoge con la vocal.
    pub garganta: f32,
    /// Cuánto cambia de vocal por su cuenta en cada nota.
    pub silabas: f32,
    /// Segundos que tarda en llegar a la nota siguiente.
    pub deslizar: f32,
    /// 0,5 es normal; menos es una cabeza grande y grave.
    pub cabeza: f32,
    pub vibrato: f32,
    pub eco: f32,
}

#[derive(Clone, Copy, Default)]
struct Resonancia {
    a1: f32,
    a2: f32,
    g: f32,
    y1: f32,
    y2: f32,
}

impl Resonancia {
    fn poner(&mut self, f: f32, ancho: f32, volumen: f32, fs: f32) {
        let r = (-std::f32::consts::PI * ancho / fs).exp();
        let w = TAU * (f / fs).min(0.45);
        (self.a1, self.a2) = (2.0 * r * w.cos(), -r * r);
        // Con esto el pico vale 1 en cualquier frecuencia.
        self.g = volumen * (1.0 - r) * (1.0 - 2.0 * r * (2.0 * w).cos() + r * r).sqrt();
    }
    fn pasar(&mut self, x: f32) -> f32 {
        let y = self.g * x + self.a1 * self.y1 + self.a2 * self.y2;
        (self.y2, self.y1) = (self.y1, y);
        y
    }
}

/// Los armónicos que puede silbar. Juntos forman una escala de cinco notas, como en el canto de Mongolia.
const ARMONICOS: [f32; 6] = [6.0, 8.0, 9.0, 10.0, 12.0, 16.0];

/// Las vocales por las que pasa cuando canta por su cuenta.
const SILABAS: [f32; 8] = [0.5, 1.0, 0.27, 0.75, 0.5, 0.0, 0.62, 0.35];

pub struct Voz {
    fs: f32,
    /// Notas apretadas, la última al final, con su fuerza.
    notas: Vec<(f32, f32)>,
    fase: f32,
    /// Tono actual, en notas MIDI.
    tono: f32,
    meta: f32,
    fuerza: f32,
    volumen: f32,
    /// Segundos desde que empezó la nota.
    edad: f32,
    silaba: usize,
    vibra: f32,
    vocal: f32,
    r: [Resonancia; 5],
    silbo: Resonancia,
    armonico: f32,
    /// Los pulsos se turnan entre fuerte y suave.
    turno: bool,
    cuenta: u32,
    aire: u32,
    suave: f32,
    eco: [Vec<f32>; 2],
    en: usize,
    largos: [usize; 2],
}

impl Voz {
    pub fn nueva(fs: f32) -> Self {
        let mut v = Voz {
            fs,
            notas: Vec::with_capacity(64),
            fase: 0.0,
            tono: 50.0,
            meta: 50.0,
            fuerza: 0.0,
            volumen: 0.0,
            edad: 0.0,
            silaba: SILABAS.len() - 1,
            vibra: 0.0,
            vocal: 0.5,
            r: Default::default(),
            silbo: Default::default(),
            armonico: 8.0,
            turno: false,
            cuenta: 0,
            aire: 0x1234_5678,
            suave: 0.0,
            eco: [vec![0.0; (fs * 2.0) as usize], vec![0.0; (fs * 2.0) as usize]],
            en: 0,
            largos: [1; 2],
        };
        v.tempo(120.0);
        v
    }

    /// El eco cae a tres pasos y a cuatro, para que caiga entre los golpes.
    pub fn tempo(&mut self, ppm: f32) {
        let paso = 15.0 / ppm.clamp(40.0, 300.0) * self.fs;
        self.largos = [3.0, 4.0].map(|n| ((n * paso) as usize).clamp(1, self.eco[0].len() - 1));
    }

    pub fn callar(&mut self) {
        self.notas.clear();
        self.volumen = 0.0;
        self.r = Default::default();
        self.silbo = Default::default();
        self.eco.iter_mut().for_each(|e| e.fill(0.0));
    }

    fn empezar(&mut self, tono: f32, fuerza: f32) {
        // Si estaba callado no hay desde dónde deslizarse.
        if self.volumen < 0.01 {
            self.tono = tono;
        }
        (self.meta, self.fuerza, self.edad) = (tono, 0.35 + 0.65 * fuerza, 0.0);
        self.silaba = (self.silaba + 1) % SILABAS.len();
    }

    pub fn apretar(&mut self, tono: f32, fuerza: f32) {
        self.notas.retain(|n| n.0 != tono);
        if self.notas.len() < self.notas.capacity() {
            self.notas.push((tono, fuerza));
        }
        self.empezar(tono, fuerza);
    }

    pub fn soltar(&mut self, tono: f32) {
        let era = self.notas.last().map(|n| n.0);
        self.notas.retain(|n| n.0 != tono);
        // Al soltar la última vuelve a la que siga apretada, como en un teclado de una sola voz.
        if let Some(n) = self.notas.last().copied()
            && era == Some(tono)
        {
            self.empezar(n.0, n.1);
        }
    }

    /// Lo que se está cantando: volumen y vocal, para dibujar la boca.
    pub fn boca(&self) -> (f32, f32) {
        (self.volumen * self.fuerza, self.vocal)
    }

    /// Una muestra. `mano` es el tono que pide el panel, si lo están tocando.
    pub fn muestra(&mut self, g: &Gestos, mano: Option<f32>) -> [f32; 2] {
        let dt = 1.0 / self.fs;
        if let Some(t) = mano {
            if self.volumen < 0.01 {
                self.tono = t;
            }
            (self.meta, self.fuerza) = (t, 0.9);
        } else if let Some(n) = self.notas.last() {
            self.meta = n.0;
        }
        let canta = mano.is_some() || !self.notas.is_empty();
        self.edad += dt;
        let (meta, tarda) = if canta { (1.0, 0.018) } else { (0.0, 0.07) };
        self.volumen += (meta - self.volumen) * (1.0 - (-dt / tarda).exp());
        self.tono += (self.meta - self.tono) * (1.0 - (-dt / (g.deslizar.max(0.002) * 0.35)).exp());

        if self.cuenta == 0 {
            self.cuenta = 16;
            self.afinar(g, mano.is_some());
        }
        self.cuenta -= 1;

        let mut seca = 0.0;
        if self.volumen > 1e-4 {
            self.vibra = (self.vibra + 5.4 * dt).fract();
            // El vibrato entra cuando la nota ya lleva un rato.
            let onda = (self.vibra * TAU).sin() * g.vibrato * 0.55 * ((self.edad - 0.18) * 3.0).clamp(0.0, 1.0);
            let paso = (440.0 * 2f32.powf((self.tono + onda - 69.0) / 12.0) / self.fs).min(0.2);
            self.fase += paso;
            if self.fase >= 1.0 {
                self.fase -= 1.0;
                self.turno = !self.turno;
            }
            // Debilitar un pulso de cada dos hace sonar la octava de abajo, como las cuerdas falsas del canto de garganta.
            let turno = if self.turno { 1.0 - 0.7 * g.garganta } else { 1.0 };
            let x = self.pulso(paso) * self.volumen * self.fuerza * turno;
            if g.garganta > 0.0 {
                seca += self.silbo.pasar(x) * g.garganta;
            }
            for (i, r) in self.r.iter_mut().enumerate() {
                // Alternar el signo evita que las resonancias vecinas se anulen.
                seca += r.pasar(x) * if i % 2 == 0 { 1.0 } else { -1.0 };
            }
        }
        let n = self.eco[0].len();
        let lee = |b: &[f32], l: usize| b[(self.en + n - l) % n];
        let (l, r) = (lee(&self.eco[0], self.largos[0]), lee(&self.eco[1], self.largos[1]));
        self.eco[0][self.en] = seca + r * 0.42;
        self.eco[1][self.en] = seca * 0.6 + l * 0.42;
        self.en = (self.en + 1) % n;
        let e = g.eco * g.eco * 0.8;
        [(seca + l * e).tanh(), (seca + r * e).tanh()]
    }

    /// El aire que sueltan las cuerdas: se abren despacio y se cierran de golpe.
    fn pulso(&mut self, paso: f32) -> f32 {
        const ABIERTA: f32 = 0.62;
        let f = self.fase;
        let mut x = if f < ABIERTA { let t = f / ABIERTA; 2.0 * t - 3.0 * t * t } else { 0.0 };
        // El cierre es un salto; esto lo suaviza para que no aparezcan tonos falsos.
        let d = f - ABIERTA;
        if d.abs() < paso {
            let t = d / paso;
            x += if t < 0.0 { 0.5 * (t + 1.0) * (t + 1.0) } else { -0.5 * (1.0 - t) * (1.0 - t) };
        }
        self.aire ^= self.aire << 13;
        self.aire ^= self.aire >> 17;
        self.aire ^= self.aire << 5;
        let soplo = (self.aire as f32 / u32::MAX as f32 - 0.5) * if f < ABIERTA { 0.05 } else { 0.012 };
        self.suave += (x + soplo - self.suave) * 0.75;
        self.suave * 4.6
    }

    fn afinar(&mut self, g: &Gestos, mano: bool) {
        let dt = 16.0 / self.fs;
        let sola = {
            // Cada sílaba arranca con la boca cerrada, se abre y al final va buscando la siguiente.
            let (esta, sigue) = (SILABAS[self.silaba], SILABAS[(self.silaba + 3) % SILABAS.len()]);
            let abre = (self.edad / 0.1).clamp(0.0, 1.0);
            let deriva = ((self.edad - 0.45) / 0.9).clamp(0.0, 1.0);
            let s = |t: f32| t * t * (3.0 - 2.0 * t);
            0.08 + (esta + (sigue - esta) * s(deriva) - 0.08) * s(abre)
        };
        let meta = if mano { g.vocal } else { (g.vocal + (sola - 0.5) * g.silabas).clamp(0.0, 1.0) };
        self.vocal += (meta - self.vocal) * (1.0 - (-dt / 0.012).exp());
        // El silbo va pegado a un armónico de la nota: entre uno y otro salta, no resbala.
        let n = ARMONICOS[(self.vocal.clamp(0.0, 1.0) * 5.0).round() as usize];
        self.armonico += (n - self.armonico) * (1.0 - (-dt / 0.02).exp());
        let f0 = 440.0 * 2f32.powf((self.tono - 69.0) / 12.0);
        self.silbo.poner(f0 * self.armonico, 14.0, self.armonico * 0.2, self.fs);
        let p = self.vocal.clamp(0.0, 1.0) * 4.0;
        let (i, k) = ((p as usize).min(3), p - (p as usize).min(3) as f32);
        let escala = 2f32.powf((g.cabeza - 0.5) * 1.1);
        for (n, r) in self.r.iter_mut().enumerate() {
            let (a, b) = (VOCALES[i][n], VOCALES[i + 1][n]);
            let f = a.0 * (b.0 / a.0).powf(k) * escala;
            // En el canto de garganta la boca se cierra: quedan los graves y el silbo.
            let tapa = if n == 0 { 1.0 } else { 1.0 - 0.6 * g.garganta };
            r.poner(f, a.2 + (b.2 - a.2) * k, tapa * 10f32.powf((a.1 + (b.1 - a.1) * k) / 20.0), self.fs);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const QUIETO: Gestos = Gestos { vocal: 0.5, garganta: 0.0, silabas: 0.0, deslizar: 0.05, cabeza: 0.5, vibrato: 0.0, eco: 0.0 };

    fn cantar(v: &mut Voz, g: &Gestos, seg: f32) -> Vec<f32> {
        (0..(seg * v.fs) as usize).map(|_| v.muestra(g, None)[0]).collect()
    }
    /// Fuerza de una frecuencia.
    fn hay(x: &[f32], fs: f32, f: f32) -> f32 {
        let (mut a, mut b) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let t = TAU * f * i as f32 / fs;
            (a, b) = (a + v * t.cos(), b + v * t.sin());
        }
        (a * a + b * b).sqrt() / x.len() as f32
    }

    #[test]
    fn afina_y_se_calla() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            for tono in [38.0f32, 50.0, 62.0, 74.0] {
                let mut v = Voz::nueva(fs);
                v.apretar(tono, 1.0);
                cantar(&mut v, &QUIETO, 0.3);
                let x = cantar(&mut v, &QUIETO, 0.4);
                let f = 440.0 * 2f32.powf((tono - 69.0) / 12.0);
                // El segundo armónico está en su sitio y no a medio semitono.
                let (bien, mal) = (hay(&x, fs, f * 2.0), hay(&x, fs, f * 2.0 * 1.029));
                assert!(bien > mal * 6.0, "{fs} {tono}: {bien} {mal}");
                let pico = x.iter().fold(0f32, |p, v| p.max(v.abs()));
                assert!((0.15..0.98).contains(&pico), "{fs} {tono}: pico {pico}");
                v.soltar(tono);
                cantar(&mut v, &QUIETO, 0.8);
                assert!(cantar(&mut v, &QUIETO, 0.1).iter().all(|v| v.abs() < 1e-3));
            }
        }
    }

    #[test]
    fn cada_vocal_suena_distinta() {
        // Con «i» hay mucho más cerca de 1870 Hz que con «u», y con «a» más cerca de 1080.
        let banda = |vocal: f32, f: f32| {
            let mut v = Voz::nueva(48_000.0);
            v.apretar(45.0, 1.0);
            let g = Gestos { vocal, ..QUIETO };
            cantar(&mut v, &g, 0.3);
            let x = cantar(&mut v, &g, 0.3);
            (-2..=2).map(|k| hay(&x, 48_000.0, ((f / 110.0).round() + k as f32) * 110.0)).fold(0.0, f32::max)
        };
        assert!(banda(1.0, 1870.0) > banda(0.0, 1870.0) * 4.0);
        assert!(banda(0.5, 1080.0) > banda(1.0, 1080.0) * 3.0);
    }

    #[test]
    fn la_garganta_baja_una_octava_y_silba() {
        let canta = |garganta: f32, vocal: f32| {
            let mut v = Voz::nueva(48_000.0);
            v.apretar(45.0, 1.0);
            let g = Gestos { vocal, garganta, ..QUIETO };
            cantar(&mut v, &g, 0.4);
            let x = cantar(&mut v, &g, 0.5);
            assert!(x.iter().all(|v| v.abs() < 0.98));
            x
        };
        let (normal, honda) = (canta(0.0, 0.4), canta(1.0, 0.4));
        // Nota de 110 Hz: aparece la octava de abajo.
        assert!(hay(&honda, 48_000.0, 55.0) > hay(&normal, 48_000.0, 55.0) * 10.0);
        // Con esta vocal silba el armónico 9, y por encima de sus vecinos.
        let h = |x: &[f32], n: f32| hay(x, 48_000.0, 110.0 * n);
        assert!(h(&honda, 9.0) > h(&honda, 8.0) * 3.0 && h(&honda, 9.0) > h(&honda, 10.0) * 3.0, "{} {} {}", h(&honda, 8.0), h(&honda, 9.0), h(&honda, 10.0));
        let otra = canta(1.0, 0.8);
        assert!(h(&otra, 12.0) > h(&otra, 9.0) * 3.0);
    }

    #[test]
    fn es_de_una_voz_y_vuelve_a_la_anterior() {
        let mut v = Voz::nueva(48_000.0);
        v.apretar(50.0, 1.0);
        v.apretar(57.0, 1.0);
        cantar(&mut v, &QUIETO, 0.3);
        assert!((v.tono - 57.0).abs() < 0.05);
        v.soltar(57.0);
        cantar(&mut v, &QUIETO, 0.3);
        assert!((v.tono - 50.0).abs() < 0.05);
        assert_eq!(v.muestra(&QUIETO, Some(60.0)).len(), 2);
        cantar(&mut v, &QUIETO, 0.1);
        assert!(v.boca().0 > 0.5);
    }

    #[test]
    fn los_extremos_no_la_danan() {
        let mut v = Voz::nueva(48_000.0);
        for (i, t) in [0.0, 127.0, 60.0, 20.0, 100.0].into_iter().enumerate() {
            v.apretar(t, 1.0);
            let k = (i % 2) as f32;
            let g = Gestos { vocal: k, garganta: k, silabas: 1.0, deslizar: k, cabeza: 1.0 - k, vibrato: 1.0, eco: 1.0 };
            assert!(cantar(&mut v, &g, 0.4).iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        }
    }
}
