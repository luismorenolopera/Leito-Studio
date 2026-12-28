//! Carga de archivos WAV y su dibujo resumido.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

pub struct Muestra {
    pub fs: f32,
    pub datos: Vec<[f32; 2]>,
    /// (mínimo, máximo) de 512 tramos, para dibujar la onda.
    pub resumen: Vec<(f32, f32)>,
}

impl Muestra {
    pub fn nueva(fs: f32, datos: Vec<[f32; 2]>) -> Self {
        let tramo = datos.len().div_ceil(512).max(1);
        let resumen = datos
            .chunks(tramo)
            .map(|c| c.iter().fold((0f32, 0f32), |(a, b), s| (a.min(s[0].min(s[1])), b.max(s[0].max(s[1])))))
            .collect();
        Muestra { fs, datos, resumen }
    }

    pub fn segundos(&self) -> f32 {
        self.datos.len() as f32 / self.fs
    }

    pub fn leer(ruta: &Path) -> Result<Self, String> {
        let mut r = hound::WavReader::open(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
        let f = r.spec();
        let crudo: Vec<f32> = match f.sample_format {
            hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>(),
            hound::SampleFormat::Int => {
                let k = 1.0 / (1i64 << (f.bits_per_sample - 1)) as f32;
                r.samples::<i32>().map(|s| s.map(|v| v as f32 * k)).collect()
            }
        }
        .map_err(|e| format!("{}: {e}", ruta.display()))?;
        let datos: Vec<[f32; 2]> = crudo
            .chunks_exact(f.channels.max(1) as usize)
            .map(|c| [c[0], *c.get(1).unwrap_or(&c[0])].map(|v| if v.is_finite() { v } else { 0.0 }))
            .collect();
        if datos.is_empty() {
            return Err(format!("{} no tiene audio", ruta.display()));
        }
        Ok(Muestra::nueva(f.sample_rate as f32, datos))
    }
}

/// Muestras ya leídas, por ruta. Los errores también se recuerdan, para no reintentar siempre.
#[derive(Default)]
pub struct Banco {
    leidas: HashMap<String, Result<Arc<Muestra>, String>>,
}

impl Banco {
    pub fn pedir(&mut self, ruta: &str) -> Result<Arc<Muestra>, String> {
        self.leidas.entry(ruta.to_string()).or_insert_with(|| Muestra::leer(Path::new(ruta)).map(Arc::new)).clone()
    }

    /// La muestra si ya se leyó bien, sin tocar el disco.
    pub fn ya_leida(&self, ruta: &str) -> Option<Arc<Muestra>> {
        self.leidas.get(ruta)?.as_ref().ok().cloned()
    }

    /// Sin plugins: los que haya en el proyecto no suenan.
    pub fn instantanea(&mut self, p: &crate::modelo::Proyecto) -> Arc<crate::motor::Instantanea> {
        self.con_plugins(p, Default::default())
    }

    pub fn con_plugins(&mut self, p: &crate::modelo::Proyecto, plugins: HashMap<u64, Arc<crate::vst::Plugin>>) -> Arc<crate::motor::Instantanea> {
        let muestras = p
            .canales
            .iter()
            .map(|c| if c.tipo == crate::parametros::TipoInstrumento::Muestra && !c.ruta_muestra.is_empty() { self.pedir(&c.ruta_muestra).ok() } else { None })
            .collect();
        Arc::new(crate::motor::Instantanea { proyecto: p.clone(), muestras, plugins })
    }
}
