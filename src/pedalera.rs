//! Control por MIDI de la Valeton GP-150, según la «MIDI Control Information List» de su manual (firmware 1.0.5).
//! La pedalera recibe por USB en cualquier canal, si no se le cambia el ajuste.

use crate::motor::{Tablero, leer};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, mpsc};
use std::time::Duration;

pub const PATCHES: u16 = 200;

/// Los módulos de la cadena que se prenden y apagan, con su control.
pub const MODULOS: [(&str, u8); 12] =
    [("NR", 48), ("PRE", 49), ("WAH", 50), ("DST", 51), ("N→S", 52), ("AMP", 53), ("CAB", 54), ("EQ", 55), ("MOD", 56), ("DLY", 57), ("RVB", 58), ("VOL", 59)];

pub const VOLUMEN: u8 = 7;
pub const EXPRESION: u8 = 11;
pub const AFINADOR: u8 = 60;

pub fn es_gp150(nombre: &str) -> bool {
    let n = nombre.to_uppercase().replace([' ', '_'], "-");
    n.contains("GP-150") || n.contains("GP150")
}

pub fn control(cc: u8, valor: u8) -> Vec<u8> {
    vec![0xB0, cc.min(127), valor.min(127)]
}

/// De 1 a 200. El banco va en el control 0 y el número dentro del banco, en el cambio de programa.
pub fn patch(n: u16) -> [Vec<u8>; 2] {
    let n = n.clamp(1, PATCHES) - 1;
    [control(0, (n / 128) as u8), vec![0xC0, (n % 128) as u8]]
}

/// De 40 a 300 ppm, sin decimales, repartido entre los controles 73 y 74.
pub fn tempo(ppm: f32) -> [Vec<u8>; 2] {
    let v = ppm.round().clamp(40.0, 300.0) as u16;
    [control(73, (v / 128) as u8), control(74, (v % 128) as u8)]
}

/// Decide qué mandarle mientras suena la canción.
#[derive(Default)]
pub struct Seguidor {
    /// (compás desde 0, patch), en cualquier orden.
    pub cambios: Vec<(u32, u16)>,
    pub tempo: Option<f32>,
    enviado: Option<u16>,
    tempo_enviado: Option<u16>,
    sonaba: bool,
}

impl Seguidor {
    pub fn paso(&mut self, tocando: bool, compas: u32) -> Vec<Vec<u8>> {
        let mut v = vec![];
        if let Some(t) = self.tempo {
            let t = t.round() as u16;
            if self.tempo_enviado != Some(t) {
                self.tempo_enviado = Some(t);
                v.extend(tempo(t as f32));
            }
        }
        if tocando && !self.sonaba {
            // Entre una pasada y otra la persona pudo cambiarlo con el pie.
            self.enviado = None;
        }
        self.sonaba = tocando;
        if tocando
            && let Some((_, p)) = self.cambios.iter().filter(|c| c.0 <= compas).max_by_key(|c| c.0)
            && self.enviado != Some(*p)
        {
            self.enviado = Some(*p);
            v.extend(patch(*p));
        }
        v
    }
}

pub enum Pedido {
    Mensajes(Vec<Vec<u8>>),
    Cambios(Vec<(u32, u16)>),
    Tempo(Option<f32>),
}

/// La conexión vive en su propio hilo: así los cambios llegan a tiempo aunque la ventana esté minimizada.
pub struct Pedalera {
    pub nombre: String,
    pide: mpsc::Sender<Pedido>,
    pub enviados: Arc<std::sync::atomic::AtomicUsize>,
}

/// Los puertos MIDI de salida.
pub fn puertos() -> Vec<String> {
    let Ok(s) = midir::MidiOutput::new("Leito Studio") else { return vec![] };
    s.ports().iter().filter_map(|p| s.port_name(p).ok()).collect()
}

impl Pedalera {
    pub fn conectar(nombre: &str, tablero: Arc<Tablero>) -> Result<Self, String> {
        let s = midir::MidiOutput::new("Leito Studio").map_err(|e| e.to_string())?;
        let puerto = s.ports().into_iter().find(|p| s.port_name(p).is_ok_and(|n| n == nombre)).ok_or_else(|| format!("No se encontró {nombre}"))?;
        let mut c = s.connect(&puerto, "salida").map_err(|e| e.to_string())?;
        Ok(Self::con(nombre, tablero, move |m| c.send(m).is_ok()))
    }

