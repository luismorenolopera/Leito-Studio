//! Las tablas que describen cada instrumento y efecto. La interfaz, la automatización y el
//! guardado salen de aquí: agregar un parámetro es agregar una fila.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug)]
pub struct DefParam {
    pub nombre: &'static str,
    pub min: f32,
    pub max: f32,
    pub defecto: f32,
    pub unidad: &'static str,
    pub logaritmico: bool,
    /// Si no está vacío, el parámetro es una lista de opciones.
    pub opciones: &'static [&'static str],
    pub entero: bool,
}

impl DefParam {
    pub const fn lineal(nombre: &'static str, min: f32, max: f32, defecto: f32, unidad: &'static str) -> Self {
        DefParam { nombre, min, max, defecto, unidad, logaritmico: false, opciones: &[], entero: false }
    }
    pub const fn log(nombre: &'static str, min: f32, max: f32, defecto: f32, unidad: &'static str) -> Self {
        DefParam { nombre, min, max, defecto, unidad, logaritmico: true, opciones: &[], entero: false }
    }
    pub const fn entero(nombre: &'static str, min: f32, max: f32, defecto: f32, unidad: &'static str) -> Self {
        DefParam { nombre, min, max, defecto, unidad, logaritmico: false, opciones: &[], entero: true }
    }
    pub const fn lista(nombre: &'static str, opciones: &'static [&'static str], defecto: f32) -> Self {
        DefParam { nombre, min: 0.0, max: (opciones.len() - 1) as f32, defecto, unidad: "", logaritmico: false, opciones, entero: true }
    }

    pub fn a_normal(&self, v: f32) -> f32 {
        let n = if self.logaritmico { (v / self.min).ln() / (self.max / self.min).ln() } else { (v - self.min) / (self.max - self.min) };
        n.clamp(0.0, 1.0)
    }

    pub fn de_normal(&self, n: f32) -> f32 {
        let n = n.clamp(0.0, 1.0);
        let v = if self.logaritmico { self.min * (self.max / self.min).powf(n) } else { self.min + (self.max - self.min) * n };
        if self.entero { v.round() } else { v }
    }

    pub fn texto(&self, v: f32) -> String {
        if let Some(o) = self.opciones.get(v.round().max(0.0) as usize) {
            return (*o).to_string();
        }
        let numero = if self.entero {
            format!("{v:.0}")
        } else if v.abs() >= 100.0 {
            format!("{v:.0}")
        } else if v.abs() >= 10.0 {
            format!("{v:.1}")
        } else {
            format!("{v:.2}")
        };
        if self.unidad.is_empty() { numero } else { format!("{numero} {}", self.unidad) }
    }
}

pub const ONDAS: &[&str] = &["Sierra", "Cuadrada", "Triángulo", "Seno", "Pulso 25%"];
pub const PIEZAS: &[&str] = &[
    "Bombo", "Caja", "Aplauso", "Charles cerrado", "Charles abierto", "Tom", "Platillo", "Cencerro", "Guacharaca", "Conga", "Clave", "Maraca",
];

/// Posiciones de los parámetros del sintetizador.
pub mod sin {
    pub const ONDA1: usize = 0;
    pub const OCT1: usize = 1;
    pub const VOL1: usize = 2;
    pub const ONDA2: usize = 3;
    pub const OCT2: usize = 4;
    pub const SEMI2: usize = 5;
    pub const FINO2: usize = 6;
    pub const VOL2: usize = 7;
    pub const SUB: usize = 8;
    pub const RUIDO: usize = 9;
    pub const VOCES: usize = 10;
    pub const DESAFINAR: usize = 11;
    pub const ANCHO: usize = 12;
    pub const FILTRO: usize = 13;
    pub const CORTE: usize = 14;
    pub const RESON: usize = 15;
    pub const ENVF: usize = 16;
    pub const FA: usize = 17;
    pub const FD: usize = 18;
    pub const FS: usize = 19;
    pub const FR: usize = 20;
    pub const A: usize = 21;
    pub const D: usize = 22;
    pub const S: usize = 23;
    pub const R: usize = 24;
    pub const LFO_VEL: usize = 25;
    pub const LFO_CANT: usize = 26;
    pub const LFO_DEST: usize = 27;
    pub const DESLIZ: usize = 28;
    pub const MONO: usize = 29;
}

const SINTE: &[DefParam] = &[
    DefParam::lista("Onda 1", ONDAS, 0.0),
    DefParam::entero("Octava 1", -3.0, 3.0, 0.0, "oct"),
    DefParam::lineal("Volumen 1", 0.0, 1.0, 0.7, ""),
    DefParam::lista("Onda 2", ONDAS, 0.0),
    DefParam::entero("Octava 2", -3.0, 3.0, 0.0, "oct"),
    DefParam::entero("Semitonos 2", -12.0, 12.0, 0.0, "st"),
    DefParam::lineal("Afinar 2", -100.0, 100.0, 7.0, "cent"),
    DefParam::lineal("Volumen 2", 0.0, 1.0, 0.5, ""),
    DefParam::lineal("Sub", 0.0, 1.0, 0.0, ""),
    DefParam::lineal("Ruido", 0.0, 1.0, 0.0, ""),
    DefParam::entero("Voces", 1.0, 7.0, 1.0, ""),
    DefParam::lineal("Desafinar", 0.0, 100.0, 18.0, "cent"),
    DefParam::lineal("Ancho", 0.0, 1.0, 0.6, ""),
    DefParam::lista("Filtro", &["Pasabajos", "Pasabanda", "Pasaaltos", "Sin filtro"], 0.0),
    DefParam::log("Corte", 30.0, 18000.0, 6000.0, "Hz"),
    DefParam::lineal("Resonancia", 0.0, 1.0, 0.15, ""),
    DefParam::lineal("Env. filtro", -1.0, 1.0, 0.2, ""),
    DefParam::log("F. ataque", 0.001, 5.0, 0.002, "s"),
    DefParam::log("F. caída", 0.005, 8.0, 0.3, "s"),
    DefParam::lineal("F. sostén", 0.0, 1.0, 0.2, ""),
    DefParam::log("F. soltar", 0.005, 8.0, 0.2, "s"),
    DefParam::log("Ataque", 0.001, 5.0, 0.003, "s"),
    DefParam::log("Caída", 0.005, 8.0, 0.3, "s"),
    DefParam::lineal("Sostén", 0.0, 1.0, 0.7, ""),
    DefParam::log("Soltar", 0.005, 8.0, 0.15, "s"),
    DefParam::log("LFO veloc.", 0.05, 30.0, 5.0, "Hz"),
    DefParam::lineal("LFO cantidad", 0.0, 1.0, 0.0, ""),
    DefParam::lista("LFO destino", &["Tono", "Filtro", "Volumen"], 0.0),
    DefParam::lineal("Deslizar", 0.0, 1.0, 0.0, "s"),
    DefParam::lista("Polifonía", &["Polifónico", "Mono"], 0.0),
];

const FM: &[DefParam] = &[
    DefParam::lineal("Razón A", 0.25, 16.0, 1.0, "x"),
    DefParam::lineal("Índice A", 0.0, 12.0, 2.0, ""),
    DefParam::log("Caída A", 0.01, 8.0, 0.5, "s"),
    DefParam::lineal("Razón B", 0.25, 16.0, 3.0, "x"),
    DefParam::lineal("Índice B", 0.0, 12.0, 0.5, ""),
    DefParam::log("Caída B", 0.01, 8.0, 0.2, "s"),
    DefParam::lineal("Retroalim.", 0.0, 1.0, 0.0, ""),
    DefParam::log("Ataque", 0.001, 5.0, 0.002, "s"),
    DefParam::log("Caída", 0.01, 8.0, 1.2, "s"),
    DefParam::lineal("Sostén", 0.0, 1.0, 0.0, ""),
    DefParam::log("Soltar", 0.005, 8.0, 0.3, "s"),
    DefParam::lineal("Ancho", 0.0, 1.0, 0.3, ""),
];

const CUERDA: &[DefParam] = &[
    DefParam::lineal("Brillo", 0.0, 1.0, 0.6, ""),
    DefParam::log("Duración", 0.1, 12.0, 3.0, "s"),
    DefParam::lineal("Posición", 0.05, 0.5, 0.2, ""),
    DefParam::lineal("Cuerpo", 0.0, 1.0, 0.4, ""),
    DefParam::log("Soltar", 0.01, 4.0, 0.15, "s"),
    DefParam::entero("Octava", -3.0, 3.0, 0.0, "oct"),
];

const ORGANO: &[DefParam] = &[
    DefParam::lineal("16'", 0.0, 1.0, 0.5, ""),
    DefParam::lineal("8'", 0.0, 1.0, 1.0, ""),
    DefParam::lineal("5 1/3'", 0.0, 1.0, 0.3, ""),
    DefParam::lineal("4'", 0.0, 1.0, 0.5, ""),
    DefParam::lineal("2 2/3'", 0.0, 1.0, 0.2, ""),
    DefParam::lineal("2'", 0.0, 1.0, 0.2, ""),
    DefParam::lineal("Percusión", 0.0, 1.0, 0.2, ""),
    DefParam::lineal("Vibrato", 0.0, 1.0, 0.2, ""),
    DefParam::log("Vib. veloc.", 0.5, 12.0, 6.0, "Hz"),
    DefParam::log("Ataque", 0.001, 2.0, 0.004, "s"),
    DefParam::log("Soltar", 0.005, 4.0, 0.06, "s"),
];

const BATERIA: &[DefParam] = &[
    DefParam::lista("Pieza", PIEZAS, 0.0),
    DefParam::lineal("Afinación", -24.0, 24.0, 0.0, "st"),
    DefParam::log("Caída", 0.1, 6.0, 1.0, "x"),
    DefParam::lineal("Brillo", 0.0, 1.0, 0.5, ""),
    DefParam::lineal("Golpe", 0.0, 1.0, 0.5, ""),
    DefParam::lineal("Saturación", 0.0, 1.0, 0.1, ""),
];

const MUESTRA: &[DefParam] = &[
    DefParam::entero("Nota base", 12.0, 108.0, 60.0, ""),
    DefParam::lineal("Afinación", -24.0, 24.0, 0.0, "st"),
    DefParam::lineal("Inicio", 0.0, 1.0, 0.0, ""),
    DefParam::lineal("Fin", 0.0, 1.0, 1.0, ""),
    DefParam::lista("Modo", &["Una vez", "Sostenida", "Bucle"], 0.0),
    DefParam::lista("Sentido", &["Normal", "Al revés"], 0.0),
    DefParam::log("Ataque", 0.0005, 5.0, 0.0005, "s"),
    DefParam::log("Soltar", 0.005, 8.0, 0.05, "s"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoInstrumento {
    Sinte,
    Fm,
    Cuerda,
    Organo,
    Bateria,
    Muestra,
    /// Un plugin VST; sus parámetros los maneja él.
    Plugin,
}

impl TipoInstrumento {
    /// Los propios, sin contar los plugins.
    pub const TODOS: [TipoInstrumento; 6] =
        [Self::Sinte, Self::Fm, Self::Cuerda, Self::Organo, Self::Bateria, Self::Muestra];

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Sinte => "Sintetizador",
            Self::Fm => "Campana FM",
            Self::Cuerda => "Cuerda pulsada",
            Self::Organo => "Órgano",
            Self::Bateria => "Percusión",
            Self::Muestra => "Muestra de audio",
            Self::Plugin => "Plugin VST",
        }
    }

    pub fn parametros(self) -> &'static [DefParam] {
        match self {
            Self::Sinte => SINTE,
            Self::Fm => FM,
            Self::Cuerda => CUERDA,
            Self::Organo => ORGANO,
            Self::Bateria => BATERIA,
            Self::Muestra => MUESTRA,
            Self::Plugin => &[],
        }
    }

