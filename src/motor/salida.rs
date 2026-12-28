//! La tarjeta de sonido: abre la salida y le pide bloques al motor.

use super::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::mpsc::{Receiver, sync_channel};

pub struct Audio {
    _flujo: cpal::Stream,
    pub ordenes: SyncSender<Orden>,
    basura: Receiver<Basura>,
    pub fs: f32,
    pub equipo: String,
}

impl Audio {
    pub fn abrir(ins: Arc<Instantanea>, tablero: Arc<Tablero>) -> Result<Self, String> {
        let equipo = cpal::default_host().default_output_device().ok_or("No hay salida de audio")?;
        let config = equipo.default_output_config().map_err(|e| e.to_string())?;
        let fs = config.sample_rate() as f32;
        let (ordenes, recibe) = sync_channel(1024);
        let (bota, basura) = sync_channel(1024);
        let motor = Motor::nuevo(fs, ins, tablero.clone(), Some(bota));
        let formato = config.sample_format();
        let config: cpal::StreamConfig = config.into();
        let flujo = match formato {
            SampleFormat::F32 => crear::<f32>(&equipo, config, motor, recibe, tablero),
            SampleFormat::I16 => crear::<i16>(&equipo, config, motor, recibe, tablero),
            SampleFormat::I32 => crear::<i32>(&equipo, config, motor, recibe, tablero),
            SampleFormat::U16 => crear::<u16>(&equipo, config, motor, recibe, tablero),
            f => Err(format!("Formato de audio no admitido: {f}")),
        }?;
        flujo.play().map_err(|e| e.to_string())?;
        let nombre = equipo.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Salida predeterminada".into());
        Ok(Audio { _flujo: flujo, ordenes, basura, fs, equipo: nombre })
    }

    /// Libera lo que el hilo de audio dejó de usar. Lo llama la interfaz en cada cuadro.
    pub fn limpiar(&self) {
        while self.basura.try_recv().is_ok() {}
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
    equipo
        .build_output_stream(
            config,
            move |datos: &mut [T], _: &cpal::OutputCallbackInfo| {
                let inicio = std::time::Instant::now();
                while let Ok(o) = ordenes.try_recv() {
                    motor.recibir(o);
                }
                let cuadros = datos.len() / canales;
                for trozo in datos.chunks_mut(BLOQUE * canales) {
                    let n = trozo.len() / canales;
                    motor.bloque(&mut bloque[..n]);
                    for (cuadro, s) in trozo.chunks_mut(canales).zip(&bloque) {
                        for (c, d) in cuadro.iter_mut().enumerate() {
                            let v = match (canales, c) {
                                (1, _) => (s[0] + s[1]) * 0.5,
                                (_, 0 | 1) => s[c],
                                _ => 0.0,
                            };
                            *d = T::from_sample(v.clamp(-1.0, 1.0));
                        }
                    }
                }
                let carga = inicio.elapsed().as_secs_f32() / (cuadros.max(1) as f32 / fs);
                let previa = leer(&tablero.carga);
                tablero.carga.store((previa + (carga - previa) * 0.05).to_bits(), Relaxed);
            },
            |e| eprintln!("Audio: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}
