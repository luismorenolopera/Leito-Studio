//! Exportar la canción a WAV, más rápido que en tiempo real y con el mismo motor.

use crate::modelo::*;
use crate::motor::{BLOQUE, Instantanea, Motor, Orden, Tablero};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const FS: u32 = 48_000;

/// Toca la canción completa y devuelve el audio, con la cola de los efectos.
pub fn renderizar(ins: Arc<Instantanea>, avance: Option<&AtomicU32>) -> Vec<[f32; 2]> {
    let total = ins.proyecto.largo_cancion() as f32;
    let tablero = Arc::new(Tablero::nuevo());
    let mut m = Motor::nuevo(FS as f32, ins, tablero.clone(), None);
    m.sin_bucle = true;
    m.recibir(Orden::ModoCancion(true));
    m.recibir(Orden::Tocar);
    let mut audio = Vec::new();
    let mut b = [[0f32; 2]; BLOQUE];
    while !m.termino {
        m.bloque(&mut b);
        audio.extend_from_slice(&b);
        if let Some(a) = avance {
            a.store((crate::motor::leer(&tablero.posicion) / total).to_bits(), Relaxed);
        }
    }
    // La cola: hasta medio segundo de silencio o 12 segundos en total.
    let mut callado = 0;
    for _ in 0..(FS as usize * 12 / BLOQUE) {
        m.bloque(&mut b);
        audio.extend_from_slice(&b);
        let pico = b.iter().fold(0f32, |p, s| p.max(s[0].abs()).max(s[1].abs()));
        callado = if pico < 2e-4 { callado + BLOQUE } else { 0 };
        if callado > FS as usize / 2 {
            break;
        }
    }
    audio
}

/// WAV de 24 bits.
pub fn escribir_wav(ruta: &Path, audio: &[[f32; 2]]) -> Result<(), String> {
    escribir_wav_a(ruta, audio, FS)
}

pub fn escribir_wav_a(ruta: &Path, audio: &[[f32; 2]], fs: u32) -> Result<(), String> {
    let f = hound::WavSpec { channels: 2, sample_rate: fs, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(ruta, f).map_err(|e| e.to_string())?;
    for v in audio.iter().flatten() {
        w.write_sample((v.clamp(-1.0, 1.0) * 8_388_607.0) as i32).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

/// Un WAV por cada pista del mezclador que reciba canales, al lado de `ruta`.
pub fn pistas_separadas(ins: &Instantanea, ruta: &Path, avance: &AtomicU32) -> Result<usize, String> {
    let usadas: Vec<usize> = (0..PISTAS_MEZCLA).filter(|t| ins.proyecto.canales.iter().any(|c| c.pista == *t)).collect();
    let base = ruta.file_stem().map_or("cancion".into(), |s| s.to_string_lossy().to_string());
    for (i, t) in usadas.iter().enumerate() {
        let mut p = ins.proyecto.clone();
        for c in p.canales.iter_mut().filter(|c| c.pista != *t) {
            c.silencio = true;
        }
        // La pista anterior dejó los plugins con sus colas y su automatización.
        ins.plugins.values().for_each(|p| p.reiniciar());
        let audio = renderizar(Arc::new(Instantanea { proyecto: p, muestras: ins.muestras.clone(), plugins: ins.plugins.clone() }), None);
        let limpio: String = ins.proyecto.mezcla[*t].nombre.chars().map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '_' }).collect();
        escribir_wav(&ruta.with_file_name(format!("{base} - {t:02} {limpio}.wav")), &audio)?;
        avance.store(((i + 1) as f32 / usadas.len() as f32).to_bits(), Relaxed);
    }
    Ok(usadas.len())
}
