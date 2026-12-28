//! El motor: convierte el proyecto en sonido, bloque a bloque. Lo usan igual la reproducción en
//! vivo y la exportación, así que lo que se oye es lo que se exporta.

pub mod dsp;
pub mod efectos;
pub mod salida;
pub mod voz;

use crate::modelo::*;
use crate::muestras::Muestra;
use crate::parametros::{TipoInstrumento, sin};
use crate::vst::{Evento, Plugin, Transporte};
use dsp::paneo;
use efectos::{Contexto, EstadoEfecto};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::SyncSender;
use voz::{Disparo, Voz};

pub const BLOQUE: usize = 64;
const MAX_VOCES: usize = 160;
pub const MAX_CANALES: usize = 128;
pub const LARGO_ALCANCE: usize = 2048;

/// Una copia fija del proyecto con sus muestras ya cargadas.
pub struct Instantanea {
    pub proyecto: Proyecto,
    pub muestras: Vec<Option<Arc<Muestra>>>,
    /// Plugins abiertos, por el `id` de sus datos. El que falte no suena.
    pub plugins: HashMap<u64, Arc<Plugin>>,
}

/// Una nota para un canal de plugin: las voces las maneja él, aquí solo se sabe cuándo se suelta.
struct NotaPlugin {
    id: u64,
    tono: u8,
    fuerza: f32,
    espera: i64,
    /// Muestras hasta soltarla, desde el inicio del bloque.
    queda: i64,
    sonando: bool,
    en_vivo: bool,
    grupo: u8,
}

const MAX_NOTAS_PLUGIN: usize = 512;
/// Mientras la persona no la suelte.
const SIN_FIN: i64 = i64::MAX;

pub type EfectosNuevos = Vec<(usize, usize, Option<Box<EstadoEfecto>>)>;

pub enum Orden {
    Proyecto(Arc<Instantanea>, EfectosNuevos),
    Tocar,
    Parar,
    IrA(u32),
    ModoCancion(bool),
    Patron(usize),
    Metronomo(bool),
    NotaOn { canal: usize, tono: u8, fuerza: f32 },
    NotaOff { canal: usize, tono: u8 },
    Previa(Arc<Muestra>),
    Panico,
    /// Sin repetir ni terminar, para que quepa todo lo que se toque.
    SinFin(bool),
    /// Manda un audio por las salidas 3 y 4, hacia la entrada de la pedalera. Lo atiende la tarjeta de sonido.
    Reamplificar(Arc<Muestra>),
}