    /// Títulos de grupo para la interfaz: (primer parámetro, título).
    pub fn grupos(self) -> &'static [(usize, &'static str)] {
        match self {
            Self::Sinte => &[(0, "Osciladores"), (10, "Unísono"), (13, "Filtro"), (21, "Volumen"), (25, "Modulación")],
            Self::Fm => &[(0, "Moduladores"), (7, "Volumen")],
            Self::Cuerda => &[(0, "Cuerda")],
            Self::Organo => &[(0, "Registros"), (6, "Carácter")],
            Self::Bateria => &[(0, "Golpe")],
            Self::Muestra => &[(0, "Muestra"), (6, "Volumen")],
            Self::Plugin => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoEfecto {
    Ecualizador,
    Filtro,
    Compresor,
    Limitador,
    Distorsion,
    Triturador,
    Coro,
    Fase,
    Retardo,
    Reverberacion,
    Estereo,
    Compuerta,
    /// Un plugin VST; sus parámetros los maneja él.
    Plugin,
}

impl TipoEfecto {
    /// Los propios, sin contar los plugins.
    pub const TODOS: [TipoEfecto; 12] = [
        Self::Ecualizador,
        Self::Filtro,
        Self::Compresor,
        Self::Limitador,
        Self::Distorsion,
        Self::Triturador,
        Self::Coro,
        Self::Fase,
        Self::Retardo,
        Self::Reverberacion,
        Self::Estereo,
        Self::Compuerta,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Ecualizador => "Ecualizador",
            Self::Filtro => "Filtro con LFO",
            Self::Compresor => "Compresor",
            Self::Limitador => "Limitador",
            Self::Distorsion => "Distorsión",
            Self::Triturador => "Triturador de bits",
            Self::Coro => "Coro",
            Self::Fase => "Fase",
            Self::Retardo => "Retardo",
            Self::Reverberacion => "Reverberación",
            Self::Estereo => "Ancho estéreo",
            Self::Compuerta => "Compuerta rítmica",
            Self::Plugin => "Plugin VST",
        }
    }

    pub fn parametros(self) -> &'static [DefParam] {
        const MEZCLA: DefParam = DefParam::lineal("Mezcla", 0.0, 1.0, 0.3, "");
        match self {
            Self::Ecualizador => const { &[
                DefParam::lineal("Graves", -18.0, 18.0, 0.0, "dB"),
                DefParam::log("Frec. graves", 30.0, 500.0, 110.0, "Hz"),
                DefParam::lineal("Medios 1", -18.0, 18.0, 0.0, "dB"),
                DefParam::log("Frec. med. 1", 100.0, 4000.0, 450.0, "Hz"),
                DefParam::lineal("Medios 2", -18.0, 18.0, 0.0, "dB"),
                DefParam::log("Frec. med. 2", 800.0, 12000.0, 2500.0, "Hz"),
                DefParam::lineal("Agudos", -18.0, 18.0, 0.0, "dB"),
                DefParam::log("Frec. agudos", 2000.0, 16000.0, 8000.0, "Hz"),
            ] },
            Self::Filtro => const { &[
                DefParam::lista("Tipo", &["Pasabajos", "Pasabanda", "Pasaaltos"], 0.0),
                DefParam::log("Corte", 30.0, 18000.0, 2000.0, "Hz"),
                DefParam::lineal("Resonancia", 0.0, 1.0, 0.2, ""),
                DefParam::log("LFO veloc.", 0.05, 20.0, 0.5, "Hz"),
                DefParam::lineal("LFO cantidad", 0.0, 1.0, 0.0, ""),
            ] },
            Self::Compresor => const { &[
                DefParam::lineal("Umbral", -48.0, 0.0, -18.0, "dB"),
                DefParam::log("Relación", 1.0, 20.0, 4.0, ":1"),
                DefParam::log("Ataque", 0.1, 200.0, 8.0, "ms"),
                DefParam::log("Soltar", 5.0, 1500.0, 120.0, "ms"),
                DefParam::lineal("Ganancia", 0.0, 24.0, 0.0, "dB"),
                DefParam::entero("Lateral (pista)", 0.0, 16.0, 0.0, ""),
            ] },
            Self::Limitador => const { &[DefParam::lineal("Ganancia", 0.0, 24.0, 0.0, "dB"), DefParam::lineal("Techo", -12.0, 0.0, -0.3, "dB"), DefParam::log("Soltar", 5.0, 1000.0, 120.0, "ms")] },
            Self::Distorsion => const { &[
                DefParam::lista("Tipo", &["Suave", "Dura", "Pliegue"], 0.0),
                DefParam::lineal("Empuje", 0.0, 40.0, 12.0, "dB"),
                DefParam::log("Tono", 300.0, 18000.0, 8000.0, "Hz"),
                DefParam::lineal("Mezcla", 0.0, 1.0, 0.7, ""),
                DefParam::lineal("Salida", -24.0, 6.0, -6.0, "dB"),
            ] },
            Self::Triturador => const { &[DefParam::lineal("Bits", 2.0, 16.0, 8.0, ""), DefParam::log("Reducción", 1.0, 40.0, 4.0, "x"), DefParam::lineal("Mezcla", 0.0, 1.0, 1.0, "")] },
            Self::Coro => const { &[DefParam::log("Velocidad", 0.05, 8.0, 0.8, "Hz"), DefParam::lineal("Profundidad", 0.0, 1.0, 0.4, ""), DefParam::lineal("Retroalim.", 0.0, 0.9, 0.0, ""), MEZCLA] },
            Self::Fase => const { &[DefParam::log("Velocidad", 0.03, 8.0, 0.4, "Hz"), DefParam::lineal("Profundidad", 0.0, 1.0, 0.8, ""), DefParam::lineal("Retroalim.", 0.0, 0.9, 0.4, ""), DefParam::lineal("Mezcla", 0.0, 1.0, 0.5, "")] },
            Self::Retardo => const { &[
                DefParam::lineal("Tiempo", 0.5, 16.0, 3.0, "pasos"),
                DefParam::lineal("Retroalim.", 0.0, 0.95, 0.4, ""),
                DefParam::log("Tono", 300.0, 18000.0, 5000.0, "Hz"),
                DefParam::lista("Modo", &["Estéreo", "Ping-pong"], 1.0),
                MEZCLA,
            ] },
            Self::Reverberacion => const { &[
                DefParam::lineal("Tamaño", 0.0, 1.0, 0.6, ""),
                DefParam::lineal("Amortiguar", 0.0, 1.0, 0.4, ""),
                DefParam::lineal("Prerretardo", 0.0, 150.0, 12.0, "ms"),
                DefParam::log("Cortar graves", 20.0, 1000.0, 180.0, "Hz"),
                DefParam::lineal("Mezcla", 0.0, 1.0, 0.25, ""),
            ] },
            Self::Estereo => const { &[DefParam::lineal("Ancho", 0.0, 2.0, 1.2, ""), DefParam::log("Graves mono", 20.0, 500.0, 20.0, "Hz")] },
            Self::Compuerta => const { &[DefParam::entero("División", 1.0, 8.0, 2.0, "pasos"), DefParam::lineal("Apertura", 0.05, 0.95, 0.5, ""), DefParam::lineal("Suavidad", 0.0, 1.0, 0.2, ""), DefParam::lineal("Cantidad", 0.0, 1.0, 1.0, "")] },
            Self::Plugin => &[],
        }
    }
}
