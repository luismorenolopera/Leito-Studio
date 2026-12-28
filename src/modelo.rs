//! El proyecto musical: todo lo que se guarda en disco. No sabe nada de audio ni de pantalla.

use crate::parametros::{DefParam, TipoEfecto, TipoInstrumento};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Pulsos por negra.
pub const PPN: u32 = 96;
/// Un paso del secuenciador (semicorchea).
pub const PASO: u32 = PPN / 4;
/// Un compás de 4/4.
pub const COMPAS: u32 = PPN * 4;
/// La pista 0 es la maestra.
pub const PISTAS_MEZCLA: usize = 17;
pub const RANURAS: usize = 6;
pub const PISTAS_ARREGLO: usize = 24;
pub const TONO_BASE: u8 = 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Nota {
    pub inicio: u32,
    pub duracion: u32,
    pub tono: u8,
    pub fuerza: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patron {
    pub nombre: String,
    pub color: [u8; 3],
    pub compases: u32,
    /// Notas de cada canal, en el mismo orden que `Proyecto::canales`.
    pub notas: Vec<Vec<Nota>>,
}

impl Patron {
    pub fn largo(&self) -> u32 {
        self.compases.max(1) * COMPAS
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Formato {
    Vst2,
    Vst3,
}

impl Formato {
    pub fn nombre(self) -> &'static str {
        match self {
            Formato::Vst2 => "VST2",
            Formato::Vst3 => "VST3",
        }
    }
}

/// Qué plugin es y dónde está.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ficha {
    pub nombre: String,
    pub fabricante: String,
    pub formato: Formato,
    pub ruta: String,
    /// Identificador dentro del archivo, que puede traer varios plugins.
    pub clase: String,
    pub instrumento: bool,
}

/// Lo que el plugin guarda de sí mismo. Se comparte porque puede pesar varios megas y el
/// historial hace muchas copias. En el archivo va en hexadecimal.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Estado(pub Arc<[u8]>);

impl PartialEq for Estado {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0) || self.0 == o.0
    }
}

impl std::fmt::Debug for Estado {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Estado({} bytes)", self.0.len())
    }
}

impl From<Estado> for String {
    fn from(e: Estado) -> String {
        const D: &[u8; 16] = b"0123456789abcdef";
        e.0.iter().flat_map(|b| [D[(b >> 4) as usize] as char, D[(b & 15) as usize] as char]).collect()
    }
}

impl TryFrom<String> for Estado {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        let d = |c: u8| (c as char).to_digit(16).map(|d| d as u8).ok_or("Estado de plugin dañado");
        let v: Result<Vec<u8>, _> = s.as_bytes().chunks(2).map(|p| Ok(d(p[0])? << 4 | d(*p.get(1).unwrap_or(&b'x'))?)).collect();
        v.map(|v| Estado(v.into())).map_err(|e: &str| e.into())
    }
}

/// Un plugin puesto en un canal o en una ranura de efectos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DatosPlugin {
    /// Distinto para cada uno, aunque sean el mismo plugin.
    pub id: u64,
    pub ficha: Ficha,
    #[serde(default)]
    pub estado: Estado,
}

pub fn id_nuevo() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}