/// Lo que el hilo de audio ya no usa y otro hilo debe liberar.
pub enum Basura {
    Instantanea(#[allow(dead_code)] Arc<Instantanea>),
    Efecto(#[allow(dead_code)] Box<EstadoEfecto>),
    Efectos(#[allow(dead_code)] EfectosNuevos),
    Muestra(#[allow(dead_code)] Arc<Muestra>),
}

/// Lo que el motor le cuenta a la interfaz, sin bloqueos.
pub struct Tablero {
    pub posicion: AtomicU32,
    pub tocando: AtomicBool,
    pub carga: AtomicU32,
    pub voces: AtomicUsize,
    pub picos: Vec<[AtomicU32; 2]>,
    pub pico_canal: Vec<AtomicU32>,
    pub alcance: Vec<AtomicU32>,
    pub pos_alcance: AtomicUsize,
    /// Cuándo sale por los parlantes lo primero que se tocó o se mandó a reamplificar. 0 si todavía no.
    pub inicio: AtomicU64,
    /// Qué parte de la reamplificación va, de 0 a 1. Pasa de 1 cuando terminó.
    pub reamplificado: AtomicU32,
    /// Bloques que ha pedido la tarjeta de sonido. Si deja de subir, la salida se detuvo.
    pub latidos: AtomicU32,
    /// El hilo de audio está calculando un bloque ahora mismo.
    pub ocupado: AtomicBool,
}

impl Tablero {
    pub fn nuevo() -> Self {
        let ceros = |n| (0..n).map(|_| AtomicU32::new(0)).collect::<Vec<_>>();
        Tablero {
            posicion: AtomicU32::new(0),
            tocando: AtomicBool::new(false),
            carga: AtomicU32::new(0),
            voces: AtomicUsize::new(0),
            picos: (0..PISTAS_MEZCLA).map(|_| Default::default()).collect(),
            pico_canal: ceros(MAX_CANALES),
            alcance: ceros(LARGO_ALCANCE),
            pos_alcance: AtomicUsize::new(0),
            inicio: AtomicU64::new(0),
            reamplificado: AtomicU32::new(0),
            latidos: AtomicU32::new(0),
            ocupado: AtomicBool::new(false),
        }
    }
}

pub fn leer(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Relaxed))
}

/// Sube el pico guardado; la interfaz lo baja al leerlo.
fn subir(a: &AtomicU32, v: f32) {
    if v > leer(a) {
        a.store(v.to_bits(), Relaxed);
    }
}

pub struct Motor {
    pub fs: f32,
    ins: Arc<Instantanea>,
    voces: Vec<Voz>,
    turno: u64,
    ultimo_tono: Vec<Option<f32>>,
    estados: Vec<Vec<Option<Box<EstadoEfecto>>>>,
    canal_buf: Vec<[f32; 2]>,
    pistas_buf: Vec<Vec<[f32; 2]>>,
    /// Salida de cada pista en el bloque anterior.
    laterales: Vec<Vec<[f32; 2]>>,
    gan_canal: Vec<[f32; 2]>,
    gan_pista: Vec<[f32; 2]>,
    /// En el primer bloque las ganancias entran directas; subirlas desde cero ablandaba el ataque.
    primero: bool,
    audible: Vec<bool>,
    autos: Vec<(Destino, f32)>,
    params: Vec<f32>,
    notas_plugin: Vec<NotaPlugin>,
    eventos: Vec<Evento>,
    /// Los de un plugin que estaba ocupado: se le entregan en el bloque siguiente.
    atrasados: Vec<(u64, Evento)>,
    autos_plugin: Vec<(u32, f64)>,
    pub tocando: bool,
    pub cancion: bool,
    pub patron: usize,
    pub metronomo: bool,
    pos: f64,
    /// Próximo pulso que falta por disparar.
    proximo: u32,
    /// En la exportación la canción no se repite.
    pub sin_bucle: bool,
    /// Mientras se graba no hay final.
    sin_fin: bool,
    pub termino: bool,
    clic: (f32, f32),
    previa: Option<(Arc<Muestra>, f64)>,
    tablero: Arc<Tablero>,
    basura: Option<SyncSender<Basura>>,
}

impl Motor {
    pub fn nuevo(fs: f32, ins: Arc<Instantanea>, tablero: Arc<Tablero>, basura: Option<SyncSender<Basura>>) -> Self {
        let estados = (0..PISTAS_MEZCLA)
            .map(|t| (0..RANURAS).map(|r| ins.proyecto.mezcla[t].efectos[r].as_ref().map(|e| Box::new(EstadoEfecto::nuevo(e.tipo, fs)))).collect())
            .collect();
        Motor {
            fs,
            ins,
            voces: (0..MAX_VOCES).map(|i| Voz::nueva(i as u32 + 1)).collect(),
            turno: 0,
            ultimo_tono: vec![None; MAX_CANALES],
            estados,
            canal_buf: vec![[0.0; 2]; BLOQUE],
            pistas_buf: vec![vec![[0.0; 2]; BLOQUE]; PISTAS_MEZCLA],
            laterales: vec![vec![[0.0; 2]; BLOQUE]; PISTAS_MEZCLA],
            gan_canal: vec![[0.0; 2]; MAX_CANALES],
            gan_pista: vec![[0.0; 2]; PISTAS_MEZCLA],
            primero: true,
            audible: vec![true; PISTAS_MEZCLA],
            autos: Vec::with_capacity(256),
            params: Vec::with_capacity(64),
            notas_plugin: Vec::with_capacity(MAX_NOTAS_PLUGIN),
            eventos: Vec::with_capacity(MAX_NOTAS_PLUGIN * 2),
            atrasados: Vec::with_capacity(MAX_NOTAS_PLUGIN),
            autos_plugin: Vec::with_capacity(256),
            tocando: false,
            cancion: false,
            patron: 0,
            metronomo: false,
            pos: 0.0,
            proximo: 0,
            sin_bucle: false,
            sin_fin: false,
            termino: false,
            clic: (0.0, 0.0),
            previa: None,
            tablero,
            basura,
        }
    }

    fn botar(&self, b: Basura) {
        // Si la cola está llena se libera aquí mismo: peor un tirón que una fuga.
        if let Some(c) = &self.basura {
            let _ = c.try_send(b);
        }
    }

    pub fn recibir(&mut self, orden: Orden) {
        match orden {
            Orden::Proyecto(ins, mut nuevos) => {
                for (t, r, e) in nuevos.iter_mut() {
                    let viejo = std::mem::replace(&mut self.estados[*t][*r], e.take());
                    if let Some(v) = viejo {
                        self.botar(Basura::Efecto(v));
                    }
                }
                self.botar(Basura::Efectos(nuevos));
                let vieja = std::mem::replace(&mut self.ins, ins);
                // Si un canal cambió de instrumento o se borró, sus voces ya no son válidas.
                for v in self.voces.iter_mut().filter(|v| v.activa) {
                    let antes = vieja.proyecto.canales.get(v.canal).map(|c| c.tipo);
                    if self.ins.proyecto.canales.get(v.canal).map(|c| c.tipo) != antes {
                        v.activa = false;
                    }
                }
                let ins = &self.ins;
                self.notas_plugin.retain(|n| ins.plugins.contains_key(&n.id));
                self.botar(Basura::Instantanea(vieja));
            }
            Orden::Tocar => {
                self.tocando = true;
                self.termino = false;
                let p = self.pos as u32;
                self.saltar(p);
            }
            Orden::Parar => {
                self.tocando = false;
                self.autos.clear();
                self.soltar_todo();
                self.saltar(if self.cancion { self.ins.proyecto.bucle.map_or(0, |b| b.0) } else { 0 });
            }
            Orden::IrA(p) => {
                self.soltar_todo();
                self.saltar(p);
            }
            Orden::ModoCancion(c) => {
                if c != self.cancion {
                    self.cancion = c;
                    self.autos.clear();
                    self.soltar_todo();
                    self.saltar(0);
                }
            }
            Orden::Patron(p) => self.patron = p,
            Orden::Metronomo(m) => self.metronomo = m,
            Orden::NotaOn { canal, tono, fuerza } => {
                self.disparar(Disparo { canal, tono, fuerza, espera: 0, dura: i64::MAX, en_vivo: true, adelanto: 0.0, corta_al_final: false });
            }
            Orden::NotaOff { canal, tono } => {
                for v in self.voces.iter_mut().filter(|v| v.activa && v.en_vivo && v.canal == canal && v.tono == tono) {
                    v.soltar();
                }
                if let Some(id) = self.id_plugin(canal) {
                    self.notas_plugin.iter_mut().filter(|n| n.en_vivo && n.id == id && n.tono == tono).for_each(|n| n.queda = 0);
                }
            }
            Orden::Previa(m) => {
                if let Some((v, _)) = self.previa.replace((m, 0.0)) {
                    self.botar(Basura::Muestra(v));
                }
            }
            Orden::SinFin(s) => self.sin_fin = s,
            Orden::Reamplificar(_) => {}
            Orden::Panico => {
                for v in &mut self.voces {
                    v.cortar();
                }
                self.notas_plugin.iter_mut().for_each(|n| n.queda = 0);
                self.ins.plugins.values().for_each(|p| p.callar());
                if let Some((v, _)) = self.previa.take() {
                    self.botar(Basura::Muestra(v));
                }
            }
        }
    }

    fn id_plugin(&self, canal: usize) -> Option<u64> {
        Some(self.ins.proyecto.canales.get(canal)?.plugin.as_ref()?.id)
    }

    /// Anota una nota para un plugin; `eventos_de` la convierte en encender y soltar.
    fn anotar_plugin(&mut self, d: &Disparo, id: u64, grupo: u8) {
        let espera = d.espera as i64;
        let queda = if d.dura == i64::MAX { SIN_FIN } else { espera + d.dura };
        if let Some(n) = self.notas_plugin.iter_mut().find(|n| n.id == id && n.tono == d.tono && !n.sonando && n.espera == espera) {
            // Dos notas iguales a la vez: suena una, hasta que termine la más larga.
            n.queda = n.queda.max(queda);
            return;
        }
        for n in self.notas_plugin.iter_mut().filter(|n| n.id == id && n.tono == d.tono) {
            n.queda = n.queda.min(espera);
        }
        if self.notas_plugin.len() < MAX_NOTAS_PLUGIN {
            self.notas_plugin.push(NotaPlugin { id, tono: d.tono, fuerza: d.fuerza, espera, queda, sonando: false, en_vivo: d.en_vivo, grupo });
        }
    }

    /// Deja en `eventos` lo que le toca a un plugin en este bloque. Devuelve cuántas notas tiene.
    fn eventos_de(&mut self, id: u64, n: usize) -> usize {
        let n = n as i64;
        let ev = &mut self.eventos;
        ev.clear();
        self.atrasados.retain(|a| {
            if a.0 == id {
                ev.push(a.1);
            }
            a.0 != id
        });
        // Entre las atrasadas importa el orden en que llegaron: van delante, sin reordenar.
        let desde = ev.len();
        let mut suenan = 0;
        self.notas_plugin.retain_mut(|x| {
            if x.id != id {
                return true;
            }
            suenan += 1;
            let mut minimo = 0;
            if !x.sonando {
                ev.push(Evento { espera: x.espera.clamp(0, n - 1) as u32, tono: x.tono, fuerza: x.fuerza, enciende: true });
                x.sonando = true;
                minimo = x.espera + 1;
            }
            if x.queda == SIN_FIN {
                return true;
            }
            let fin = x.queda.max(minimo);
            if fin < n {
                ev.push(Evento { espera: fin as u32, tono: x.tono, fuerza: 0.0, enciende: false });
                return false;
            }
            x.queda = fin - n;
            true
        });
        // Al mismo tiempo, primero se suelta y luego se toca: así una nota repetida vuelve a sonar.
        ev[desde..].sort_unstable_by_key(|e| (e.espera, e.enciende));
        suenan
    }

    fn soltar_todo(&mut self) {
        self.notas_plugin.iter_mut().filter(|n| !n.en_vivo).for_each(|n| n.queda = 0);
        for v in self.voces.iter_mut().filter(|v| v.activa && !v.en_vivo) {
            v.soltar();
            // Las muestras de "Una vez" no hacen caso a soltar: al parar deben callarse.
            if self.ins.proyecto.canales.get(v.canal).is_some_and(|c| c.tipo == TipoInstrumento::Muestra) {
                v.cortar();
            }
        }
    }

    fn saltar(&mut self, pulso: u32) {
        self.pos = pulso as f64;
        self.proximo = pulso;
        if !(self.tocando && self.cancion) {
            return;
        }
        // Los clips de audio que ya iban sonando entran por donde van.
        let ins = self.ins.clone();
        for c in &ins.proyecto.clips {
            if let Contenido::Audio(canal) = c.contenido
                && c.inicio < pulso
                && pulso < c.inicio + c.duracion
            {
                self.disparar_audio(&ins, c, canal, pulso, 0);
            }
        }
    }

    fn auto(&self, d: Destino) -> Option<f32> {
        self.autos.iter().find(|a| a.0 == d).map(|a| a.1)
    }

    fn tempo(&self) -> f32 {
        self.auto(Destino::Tempo).unwrap_or(self.ins.proyecto.tempo)
    }

    /// Pulsos que avanza la canción en cada muestra.
    fn avance(&self) -> f64 {
        self.tempo() as f64 / 60.0 * PPN as f64 / self.fs as f64
    }

    fn disparar(&mut self, d: Disparo) {
        let ins = self.ins.clone();
        let Some(canal) = ins.proyecto.canales.get(d.canal) else { return };
        if d.canal >= MAX_CANALES {
            return;
        }
        let mono = canal.tipo == TipoInstrumento::Sinte && canal.p[sin::MONO] > 0.5;
        for v in self.voces.iter_mut().filter(|v| v.activa) {
            let mismo_grupo = canal.grupo_corte != 0 && ins.proyecto.canales.get(v.canal).is_some_and(|c| c.grupo_corte == canal.grupo_corte);
            if (mono && v.canal == d.canal) || (mismo_grupo && v.turno < self.turno) {
                v.cortar();
            }
        }
        if canal.grupo_corte != 0 {
            let espera = d.espera as i64;
            // Las que empiezan a la vez son un acorde del mismo grupo: no se cortan entre sí.
            self.notas_plugin.iter_mut().filter(|n| n.grupo == canal.grupo_corte && (n.sonando || n.espera < espera)).for_each(|n| n.queda = n.queda.min(espera));
        }
        if canal.tipo == TipoInstrumento::Plugin {
            if let Some(p) = &canal.plugin
                && ins.plugins.contains_key(&p.id)
            {
                self.anotar_plugin(&d, p.id, canal.grupo_corte);
            }
            return;
        }
        // Una voz libre; si no hay, la más vieja, mejor si ya se está apagando.
        let i = self
            .voces
            .iter()
            .position(|v| !v.activa)
            .or_else(|| (0..self.voces.len()).min_by_key(|i| (!self.voces[*i].apagandose(), self.voces[*i].turno)))
            .unwrap_or(0);
        self.turno += 1;
        let desde = self.ultimo_tono[d.canal].filter(|_| canal.tipo == TipoInstrumento::Sinte && canal.p[sin::DESLIZ] > 0.001);
        self.ultimo_tono[d.canal] = Some(d.tono as f32);
        let muestra = ins.muestras.get(d.canal).and_then(|m| m.as_deref());
        self.voces[i].iniciar(&d, self.turno, desde, canal.tipo, &canal.p, muestra, self.fs);
    }

    fn disparar_audio(&mut self, ins: &Instantanea, c: &Clip, canal: usize, pulso: u32, espera: usize) {
        let avance = self.avance();
        let base = ins.proyecto.canales.get(canal).map_or(TONO_BASE, |k| if k.tipo == TipoInstrumento::Muestra { k.p[0] as u8 } else { TONO_BASE });
        self.disparar(Disparo {
            canal,
            tono: base,
            fuerza: 1.0,
            espera,
            dura: ((c.inicio + c.duracion - pulso) as f64 / avance) as i64,
            en_vivo: false,
            adelanto: (pulso - c.inicio + c.desfase) as f64 / avance / self.fs as f64,
            corta_al_final: true,
        });
    }

    /// Dispara todo lo que empieza en `pulso`.
    fn pulso(&mut self, pulso: u32, espera: usize) {
        let ins = self.ins.clone();
        let p = &ins.proyecto;
        if self.metronomo && pulso % PPN == 0 {
            self.clic = (1.0, if pulso % COMPAS == 0 { 1760.0 } else { 1175.0 });
        }
        if !self.cancion {
            if let Some(pat) = p.patrones.get(self.patron) {
                self.notas_en(pat, pulso % pat.largo(), u32::MAX, p.balanceo, espera);
            }
            return;
        }
        for c in &p.clips {
            if pulso < c.inicio || pulso >= c.inicio + c.duracion || p.pistas_calladas[c.pista] {
                continue;
            }
            match c.contenido {
                Contenido::Patron(i) => {
                    let pat = &p.patrones[i];
                    self.notas_en(pat, (pulso - c.inicio + c.desfase) % pat.largo(), c.inicio + c.duracion - pulso, p.balanceo, espera);
                }
                Contenido::Audio(canal) if pulso == c.inicio => self.disparar_audio(&ins, c, canal, pulso, espera),
                _ => {}
            }
        }
    }

    fn notas_en(&mut self, pat: &Patron, local: u32, tope: u32, balanceo: f32, espera: usize) {
        let atraso = (balanceo * PASO as f32 * 0.5) as u32;
        let avance = self.avance();
        for (canal, notas) in pat.notas.iter().enumerate() {
            for n in notas {
                let inicio = if (n.inicio / PASO) % 2 == 1 { n.inicio + atraso } else { n.inicio };
                if inicio == local {
                    self.disparar(Disparo {
                        canal,
                        tono: n.tono,
                        fuerza: n.fuerza,
                        espera,
                        dura: (n.duracion.min(tope) as f64 / avance) as i64,
                        en_vivo: false,
                        adelanto: 0.0,
                        corta_al_final: false,
                    });
                }
            }
        }
    }

    /// Región que se está tocando: (inicio, fin).
    fn region(&self) -> (u32, u32) {
        let p = &self.ins.proyecto;
        if !self.cancion {
            return (0, p.patrones.get(self.patron).map_or(COMPAS, |x| x.largo()));
        }
        match p.bucle {
            Some(b) if !self.sin_bucle && self.pos < b.1 as f64 => b,
            _ => (0, p.largo_cancion()),
        }
    }

    fn secuenciar(&mut self, n: usize) {
        if !self.tocando {
            return;
        }
        if self.cancion {
            let ins = self.ins.clone();
            for c in &ins.proyecto.clips {
                let Contenido::Automatizacion(i) = c.contenido else { continue };
                let (ini, fin) = (c.inicio as f64, (c.inicio + c.duracion) as f64);
                if self.pos < ini || self.pos >= fin || ins.proyecto.pistas_calladas[c.pista] {
                    continue;
                }
                let a = &ins.proyecto.automatizaciones[i];
                let Some(def) = a.destino.definicion(&ins.proyecto) else { continue };
                let v = def.de_normal(a.valor(self.pos - ini + c.desfase as f64));
                // El último valor se mantiene al salir del clip, hasta que se pare.
                match self.autos.iter().position(|x| x.0 == a.destino) {
                    Some(k) => self.autos[k].1 = v,
                    None if self.autos.len() < self.autos.capacity() => self.autos.push((a.destino, v)),
                    None => {}
                }
            }
        }
        let avance = self.avance();
        let (ini, fin) = if self.sin_fin { (0, u32::MAX) } else { self.region() };
        if self.pos >= fin as f64 && !self.sin_bucle {
            self.pos = ini as f64;
            self.proximo = ini;
        }
        for s in 0..n {
            while (self.proximo as f64) <= self.pos && self.proximo < fin {
                self.pulso(self.proximo, s);
                self.proximo += 1;
            }
            self.pos += avance;
            if self.pos >= fin as f64 {
                if self.sin_bucle {
                    self.tocando = false;
                    self.termino = true;
                    return;
                }
                self.pos = ini as f64 + (self.pos - fin as f64);
                self.proximo = ini;
            }
        }
    }

    /// Qué pistas suenan según los botones de silencio y solo.
    fn actualizar_audibles(&mut self) {
        let m = &self.ins.proyecto.mezcla;
        let hay_solo = m.iter().skip(1).any(|t| t.solo);
        for t in 1..PISTAS_MEZCLA {
            // Una pista en solo necesita que suene el grupo por el que pasa, y un grupo en solo,
            // las pistas que le llegan. Las salidas siempre van a un número mayor.
            let mut u = t;
            let mut camino = m[t].solo;
            while m[u].salida != 0 {
                u = m[u].salida;
                camino |= m[u].solo;
            }
            self.audible[t] = !m[t].silencio && (!hay_solo || camino);
        }
        if hay_solo {
            for t in 1..PISTAS_MEZCLA {
                if self.audible[t] && !m[t].silencio {
                    let s = m[t].salida;
                    if s != 0 {
                        self.audible[s] = !m[s].silencio;
                    }
                    for e in &m[t].envios {
                        self.audible[e.destino] = !m[e.destino].silencio;
                    }
                }
            }
        }
        self.audible[0] = !m[0].silencio;
    }

    /// Genera hasta `BLOQUE` muestras.
    pub fn bloque(&mut self, salida: &mut [[f32; 2]]) {
        let n = salida.len();
        debug_assert!(n <= BLOQUE);
        let inicio = self.pos;
        self.secuenciar(n);
        self.actualizar_audibles();
        let transporte = Transporte { tempo: self.tempo() as f64, negras: inicio / PPN as f64, muestra: inicio / self.avance(), tocando: self.tocando };
        let ins = self.ins.clone();
        let p = &ins.proyecto;
        for b in &mut self.pistas_buf {
            b[..n].fill([0.0; 2]);
        }

        let solo_canal = p.canales.iter().any(|c| c.solo);
        let mut sonando = 0;
        for (i, c) in p.canales.iter().enumerate().take(MAX_CANALES) {
            let vol = self.auto(Destino::CanalVolumen(i)).unwrap_or(c.volumen);
            let pan = self.auto(Destino::CanalPaneo(i)).unwrap_or(c.paneo);
            let abierto = !c.silencio && (!solo_canal || c.solo);
            let (l, r) = paneo(pan);
            let meta = if abierto { [vol * vol * l, vol * vol * r] } else { [0.0; 2] };
            let previa = std::mem::replace(&mut self.gan_canal[i], meta);
            let antes = if self.primero { meta } else { previa };
            if let Some(d) = &c.plugin {
                // Se procesa siempre: puede tener colas, arpegios o secuencias propias.
                let Some(p) = ins.plugins.get(&d.id) else { continue };
                sonando += self.eventos_de(d.id, n);
                self.autos_plugin.clear();
                for (a, v) in &self.autos {
                    if let Destino::CanalParam(k, j) = a
                        && *k == i
                    {
                        self.autos_plugin.push((*j as u32, *v as f64));
                    }
                }
                let buf = &mut self.canal_buf[..n];
                buf.fill([0.0; 2]);
                if !p.procesar(buf, &self.eventos, &self.autos_plugin, &transporte) {
                    for e in &self.eventos {
                        if self.atrasados.len() < self.atrasados.capacity() {
                            self.atrasados.push((d.id, Evento { espera: 0, ..*e }));
                        }
                    }
                }
                sanear(buf);
                subir(&self.tablero.pico_canal[i], mezclar(buf, &mut self.pistas_buf[c.pista], antes, meta));
                continue;
            }
            if !self.voces.iter().any(|v| v.activa && v.canal == i) {
                continue;
            }
            self.params.clear();
            self.params.extend_from_slice(&c.p);
            for (d, v) in &self.autos {
                if let Destino::CanalParam(k, j) = d
                    && *k == i
                    && let Some(x) = self.params.get_mut(*j)
                {
                    *x = *v;
                }
            }
            let buf = &mut self.canal_buf[..n];
            buf.fill([0.0; 2]);
            let muestra = ins.muestras.get(i).and_then(|m| m.as_deref());
            for v in self.voces.iter_mut().filter(|v| v.activa && v.canal == i) {
                v.generar(c.tipo, &self.params, muestra, self.fs, buf);
                sonando += 1;
            }
            let destino = &mut self.pistas_buf[c.pista];
            subir(&self.tablero.pico_canal[i], mezclar(buf, destino, antes, meta));
        }

        let avance = if self.tocando { self.avance() } else { 0.0 };
        let muestras_paso = (PASO as f64 / self.avance()) as f32;
        for t in (1..PISTAS_MEZCLA).chain([0]) {
            let pista = &p.mezcla[t];
            let mut buf = std::mem::take(&mut self.pistas_buf[t]);
            for r in 0..RANURAS {
                let (Some(e), Some(est)) = (&pista.efectos[r], &mut self.estados[t][r]) else { continue };
                if !e.activo || e.tipo != est.tipo {
                    continue;
                }
                if let Some(d) = &e.plugin {
                    let Some(p) = ins.plugins.get(&d.id) else { continue };
                    self.autos_plugin.clear();
                    for (a, v) in &self.autos {
                        if let Destino::EfectoParam(x, y, j) = a
                            && (*x, *y) == (t, r)
                        {
                            self.autos_plugin.push((*j as u32, *v as f64));
                        }
                    }
                    p.procesar(&mut buf[..n], &[], &self.autos_plugin, &transporte);
                    sanear(&mut buf[..n]);
                    continue;
                }
                self.params.clear();
                self.params.extend_from_slice(&e.p);
                for (d, v) in &self.autos {
                    if let Destino::EfectoParam(a, b, j) = d
                        && (*a, *b) == (t, r)
                        && let Some(x) = self.params.get_mut(*j)
                    {
                        *x = *v;
                    }
                }
                let cx = Contexto {
                    fs: self.fs,
                    muestras_paso,
                    paso: self.pos / PASO as f64 - avance * n as f64 / PASO as f64,
                    avance_paso: avance / PASO as f64,
                    laterales: &self.laterales,
                };
                est.procesar(&self.params, &cx, &mut buf[..n]);
            }
            let vol = self.auto(Destino::PistaVolumen(t)).unwrap_or(pista.volumen);
            let pan = self.auto(Destino::PistaPaneo(t)).unwrap_or(pista.paneo);
            let (l, r) = paneo(pan);
            // 0,8 en el control es ganancia 1.
            let g = if self.audible[t] { (vol / 0.8).powi(2) } else { 0.0 };
            let meta = [g * l, g * r];
            let previa = std::mem::replace(&mut self.gan_pista[t], meta);
            let antes = if self.primero { meta } else { previa };
            let mut pico = [0f32; 2];
            for (i, s) in buf[..n].iter_mut().enumerate() {
                let k = (i + 1) as f32 / n as f32;
                for c in 0..2 {
                    s[c] *= antes[c] + (meta[c] - antes[c]) * k;
                    if !s[c].is_finite() {
                        s[c] = 0.0;
                    }
                    pico[c] = pico[c].max(s[c].abs());
                }
            }
            subir(&self.tablero.picos[t][0], pico[0]);
            subir(&self.tablero.picos[t][1], pico[1]);
            if t == 0 {
                salida.copy_from_slice(&buf[..n]);
            } else {
                sumar(&buf[..n], &mut self.pistas_buf[pista.salida], 1.0);
                for e in &pista.envios {
                    sumar(&buf[..n], &mut self.pistas_buf[e.destino], e.nivel);
                }
            }
            self.laterales[t][..n].copy_from_slice(&buf[..n]);
            self.pistas_buf[t] = buf;
        }
        self.primero = false;
        self.extras(salida);

        let mut q = self.tablero.pos_alcance.load(Relaxed);
        for s in salida.iter() {
            self.tablero.alcance[q].store(((s[0] + s[1]) * 0.5).to_bits(), Relaxed);
            q = (q + 1) % LARGO_ALCANCE;
        }
        self.tablero.pos_alcance.store(q, Relaxed);
        self.tablero.posicion.store((self.pos as f32).to_bits(), Relaxed);
        self.tablero.tocando.store(self.tocando, Relaxed);
        self.tablero.voces.store(sonando, Relaxed);
    }

    /// Metrónomo y escucha previa: suenan después de la mezcla y no se exportan.
    fn extras(&mut self, salida: &mut [[f32; 2]]) {
        if self.clic.0 > 1e-3 {
            for s in salida.iter_mut() {
                self.clic.0 *= 1.0 - 90.0 / self.fs;
                // La fase sale de la envolvente: no hace falta guardarla.
                let t = -self.clic.0.ln() / 90.0;
                let v = (t * self.clic.1 * std::f32::consts::TAU).sin() * self.clic.0 * 0.3;
                s[0] += v;
                s[1] += v;
            }
        }
        if let Some((m, pos)) = &mut self.previa {
            let paso = m.fs as f64 / self.fs as f64;
            for s in salida.iter_mut() {
                let Some(d) = m.datos.get(*pos as usize) else { break };
                s[0] += d[0] * 0.6;
                s[1] += d[1] * 0.6;
                *pos += paso;
            }
            if *pos as usize >= m.datos.len()
                && let Some((m, _)) = self.previa.take()
            {
                self.botar(Basura::Muestra(m));
            }
        }
    }
}

/// Suma `de` en `a` con la ganancia yendo de `antes` a `meta`. Devuelve el pico.
fn mezclar(de: &[[f32; 2]], a: &mut [[f32; 2]], antes: [f32; 2], meta: [f32; 2]) -> f32 {
    let n = de.len() as f32;
    let mut pico = 0f32;
    for (i, (x, y)) in de.iter().zip(a).enumerate() {
        let k = (i + 1) as f32 / n;
        for c in 0..2 {
            let v = x[c] * (antes[c] + (meta[c] - antes[c]) * k);
            y[c] += v;
            pico = pico.max(v.abs());
        }
    }
    pico
}

/// Un plugin con problemas puede entregar valores imposibles, que dañarían toda la mezcla.
fn sanear(b: &mut [[f32; 2]]) {
    for v in b.iter_mut().flatten() {
        *v = if v.is_finite() { v.clamp(-16.0, 16.0) } else { 0.0 };
    }
}

fn sumar(de: &[[f32; 2]], a: &mut [[f32; 2]], g: f32) {
    for (x, y) in de.iter().zip(a) {
        y[0] += x[0] * g;
        y[1] += x[1] * g;
    }
}
