//! La tarjeta de sonido: abre la salida y le pide bloques al motor.

use super::*;
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::mpsc::{Receiver, sync_channel};

/// Lo último que falló en la salida, para poder contarlo.
pub static ULTIMO_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Cortes de la salida desde que abrió el programa.
pub static CORTES: AtomicU32 = AtomicU32::new(0);

pub struct Audio {
    _flujo: cpal::Stream,
    pub ordenes: SyncSender<Orden>,
    basura: Receiver<Basura>,
    pub fs: f32,
    pub equipo: String,
    pub canales: usize,
}

impl Audio {
    /// Sin `id` usa la salida predeterminada del sistema.
    pub fn abrir(id: Option<&str>, ins: Arc<Instantanea>, tablero: Arc<Tablero>) -> Result<Self, String> {
        let equipo = crate::grabacion::buscar(false, id)?;
        let config = crate::grabacion::configurar(&equipo, false)?;
        let fs = config.sample_rate() as f32;
        let (ordenes, recibe) = sync_channel(1024);
        let (bota, basura) = sync_channel(1024);
        let motor = Motor::nuevo(fs, ins, tablero.clone(), Some(bota));
        let canales = config.channels() as usize;
        let formato = config.sample_format();
        let tamano = crate::grabacion::bloque(&config, 0);
        let config = cpal::StreamConfig { buffer_size: tamano, ..config.into() };
        let flujo = match formato {
            SampleFormat::F32 => crear::<f32>(&equipo, config, motor, recibe, tablero),
            SampleFormat::I16 => crear::<i16>(&equipo, config, motor, recibe, tablero),
            SampleFormat::I24 => crear::<cpal::I24>(&equipo, config, motor, recibe, tablero),
            SampleFormat::I32 => crear::<i32>(&equipo, config, motor, recibe, tablero),
            SampleFormat::U16 => crear::<u16>(&equipo, config, motor, recibe, tablero),
            f => Err(format!("Formato de audio no admitido: {f}")),
        }?;
        flujo.play().map_err(|e| e.to_string())?;
        let nombre = equipo.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Salida predeterminada".into());
        Ok(Audio { _flujo: flujo, ordenes, basura, fs, equipo: nombre, canales })
    }

    /// Libera lo que el hilo de audio dejó de usar. Lo llama la interfaz en cada cuadro.
    pub fn limpiar(&self) {
        while self.basura.try_recv().is_ok() {}
    }
}

/// Lo que va en cada salida: la mezcla por las dos primeras y la guitarra seca por la 3 y la 4.
fn repartir(canales: usize, c: usize, mezcla: [f32; 2], seca: [f32; 2]) -> f32 {
    match (canales, c) {
        (1, _) => (mezcla[0] + mezcla[1]) * 0.5,
        (_, 0 | 1) => mezcla[c],
        (4.., 2 | 3) => seca[c - 2],
        _ => 0.0,
    }
}

/// La muestra que sigue, a la frecuencia del equipo.
fn avanzar(m: &Muestra, pos: &mut f64, fs: f32) -> [f32; 2] {
    let i = *pos as usize;
    let k = (*pos - i as f64) as f32;
    *pos += m.fs as f64 / fs as f64;
    let en = |i: usize| m.datos.get(i).copied().unwrap_or([0.0; 2]);
    let (a, b) = (en(i), en(i + 1));
    [0, 1].map(|c| a[c] + (b[c] - a[c]) * k)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_seca_solo_va_a_la_pedalera() {
        let todo = |n| (0..n).map(|c| repartir(n, c, [0.1, 0.2], [0.3, 0.4])).collect::<Vec<_>>();
        assert_eq!(todo(4), [0.1, 0.2, 0.3, 0.4]);
        assert_eq!(todo(2), [0.1, 0.2]);
        assert_eq!(todo(6), [0.1, 0.2, 0.3, 0.4, 0.0, 0.0]);
        assert!((todo(1)[0] - 0.15).abs() < 1e-6);
        let m = Muestra::nueva(24_000.0, vec![[0.0, 0.0], [1.0, -1.0], [2.0, -2.0]]);
        let mut p = 0.0;
        assert_eq!([0; 6].map(|_| avanzar(&m, &mut p, 48_000.0)[0]), [0.0, 0.5, 1.0, 1.5, 2.0, 1.0]);
    }
}

fn crear<T: SizedSample + FromSample<f32>>(
    equipo: &cpal::Device,
    config: cpal::StreamConfig,
    mut motor: Motor,
    ordenes: Receiver<Orden>,
    tablero: Arc<Tablero>,
) -> Result<cpal::Stream, String> {
    let canales = config.channels as usize;
    let fs = motor.fs;
    let mut bloque = [[0f32; 2]; BLOQUE];
    let mut reamp: Option<(Arc<Muestra>, f64)> = None;
    equipo
        .build_output_stream(
            config,
            move |datos: &mut [T], info: &cpal::OutputCallbackInfo| {
                let inicio = std::time::Instant::now();
                tablero.ocupado.store(true, Relaxed);
                let sonaba = motor.tocando;
                let mut empieza = false;
                while let Ok(o) = ordenes.try_recv() {
                    if let Orden::Reamplificar(m) = o {
                        empieza = true;
                        if let Some((v, _)) = reamp.replace((m, 0.0)) {
                            motor.botar(Basura::Muestra(v));
                        }
                    } else {
                        motor.recibir(o);
                    }
                }
                if empieza || (motor.tocando && !sonaba) {
                    // Lo que se escribe ahora se oye cuando el equipo termine lo que ya tiene en cola.
                    let t = info.timestamp();
                    let falta = t.playback.saturating_duration_since(t.callback).min(std::time::Duration::from_secs(1));
                    tablero.inicio.store(crate::grabacion::reloj() + falta.as_nanos() as u64, Relaxed);
                }
                let cuadros = datos.len() / canales;
                for trozo in datos.chunks_mut(BLOQUE * canales) {
                    let n = trozo.len() / canales;
                    motor.bloque(&mut bloque[..n]);
                    for (cuadro, s) in trozo.chunks_mut(canales).zip(&bloque) {
                        let seca = reamp.as_mut().map_or([0.0; 2], |(m, pos)| avanzar(m, pos, fs));
                        for (c, d) in cuadro.iter_mut().enumerate() {
                            *d = T::from_sample(repartir(canales, c, *s, seca).clamp(-1.0, 1.0));
                        }
                    }
                }
                if let Some((m, pos)) = &reamp {
                    let v = (*pos / m.datos.len() as f64) as f32;
                    tablero.reamplificado.store(v.to_bits(), Relaxed);
                    if v >= 1.0
                        && let Some((m, _)) = reamp.take()
                    {
                        motor.botar(Basura::Muestra(m));
                    }
                }
                let carga = inicio.elapsed().as_secs_f32() / (cuadros.max(1) as f32 / fs);
                let previa = leer(&tablero.carga);
                tablero.carga.store((previa + (carga - previa) * 0.05).to_bits(), Relaxed);
                tablero.latidos.fetch_add(1, Relaxed);
                tablero.ocupado.store(false, Relaxed);
            },
            |e| {
                if e.kind() == cpal::ErrorKind::Xrun {
                    // Pueden ser decenas por segundo: con el primero basta en la terminal.
                    if CORTES.fetch_add(1, Relaxed) > 0 {
                        return;
                    }
                }
                eprintln!("Audio: {e}");
                *ULTIMO_ERROR.lock().unwrap() = Some(e.to_string());
            },
            crate::grabacion::LIMITE,
        )
        .map_err(|e| e.to_string())
}
