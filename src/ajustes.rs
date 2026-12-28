//! Lo que el programa recuerda de este computador, fuera de los proyectos.

use crate::grabacion::Par;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    /// Identificadores de los equipos; sin ellos, los predeterminados del sistema.
    pub salida: Option<String>,
    pub entrada: Option<String>,
    pub fuente: Option<Par>,
    /// Guardar también los canales 1-2 de la pedalera, para reamplificar.
    pub con_seca: bool,
    /// Milisegundos que se adelanta lo grabado.
    pub ajuste: f32,
    pub midi: Option<String>,
    pub seguir_tempo: bool,
}

fn variable(n: &str) -> Option<PathBuf> {
    std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Donde van los archivos del programa.
pub fn carpeta() -> Option<PathBuf> {
    if cfg!(windows) {
        return Some(variable("APPDATA")?.join("Leito Studio"));
    }
    Some(variable("XDG_CONFIG_HOME").or_else(|| Some(variable("HOME")?.join(".config")))?.join("leito-studio"))
}

/// Donde van las tomas grabadas.
pub fn grabaciones() -> PathBuf {
    let casa = variable(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let documentos = ["Documentos", "Documents"].iter().map(|d| casa.join(d)).find(|d| d.is_dir()).unwrap_or(casa);
    documentos.join("Leito Studio").join("Grabaciones")
}

impl Ajustes {
    pub fn leer() -> Self {
        carpeta().and_then(|c| std::fs::read_to_string(c.join("ajustes.json")).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn guardar(&self) {
        if let (Some(c), Ok(t)) = (carpeta(), serde_json::to_string_pretty(self)) {
            let _ = std::fs::create_dir_all(&c);
            let _ = std::fs::write(c.join("ajustes.json"), t);
        }
    }
}