    /// `manda` devuelve `false` cuando la pedalera se desconectó.
    pub fn con(nombre: &str, tablero: Arc<Tablero>, mut manda: impl FnMut(&[u8]) -> bool + Send + 'static) -> Self {
        let (pide, recibe) = mpsc::channel();
        let enviados = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = enviados.clone();
        std::thread::spawn(move || {
            let mut s = Seguidor::default();
            loop {
                let mut salen = vec![];
                match recibe.recv_timeout(Duration::from_millis(3)) {
                    Ok(Pedido::Mensajes(m)) => salen = m,
                    Ok(Pedido::Cambios(c)) => s.cambios = c,
                    Ok(Pedido::Tempo(t)) => s.tempo = t,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
                salen.extend(s.paso(tablero.tocando.load(Relaxed), leer(&tablero.posicion).max(0.0) as u32 / crate::modelo::COMPAS));
                for m in salen {
                    if !manda(&m) {
                        return;
                    }
                    n.fetch_add(1, Relaxed);
                }
            }
        });
        Pedalera { nombre: nombre.into(), pide, enviados }
    }

    /// `false` si ya no está conectada.
    pub fn pedir(&self, p: Pedido) -> bool {
        self.pide.send(p).is_ok()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_mensajes_son_los_del_manual() {
        assert_eq!(patch(1), [vec![0xB0, 0, 0], vec![0xC0, 0]]);
        assert_eq!(patch(128), [vec![0xB0, 0, 0], vec![0xC0, 127]]);
        assert_eq!(patch(129), [vec![0xB0, 0, 1], vec![0xC0, 0]]);
        assert_eq!(patch(200), [vec![0xB0, 0, 1], vec![0xC0, 71]]);
        assert_eq!(patch(0), patch(1));
        assert_eq!(patch(999), patch(200));
        let t = |v| tempo(v).map(|m| m[2]);
        assert_eq!([t(40.0), t(127.0), t(128.0), t(255.0), t(256.0), t(300.0)], [[0, 40], [0, 127], [1, 0], [1, 127], [2, 0], [2, 44]]);
        assert_eq!((t(10.0), t(97.6)), ([0, 40], [0, 98]));
        assert!(es_gp150("Valeton GP-150") && es_gp150("gp 150 MIDI 1") && !es_gp150("GP-100"));
    }

    #[test]
    fn los_patches_siguen_la_cancion() {
        let mut s = Seguidor { cambios: vec![(8, 130), (0, 5)], tempo: Some(98.0), ..Default::default() };
        assert_eq!(s.paso(false, 0), tempo(98.0), "parada solo manda el tempo");
        assert_eq!(s.paso(true, 0), patch(5));
        assert!(s.paso(true, 7).is_empty());
        assert_eq!(s.paso(true, 8), patch(130));
        assert!(s.paso(true, 20).is_empty());
        assert_eq!(s.paso(true, 0), patch(5), "al repetir vuelve al primero");
        s.paso(false, 0);
        assert_eq!(s.paso(true, 0), patch(5), "al volver a tocar lo manda otra vez");
        s.tempo = Some(120.0);
        assert_eq!(s.paso(true, 0), tempo(120.0));
        let mut tarde = Seguidor { cambios: vec![(4, 9)], ..Default::default() };
        assert!(tarde.paso(true, 2).is_empty(), "antes del primer cambio no toca nada");
    }

    #[test]
    fn el_hilo_manda_y_se_entera_de_la_desconexion() {
        let (e, r) = mpsc::channel();
        let p = Pedalera::con("prueba", Arc::new(Tablero::nuevo()), move |m| e.send(m.to_vec()).is_ok());
        assert!(p.pedir(Pedido::Mensajes(patch(7).to_vec())));
        let espera = Duration::from_secs(2);
        assert_eq!([r.recv_timeout(espera).unwrap(), r.recv_timeout(espera).unwrap()], patch(7));
        drop(r);
        p.pedir(Pedido::Mensajes(patch(8).to_vec()));
        std::thread::sleep(Duration::from_millis(100));
        assert!(!p.pedir(Pedido::Tempo(None)));
    }
}