impl DatosPlugin {
    pub fn nuevo(ficha: Ficha) -> Self {
        DatosPlugin { id: id_nuevo(), ficha, estado: Estado::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Canal {
    pub nombre: String,
    pub color: [u8; 3],
    pub tipo: TipoInstrumento,
    pub p: Vec<f32>,
    #[serde(default)]
    pub ruta_muestra: String,
    pub volumen: f32,
    pub paneo: f32,
    pub silencio: bool,
    pub solo: bool,
    /// Pista del mezclador a la que va.
    pub pista: usize,
    /// Los canales del mismo grupo (distinto de 0) se cortan entre sí.
    #[serde(default)]
    pub grupo_corte: u8,
    /// Solo si `tipo` es Plugin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<DatosPlugin>,
}

impl Canal {
    pub fn nuevo(nombre: &str, tipo: TipoInstrumento, color: [u8; 3]) -> Self {
        Canal {
            nombre: nombre.into(),
            color,
            tipo,
            p: tipo.parametros().iter().map(|d| d.defecto).collect(),
            ruta_muestra: String::new(),
            volumen: 0.75,
            paneo: 0.0,
            silencio: false,
            solo: false,
            pista: 0,
            grupo_corte: 0,
            plugin: None,
        }
    }

    pub fn de_plugin(ficha: Ficha, color: [u8; 3]) -> Self {
        let mut c = Canal::nuevo(&ficha.nombre, TipoInstrumento::Plugin, color);
        c.plugin = Some(DatosPlugin::nuevo(ficha));
        c
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Efecto {
    pub tipo: TipoEfecto,
    pub activo: bool,
    pub p: Vec<f32>,
    /// Solo si `tipo` es Plugin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<DatosPlugin>,
}

impl Efecto {
    pub fn nuevo(tipo: TipoEfecto) -> Self {
        Efecto { tipo, activo: true, p: tipo.parametros().iter().map(|d| d.defecto).collect(), plugin: None }
    }

    pub fn de_plugin(ficha: Ficha) -> Self {
        Efecto { plugin: Some(DatosPlugin::nuevo(ficha)), ..Efecto::nuevo(TipoEfecto::Plugin) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Envio {
    pub destino: usize,
    pub nivel: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PistaMezcla {
    pub nombre: String,
    pub volumen: f32,
    pub paneo: f32,
    pub silencio: bool,
    pub solo: bool,
    /// 0 o una pista de número mayor, para que nunca haya ciclos.
    pub salida: usize,
    pub envios: Vec<Envio>,
    pub efectos: Vec<Option<Efecto>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Contenido {
    Patron(usize),
    /// Un canal de tipo Muestra, tocado entero.
    Audio(usize),
    Automatizacion(usize),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub pista: usize,
    pub inicio: u32,
    pub duracion: u32,
    pub desfase: u32,
    pub contenido: Contenido,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Destino {
    CanalVolumen(usize),
    CanalPaneo(usize),
    /// Canal y parámetro: su posición, o su identificador si es de un plugin.
    CanalParam(usize, usize),
    PistaVolumen(usize),
    PistaPaneo(usize),
    EfectoParam(usize, usize, usize),
    Tempo,
}

pub const DEF_VOLUMEN: DefParam = DefParam::lineal("Volumen", 0.0, 1.25, 0.75, "");
pub const DEF_PANEO: DefParam = DefParam::lineal("Paneo", -1.0, 1.0, 0.0, "");
pub const DEF_PLUGIN: DefParam = DefParam::lineal("Parámetro del plugin", 0.0, 1.0, 0.5, "");
pub const DEF_TEMPO: DefParam = DefParam::lineal("Tempo", 40.0, 240.0, 120.0, "ppm");

impl Destino {
    pub fn definicion(&self, p: &Proyecto) -> Option<DefParam> {
        match *self {
            Destino::CanalVolumen(_) | Destino::PistaVolumen(_) => Some(DEF_VOLUMEN),
            Destino::CanalPaneo(_) | Destino::PistaPaneo(_) => Some(DEF_PANEO),
            Destino::Tempo => Some(DEF_TEMPO),
            Destino::CanalParam(..) | Destino::EfectoParam(..) if self.plugin(p).is_some() => Some(DEF_PLUGIN),
            Destino::CanalParam(c, i) => p.canales.get(c)?.tipo.parametros().get(i).copied(),
            Destino::EfectoParam(t, r, i) => p.mezcla.get(t)?.efectos.get(r)?.as_ref()?.tipo.parametros().get(i).copied(),
        }
    }

    /// El plugin al que pertenece, si es de uno.
    pub fn plugin<'a>(&self, p: &'a Proyecto) -> Option<&'a DatosPlugin> {
        match *self {
            Destino::CanalParam(c, _) => p.canales.get(c)?.plugin.as_ref(),
            Destino::EfectoParam(t, r, _) => p.mezcla.get(t)?.efectos.get(r)?.as_ref()?.plugin.as_ref(),
            _ => None,
        }
    }

    pub fn nombre(&self, p: &Proyecto) -> String {
        let canal = |c: usize| p.canales.get(c).map_or("?", |c| c.nombre.as_str()).to_string();
        let pista = |t: usize| p.mezcla.get(t).map_or("?", |t| t.nombre.as_str()).to_string();
        let def = self.definicion(p).map_or("?", |d| d.nombre);
        match *self {
            Destino::CanalVolumen(c) | Destino::CanalPaneo(c) | Destino::CanalParam(c, _) => format!("{} · {def}", canal(c)),
            Destino::PistaVolumen(t) | Destino::PistaPaneo(t) | Destino::EfectoParam(t, _, _) => format!("{} · {def}", pista(t)),
            Destino::Tempo => "Tempo".into(),
        }
    }

    pub fn valor(&self, p: &Proyecto) -> Option<f32> {
        match *self {
            Destino::CanalVolumen(c) => p.canales.get(c).map(|c| c.volumen),
            Destino::CanalPaneo(c) => p.canales.get(c).map(|c| c.paneo),
            Destino::CanalParam(c, i) => p.canales.get(c)?.p.get(i).copied(),
            Destino::PistaVolumen(t) => p.mezcla.get(t).map(|t| t.volumen),
            Destino::PistaPaneo(t) => p.mezcla.get(t).map(|t| t.paneo),
            Destino::EfectoParam(t, r, i) => p.mezcla.get(t)?.efectos.get(r)?.as_ref()?.p.get(i).copied(),
            Destino::Tempo => Some(p.tempo),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Automatizacion {
    pub nombre: String,
    pub destino: Destino,
    /// (pulso, valor de 0 a 1), ordenados por pulso.
    pub puntos: Vec<(u32, f32)>,
}

impl Automatizacion {
    pub fn valor(&self, pulso: f64) -> f32 {
        let Some(primero) = self.puntos.first() else { return 0.5 };
        if pulso <= primero.0 as f64 {
            return primero.1;
        }
        for par in self.puntos.windows(2) {
            let (a, b) = (par[0], par[1]);
            if pulso < b.0 as f64 {
                let t = (pulso - a.0 as f64) / (b.0 - a.0).max(1) as f64;
                return a.1 + (b.1 - a.1) * t as f32;
            }
        }
        self.puntos.last().map_or(0.5, |p| p.1)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Proyecto {
    pub nombre: String,
    pub tempo: f32,
    /// De 0 a 1: cuánto se atrasan los pasos impares.
    pub balanceo: f32,
    pub canales: Vec<Canal>,
    pub patrones: Vec<Patron>,
    pub clips: Vec<Clip>,
    pub pistas_calladas: Vec<bool>,
    pub automatizaciones: Vec<Automatizacion>,
    pub mezcla: Vec<PistaMezcla>,
    /// Región que se repite en modo canción.
    /// Cambios de patch de la pedalera: (compás desde 0, patch).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cambios_patch: Vec<(u32, u16)>,
    /// Conexiones de audio con otros equipos, en Linux: (sale de, entra en).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conexiones: Vec<(String, String)>,
    pub bucle: Option<(u32, u32)>,
}

pub const COLORES: [[u8; 3]; 10] = [
    [242, 179, 61],
    [236, 104, 84],
    [72, 187, 170],
    [128, 148, 240],
    [214, 118, 190],
    [150, 200, 92],
    [240, 140, 70],
    [92, 176, 226],
    [186, 140, 236],
    [220, 205, 120],
];

/// La extensión de los proyectos, y la de antes de la versión 0.3, que se sigue abriendo.
pub const EXTENSIONES: [&str; 2] = ["leito", "guacha"];

/// Le pone la extensión a un nombre que no la trae. Un punto cualquiera, como en «Demo 1.2», no cuenta.
pub fn con_extension(ruta: std::path::PathBuf) -> std::path::PathBuf {
    if ruta.extension().is_some_and(|x| EXTENSIONES.iter().any(|e| x.eq_ignore_ascii_case(e))) {
        return ruta;
    }
    let mut n = ruta.into_os_string();
    n.push(".leito");
    n.into()
}

pub fn color_de(i: usize) -> [u8; 3] {
    COLORES[i % COLORES.len()]
}

impl Proyecto {
    pub fn vacio() -> Self {
        let mut p = Proyecto {
            nombre: "Sin título".into(),
            tempo: 120.0,
            balanceo: 0.0,
            canales: vec![],
            patrones: vec![],
            clips: vec![],
            pistas_calladas: vec![],
            automatizaciones: vec![],
            mezcla: vec![],
            cambios_patch: vec![],
            conexiones: vec![],
            bucle: None,
        };
        p.normalizar();
        let mut limite = Efecto::nuevo(TipoEfecto::Limitador);
        limite.p[1] = -0.3;
        p.mezcla[0].efectos[0] = Some(limite);
        p.nuevo_patron();
        p
    }

    pub fn nuevo_patron(&mut self) -> usize {
        let i = self.patrones.len();
        self.patrones.push(Patron { nombre: format!("Patrón {}", i + 1), color: color_de(i), compases: 1, notas: vec![vec![]; self.canales.len()] });
        i
    }

    pub fn plugins(&self) -> impl Iterator<Item = &DatosPlugin> {
        self.canales.iter().filter_map(|c| c.plugin.as_ref()).chain(self.mezcla.iter().flat_map(|m| m.efectos.iter().flatten()).filter_map(|e| e.plugin.as_ref()))
    }

    pub fn plugins_mut(&mut self) -> impl Iterator<Item = &mut DatosPlugin> {
        self.canales.iter_mut().filter_map(|c| c.plugin.as_mut()).chain(self.mezcla.iter_mut().flat_map(|m| m.efectos.iter_mut().flatten()).filter_map(|e| e.plugin.as_mut()))
    }

    pub fn agregar_canal(&mut self, canal: Canal) -> usize {
        self.canales.push(canal);
        for p in &mut self.patrones {
            p.notas.push(vec![]);
        }
        self.canales.len() - 1
    }

    /// Borra un canal y corrige todo lo que apuntaba a él o a los siguientes.
    pub fn borrar_canal(&mut self, c: usize) {
        if c >= self.canales.len() {
            return;
        }
        self.canales.remove(c);
        for p in &mut self.patrones {
            if c < p.notas.len() {
                p.notas.remove(c);
            }
        }
        self.clips.retain(|k| k.contenido != Contenido::Audio(c));
        for k in &mut self.clips {
            if let Contenido::Audio(i) = &mut k.contenido
                && *i > c
            {
                *i -= 1;
            }
        }
        self.borrar_automatizaciones(|d| matches!(d, Destino::CanalVolumen(i) | Destino::CanalPaneo(i) | Destino::CanalParam(i, _) if *i == c));
        for a in &mut self.automatizaciones {
            if let Destino::CanalVolumen(i) | Destino::CanalPaneo(i) | Destino::CanalParam(i, _) = &mut a.destino
                && *i > c
            {
                *i -= 1;
            }
        }
    }

    pub fn borrar_patron(&mut self, n: usize) {
        if self.patrones.len() <= 1 || n >= self.patrones.len() {
            return;
        }
        self.patrones.remove(n);
        self.clips.retain(|k| k.contenido != Contenido::Patron(n));
        for k in &mut self.clips {
            if let Contenido::Patron(i) = &mut k.contenido
                && *i > n
            {
                *i -= 1;
            }
        }
    }

    pub fn borrar_automatizaciones(&mut self, quitar: impl Fn(&Destino) -> bool) {
        let mut i = 0;
        while i < self.automatizaciones.len() {
            if !quitar(&self.automatizaciones[i].destino) {
                i += 1;
                continue;
            }
            self.automatizaciones.remove(i);
            self.clips.retain(|k| k.contenido != Contenido::Automatizacion(i));
            for k in &mut self.clips {
                if let Contenido::Automatizacion(j) = &mut k.contenido
                    && *j > i
                {
                    *j -= 1;
                }
            }
        }
    }

    /// Pone o quita un efecto. Las automatizaciones del efecto anterior se van con él.
    pub fn poner_efecto(&mut self, pista: usize, ranura: usize, efecto: Option<Efecto>) {
        self.borrar_automatizaciones(|d| matches!(d, Destino::EfectoParam(t, r, _) if *t == pista && *r == ranura));
        self.mezcla[pista].efectos[ranura] = efecto;
    }

    /// Fin de la canción, redondeado al compás.
    pub fn largo_cancion(&self) -> u32 {
        let fin = self.clips.iter().map(|c| c.inicio + c.duracion).max().unwrap_or(0);
        fin.div_ceil(COMPAS).max(1) * COMPAS
    }

    /// Deja el proyecto en un estado que el motor puede usar sin comprobar nada más,
    /// venga de donde venga el archivo.
    pub fn normalizar(&mut self) {
        let finito = |v: f32, min: f32, max: f32, defecto: f32| if v.is_finite() { v.clamp(min, max) } else { defecto };
        self.tempo = finito(self.tempo, 40.0, 240.0, 120.0);
        self.balanceo = finito(self.balanceo, 0.0, 1.0, 0.0);
        let ajustar = |p: &mut Vec<f32>, defs: &[DefParam]| {
            for (i, d) in defs.iter().enumerate() {
                match p.get_mut(i) {
                    Some(v) => *v = finito(*v, d.min, d.max, d.defecto),
                    None => p.push(d.defecto),
                }
            }
            p.truncate(defs.len());
        };
        for c in &mut self.canales {
            ajustar(&mut c.p, c.tipo.parametros());
            c.pista = c.pista.min(PISTAS_MEZCLA - 1);
            if c.tipo != TipoInstrumento::Plugin {
                c.plugin = None;
            }
            c.volumen = finito(c.volumen, 0.0, 1.25, 0.75);
            c.paneo = finito(c.paneo, -1.0, 1.0, 0.0);
        }
        while self.mezcla.len() < PISTAS_MEZCLA {
            let i = self.mezcla.len();
            self.mezcla.push(PistaMezcla {
                nombre: if i == 0 { "Maestra".into() } else { format!("Pista {i}") },
                volumen: 0.8,
                paneo: 0.0,
                silencio: false,
                solo: false,
                salida: 0,
                envios: vec![],
                efectos: vec![None; RANURAS],
            });
        }
        self.mezcla.truncate(PISTAS_MEZCLA);
        for (i, t) in self.mezcla.iter_mut().enumerate() {
            t.volumen = finito(t.volumen, 0.0, 1.25, 0.8);
            t.paneo = finito(t.paneo, -1.0, 1.0, 0.0);
            t.efectos.resize(RANURAS, None);
            for ranura in &mut t.efectos {
                if ranura.as_ref().is_some_and(|e| (e.tipo == TipoEfecto::Plugin) != e.plugin.is_some()) {
                    *ranura = None;
                }
                if let Some(e) = ranura {
                    ajustar(&mut e.p, e.tipo.parametros());
                }
            }
            if t.salida <= i || t.salida >= PISTAS_MEZCLA {
                t.salida = 0;
            }
            t.envios.retain(|e| i > 0 && e.destino > i && e.destino < PISTAS_MEZCLA && e.nivel.is_finite());
        }
        let mut vistos = std::collections::HashSet::new();
        for d in self.plugins_mut() {
            while !vistos.insert(d.id) {
                d.id = id_nuevo();
            }
        }
        let n = self.canales.len();
        for p in &mut self.patrones {
            p.compases = p.compases.clamp(1, 64);
            p.notas.resize(n, vec![]);
            for nota in p.notas.iter_mut().flatten() {
                nota.tono = nota.tono.min(127);
                nota.duracion = nota.duracion.max(1);
                nota.fuerza = finito(nota.fuerza, 0.0, 1.0, 0.8);
            }
        }
        self.pistas_calladas.resize(PISTAS_ARREGLO, false);
        let (np, na) = (self.patrones.len(), self.automatizaciones.len());
        self.clips.retain(|k| {
            k.pista < PISTAS_ARREGLO
                && k.duracion > 0
                && k.inicio < 4000 * COMPAS
                && k.duracion < 4000 * COMPAS
                && match k.contenido {
                    Contenido::Patron(i) => i < np,
                    Contenido::Audio(i) => i < n,
                    Contenido::Automatizacion(i) => i < na,
                }
        });
        for a in &mut self.automatizaciones {
            a.puntos.retain(|p| p.1.is_finite());
            a.puntos.sort_by_key(|p| p.0);
            for p in &mut a.puntos {
                p.1 = p.1.clamp(0.0, 1.0);
            }
        }
        if self.bucle.is_some_and(|(a, b)| b <= a) {
            self.bucle = None;
        }
    }

    pub fn guardar(&self, ruta: &std::path::Path) -> Result<(), String> {
        let texto = serde_json::to_string(self).map_err(|e| e.to_string())?;
        // Primero a un archivo temporal: si algo falla, el proyecto anterior queda intacto.
        let temporal = ruta.with_extension("tmp-leito");
        std::fs::write(&temporal, texto).map_err(|e| e.to_string())?;
        std::fs::rename(&temporal, ruta).map_err(|e| e.to_string())
    }

    pub fn abrir(ruta: &std::path::Path) -> Result<Self, String> {
        let texto = std::fs::read_to_string(ruta).map_err(|e| e.to_string())?;
        let mut p: Proyecto = serde_json::from_str(&texto).map_err(|e| format!("No es un proyecto válido: {e}"))?;
        if p.patrones.is_empty() {
            p.nuevo_patron();
        }
        p.normalizar();
        Ok(p)
    }
}
