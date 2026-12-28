//! La aplicación: ventana, transporte, atajos, historial y conexión con el motor.

mod arreglo;
mod canales;
mod conexiones;
mod explorador;
mod grabar;
mod inspector;
mod mezclador;
mod piano;
mod plugins;
pub mod robot;
pub mod tema;

use crate::modelo::*;
use crate::motor::{efectos::EstadoEfecto, salida::Audio, *};
use crate::muestras::Banco;
use crate::{demo, exportar, midi};
use eframe::egui::{self, *};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, mpsc};
use tema::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Arriba {
    Arreglo,
    Piano,
    Conexiones,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Abajo {
    Canales,
    Mezclador,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Foco {
    Canal,
    Pista,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Herramienta {
    Dibujar,
    Seleccionar,
    Cortar,
}

/// Posición y zoom de un lienzo con tiempo en el eje horizontal.
#[derive(Clone, Copy)]
pub struct Vista {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

/// Lo que el usuario quería hacer cuando se le preguntó si guardar.
#[derive(Clone)]
enum Pendiente {
    Reemplazar(Box<Proyecto>, Option<PathBuf>),
    ElegirArchivo,
    Salir,
}

struct Exportacion {
    avance: Arc<AtomicU32>,
    fin: mpsc::Receiver<Result<String, String>>,
    prestados: Vec<Arc<crate::vst::Plugin>>,
}

pub struct App {
    pub proy: Proyecto,
    ruta: Option<PathBuf>,
    guardado: Proyecto,
    /// Última versión en el historial; cuando el usuario suelta el ratón se compara con `proy`.
    base: Proyecto,
    historia: Vec<Proyecto>,
    rehacer: Vec<Proyecto>,
    enviado: Option<Proyecto>,
    pub banco: Banco,
    audio: Result<Audio, String>,
    pub tablero: Arc<Tablero>,
    _midi: Vec<midir::MidiInputConnection<()>>,
    midi_entra: mpsc::Receiver<(bool, u8, f32)>,
    canal_midi: Arc<AtomicUsize>,
    /// Por aquí tocan los teclados MIDI; cambia si se elige otra tarjeta de sonido.
    ordenes_midi: Arc<std::sync::Mutex<Option<mpsc::SyncSender<Orden>>>>,
    nombres_midi: Vec<String>,

    pub arriba: Arriba,
    pub abajo: Abajo,
    pub foco: Foco,
    pub canal: usize,
    pub patron: usize,
    pub pista: usize,
    pub cancion: bool,
    metronomo: bool,
    grabando: bool,
    /// Notas que se están tocando a mano: tono → (pulso, fuerza).
    pulsadas: HashMap<u8, (u32, f32)>,
    octava: i32,
    pub herramienta: Herramienta,
    pub iman: u32,

    pub v_arreglo: Vista,
    pub v_piano: Vista,
    pub pincel: Contenido,
    pub sel_clips: BTreeSet<usize>,
    pub sel_notas: BTreeSet<usize>,
    copia_clips: Vec<Clip>,
    copia_notas: Vec<Nota>,
    arr: arreglo::Estado,
    pia: piano::Estado,
    exp: explorador::Estado,
    pub plug: plugins::Estado,
    grab: grabar::Estado,
    con: conexiones::Estado,
    editando_auto: Option<usize>,
    niveles: Vec<[f32; 2]>,
    niveles_canal: Vec<f32>,
    aviso: Option<(String, bool, f64)>,
    pendiente: Option<Pendiente>,
    salir: bool,
    ayuda: bool,
    exportando: Option<Exportacion>,
    pub robot: Option<robot::Robot>,
    /// Dónde quedó cada zona en pantalla; lo usa el robot de pruebas.
    pub zonas: HashMap<&'static str, Rect>,
}

const TECLAS: [(Key, i32); 29] = [
    (Key::Z, 0), (Key::S, 1), (Key::X, 2), (Key::D, 3), (Key::C, 4), (Key::V, 5), (Key::G, 6), (Key::B, 7), (Key::H, 8), (Key::N, 9), (Key::J, 10), (Key::M, 11),
    (Key::Q, 12), (Key::Num2, 13), (Key::W, 14), (Key::Num3, 15), (Key::E, 16), (Key::R, 17), (Key::Num5, 18), (Key::T, 19), (Key::Num6, 20), (Key::Y, 21), (Key::Num7, 22), (Key::U, 23),
    (Key::I, 24), (Key::Num9, 25), (Key::O, 26), (Key::Num0, 27), (Key::P, 28),
];

impl App {
    pub fn nueva(cc: &eframe::CreationContext, abrir: Option<PathBuf>, robot: Option<robot::Robot>) -> Self {
        aplicar(&cc.egui_ctx);
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let duena = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as _,
            Ok(RawWindowHandle::Xlib(h)) => h.window as usize as _,
            Ok(RawWindowHandle::Xcb(h)) => h.window.get() as usize as _,
            _ => std::ptr::null_mut(),
        };
        let mut aviso = None;
        let (proy, ruta) = match abrir.map(|r| (Proyecto::abrir(&r), r)) {
            Some((Ok(p), r)) => (p, Some(r)),
            Some((Err(e), _)) => {
                aviso = Some((e, true, 8.0));
                (demo::cancion(), None)
            }
            None => (demo::cancion(), None),
        };
        let tablero = Arc::new(Tablero::nuevo());
        let mut banco = Banco::default();
        let grab = grabar::Estado::nuevo(robot.is_none());
        let mut audio = Audio::abrir(grab.salida(), banco.instantanea(&proy), tablero.clone());
        if audio.is_err() && grab.salida().is_some() {
            // La tarjeta elegida no está conectada hoy: se usa la del sistema, sin olvidar la elección.
            audio = Audio::abrir(None, banco.instantanea(&proy), tablero.clone());
        }
        if let Err(e) = &audio {
            aviso = Some((format!("Sin audio: {e}. Puedes componer y exportar igual."), true, 12.0));
        }
        let canal_midi = Arc::new(AtomicUsize::new(0));
        let (midi_sale, midi_entra) = mpsc::channel();
        let mut conexiones = vec![];
        let mut nombres_midi = vec![];
        let ordenes_midi = Arc::new(std::sync::Mutex::new(audio.as_ref().ok().map(|a| a.ordenes.clone())));
        if let Ok(busca) = midir::MidiInput::new("Leito Studio")
        {
            for puerto in busca.ports() {
                let Ok(entrada) = midir::MidiInput::new("Leito Studio") else { continue };
                nombres_midi.push(busca.port_name(&puerto).unwrap_or_else(|_| "Teclado MIDI".into()));
                let (ordenes, canal, sale, ctx) = (ordenes_midi.clone(), canal_midi.clone(), midi_sale.clone(), cc.egui_ctx.clone());
                // La nota va directa al audio, sin esperar a que se dibuje la pantalla.
                let c = entrada.connect(
                    &puerto,
                    "entrada",
                    move |_, m, _| {
                        let [estado, tono, fuerza] = m else { return };
                        let canal = canal.load(Relaxed);
                        let (enciende, f) = match estado & 0xf0 {
                            0x90 if *fuerza > 0 => (true, *fuerza as f32 / 127.0),
                            0x80 | 0x90 => (false, 0.0),
                            _ => return,
                        };
                        let Some(ordenes) = ordenes.lock().unwrap().clone() else { return };
                        let _ = ordenes.try_send(if enciende { Orden::NotaOn { canal, tono: *tono, fuerza: f } } else { Orden::NotaOff { canal, tono: *tono } });
                        let _ = sale.send((enciende, *tono, f));
                        ctx.request_repaint();
                    },
                    (),
                );
                conexiones.extend(c.ok());
            }
        }
        let app = App {
            guardado: proy.clone(),
            base: proy.clone(),
            proy,
            ruta,
            historia: vec![],
            rehacer: vec![],
            enviado: None,
            banco,
            audio,
            tablero,
            _midi: conexiones,
            midi_entra,
            canal_midi,
            ordenes_midi,
            nombres_midi,
            arriba: Arriba::Arreglo,
            abajo: Abajo::Canales,
            foco: Foco::Canal,
            canal: 0,
            patron: 0,
            pista: 0,
            cancion: true,
            metronomo: false,
            grabando: false,
            pulsadas: HashMap::new(),
            octava: 4,
            herramienta: Herramienta::Dibujar,
            iman: PASO,
            v_arreglo: Vista { x: 0.0, y: 0.0, zoom: 0.075 },
            v_piano: Vista { x: 0.0, y: 480.0, zoom: 0.6 },
            pincel: Contenido::Patron(0),
            sel_clips: BTreeSet::new(),
            sel_notas: BTreeSet::new(),
            copia_clips: vec![],
            copia_notas: vec![],
            arr: Default::default(),
            pia: Default::default(),
            exp: Default::default(),
            plug: plugins::Estado::nuevo(duena, robot.is_none()),
            grab,
            con: conexiones::Estado::nuevo(robot.is_some()),
            editando_auto: None,
            niveles: vec![[0.0; 2]; PISTAS_MEZCLA],
            niveles_canal: vec![0.0; MAX_CANALES],
            aviso,
            pendiente: None,
            salir: false,
            ayuda: false,
            exportando: None,
            robot,
            zonas: HashMap::new(),
        };
        app.mandar(Orden::ModoCancion(true));
        app
    }

    pub fn mandar(&self, o: Orden) -> bool {
        self.audio.as_ref().is_ok_and(|a| a.ordenes.try_send(o).is_ok())
    }

    pub fn avisar(&mut self, texto: impl Into<String>, error: bool) {
        self.aviso = Some((texto.into(), error, if error { 9.0 } else { 4.0 }));
    }

    pub fn tocando(&self) -> bool {
        self.tablero.tocando.load(Relaxed)
    }

    pub fn posicion(&self) -> f32 {
        leer(&self.tablero.posicion)
    }

    /// Le pasa al motor la versión actual, con los estados de los efectos nuevos ya creados.
    fn sincronizar(&mut self) {
        if self.enviado.as_ref() == Some(&self.proy) {
            return;
        }
        // Aunque no haya audio: los plugins se pueden configurar y exportar igual.
        let fs = self.fs();
        let t = std::time::Instant::now();
        let plugins = self.plug.estante.ajustar(&self.proy, fs);
        if self.robot.is_some() && t.elapsed().as_millis() > 100 {
            println!("      abrir plugins tomó {:?}", t.elapsed());
        }
        if self.enviado.is_none() {
            // Recién abierto el proyecto: mejor decirlo que dejar canales mudos.
            let mut faltan: Vec<_> = self.proy.plugins().filter(|d| !plugins.contains_key(&d.id)).map(|d| d.ficha.nombre.clone()).collect();
            faltan.dedup();
            if !faltan.is_empty() {
                self.avisar(format!("No se pudo abrir: {}. Esas partes no suenan.", faltan.join(", ")), true);
            }
        }
        let Ok(a) = &self.audio else {
            self.enviado = Some(self.proy.clone());
            return;
        };
        let mut nuevos: EfectosNuevos = vec![];
        for t in 0..PISTAS_MEZCLA {
            for r in 0..RANURAS {
                let ahora = self.proy.mezcla[t].efectos[r].as_ref().map(|e| e.tipo);
                let antes = self.enviado.as_ref().and_then(|p| p.mezcla[t].efectos[r].as_ref().map(|e| e.tipo));
                if ahora != antes || self.enviado.is_none() {
                    nuevos.push((t, r, ahora.map(|k| Box::new(EstadoEfecto::nuevo(k, a.fs)))));
                }
            }
        }
        let ins = self.banco.con_plugins(&self.proy, plugins);
        if a.ordenes.try_send(Orden::Proyecto(ins, nuevos)).is_ok() {
            self.enviado = Some(self.proy.clone());
        }
    }

    fn historial(&mut self, ctx: &egui::Context) {
        // Todo un arrastre cuenta como un solo cambio.
        if ctx.input(|i| i.pointer.any_down()) || self.proy == self.base {
            return;
        }
        self.historia.push(std::mem::replace(&mut self.base, self.proy.clone()));
        self.rehacer.clear();
        if self.historia.len() > 200 {
            self.historia.remove(0);
        }
    }

    fn mover_historial(&mut self, atras: bool) {
        let (de, a) = if atras { (&mut self.historia, &mut self.rehacer) } else { (&mut self.rehacer, &mut self.historia) };
        if let Some(p) = de.pop() {
            a.push(std::mem::replace(&mut self.proy, p));
            self.base = self.proy.clone();
            self.ajustar_seleccion();
        }
    }

    /// Las selecciones guardan posiciones: después de borrar o deshacer pueden sobrar.
    fn ajustar_seleccion(&mut self) {
        self.canal = self.canal.min(self.proy.canales.len().saturating_sub(1));
        if self.patron >= self.proy.patrones.len() {
            self.elegir_patron(self.proy.patrones.len() - 1);
        }
        self.sel_clips.clear();
        self.sel_notas.clear();
        self.arr = Default::default();
        self.pia.soltar();
        let existe = match self.pincel {
            Contenido::Patron(i) => i < self.proy.patrones.len(),
            Contenido::Audio(i) => i < self.proy.canales.len(),
            Contenido::Automatizacion(i) => i < self.proy.automatizaciones.len(),
        };
        if !existe {
            self.pincel = Contenido::Patron(self.patron);
        }
        self.editando_auto = self.editando_auto.filter(|i| *i < self.proy.automatizaciones.len());
    }

    pub fn elegir_patron(&mut self, i: usize) {
        self.patron = i;
        self.pincel = Contenido::Patron(i);
        self.sel_notas.clear();
        self.mandar(Orden::Patron(i));
    }

    pub fn elegir_canal(&mut self, i: usize) {
        if self.canal != i {
            self.sel_notas.clear();
        }
        self.canal = i;
        self.foco = Foco::Canal;
        self.canal_midi.store(i, Relaxed);
    }

    pub fn poner_modo(&mut self, cancion: bool) {
        self.cancion = cancion;
        self.mandar(Orden::ModoCancion(cancion));
    }

    pub fn alternar(&mut self) {
        self.mandar(if self.tocando() { Orden::Parar } else { Orden::Tocar });
        self.cerrar_grabadas();
    }

    pub fn nota_on(&mut self, tono: u8, fuerza: f32) {
        self.mandar(Orden::NotaOn { canal: self.canal, tono, fuerza });
        self.anotar(true, tono, fuerza);
    }

    pub fn nota_off(&mut self, tono: u8) {
        self.mandar(Orden::NotaOff { canal: self.canal, tono });
        self.anotar(false, tono, 0.0);
    }

    /// Registra lo tocado a mano; si se está grabando, queda escrito en el patrón.
    fn anotar(&mut self, enciende: bool, tono: u8, fuerza: f32) {
        let ahora = self.posicion() as u32;
        if enciende {
            self.pulsadas.insert(tono, (ahora, fuerza));
            return;
        }
        let Some((ini, fuerza)) = self.pulsadas.remove(&tono) else { return };
        if !(self.grabando && self.tocando() && !self.cancion) {
            return;
        }
        let p = &mut self.proy.patrones[self.patron];
        let largo = p.largo();
        // Si la nota cruza el final del patrón, dura hasta donde se soltó en la vuelta siguiente.
        let duracion = (if ahora >= ini { ahora - ini } else { ahora + largo - ini }).max(PASO / 2);
        let iman = self.iman.max(1);
        let inicio = (ini + iman / 2) / iman * iman % largo;
        if let Some(n) = p.notas.get_mut(self.canal) {
            n.push(Nota { inicio, duracion, tono, fuerza });
        }
    }

    fn cerrar_grabadas(&mut self) {
        for t in self.pulsadas.keys().copied().collect::<Vec<_>>() {
            self.nota_off(t);
        }
    }

    pub fn automatizar(&mut self, destino: Destino) {
        let Some(def) = destino.definicion(&self.proy) else { return };
        let mut nombre = destino.nombre(&self.proy);
        let mut v = def.a_normal(destino.valor(&self.proy).unwrap_or(def.defecto));
        if let (Some(d), Destino::CanalParam(_, k) | Destino::EfectoParam(_, _, k)) = (destino.plugin(&self.proy), destino)
            && let Some(p) = self.plug.estante.vivo(d.id)
        {
            v = p.valor(k as u32).clamp(0.0, 1.0) as f32;
            if let Some(x) = p.params().iter().find(|x| x.id == k as u32) {
                nombre = format!("{} · {}", d.ficha.nombre, x.nombre);
            }
        }
        let i = self.proy.automatizaciones.len();
        self.proy.automatizaciones.push(Automatizacion { nombre, destino, puntos: vec![(0, v), (4 * COMPAS, v)] });
        let inicio = if self.cancion { self.posicion() as u32 / COMPAS * COMPAS } else { 0 };
        let (a, b) = (inicio, inicio + 4 * COMPAS);
        let libre = |t: &usize| !self.proy.clips.iter().any(|c| c.pista == *t && c.inicio < b && c.inicio + c.duracion > a);
        let pista = (0..PISTAS_ARREGLO).rev().find(|t| libre(t) && (*t == 0 || !libre(&(t - 1)))).unwrap_or(PISTAS_ARREGLO - 1);
        self.proy.clips.push(Clip { pista, inicio, duracion: 4 * COMPAS, desfase: 0, contenido: Contenido::Automatizacion(i) });
        self.arriba = Arriba::Arreglo;
        self.editando_auto = Some(i);
        self.avisar("Automatización creada: dibuja la curva. Suena en modo canción.", false);
    }

    // ---------- Archivos ----------

    fn sin_guardar(&self) -> bool {
        self.proy != self.guardado || self.plug.estante.tocado()
    }

    fn pedir(&mut self, p: Pendiente) {
        if self.sin_guardar() {
            self.pendiente = Some(p);
        } else {
            self.cumplir(p);
        }
    }

    fn cumplir(&mut self, p: Pendiente) {
        match p {
            Pendiente::Reemplazar(p, ruta) => self.reemplazar(*p, ruta),
            Pendiente::ElegirArchivo => {
                if let Some(r) = rfd::FileDialog::new().add_filter("Proyecto de Leito Studio", &EXTENSIONES).pick_file() {
                    match Proyecto::abrir(&r) {
                        Ok(p) => self.reemplazar(p, Some(r)),
                        Err(e) => self.avisar(e, true),
                    }
                }
            }
            Pendiente::Salir => self.salir = true,
        }
    }

    pub fn reemplazar(&mut self, p: Proyecto, ruta: Option<PathBuf>) {
        self.cancelar_grabacion();
        self.mandar(Orden::Parar);
        self.mandar(Orden::Panico);
        // Los plugins del proyecto anterior no sirven, ni siquiera si es el mismo archivo.
        self.plug.estante.vaciar();
        self.enviado = None;
        self.guardado = p.clone();
        self.base = p.clone();
        self.proy = p;
        self.ruta = ruta;
        self.historia.clear();
        self.rehacer.clear();
        self.editando_auto = None;
        self.elegir_patron(0);
        self.elegir_canal(0);
        self.ajustar_seleccion();
        let faltan: Vec<_> = self.proy.canales.iter().filter(|c| !c.ruta_muestra.is_empty()).filter(|c| self.banco.pedir(&c.ruta_muestra).is_err()).map(|c| c.nombre.clone()).collect();
        if !faltan.is_empty() {
            self.avisar(format!("No se encontró el audio de: {}", faltan.join(", ")), true);
        }
    }

    fn guardar(&mut self, como: bool) -> bool {
        let ruta = match (&self.ruta, como) {
            (Some(r), false) => Some(r.clone()),
            _ => rfd::FileDialog::new().add_filter("Proyecto de Leito Studio", &["leito"]).set_file_name(format!("{}.leito", self.proy.nombre)).save_file(),
        };
        let Some(elegida) = ruta else { return false };
        let ruta = con_extension(elegida.clone());
        if ruta != elegida && ruta.exists() {
            // La ventana del sistema preguntó por el nombre sin extensión: este archivo no se confirmó.
            self.avisar(format!("Ya existe {}. Elige otro nombre.", ruta.display()), true);
            return false;
        }
        if let Some(n) = ruta.file_stem() {
            self.proy.nombre = n.to_string_lossy().to_string();
        }
        // Lo que cambió dentro de los plugins no cuenta como un paso para deshacer.
        let igual = self.base == self.proy;
        self.plug.estante.capturar(&mut self.proy);
        if igual {
            self.base = self.proy.clone();
        }
        match self.proy.guardar(&ruta) {
            Ok(()) => {
                self.guardado = self.proy.clone();
                self.avisar(format!("Guardado en {}", ruta.display()), false);
                self.ruta = Some(ruta);
                true
            }
            Err(e) => {
                self.avisar(format!("No se pudo guardar: {e}"), true);
                false
            }
        }
    }

    fn exportar(&mut self, separadas: bool) {
        if self.proy.clips.is_empty() {
            return self.avisar("El arreglo está vacío: pon algún patrón en la canción antes de exportar.", true);
        }
        let Some(ruta) = rfd::FileDialog::new().add_filter("Audio WAV", &["wav"]).set_file_name(format!("{}.wav", self.proy.nombre)).save_file() else { return };
        // Con otro juego de plugins, para que se pueda seguir tocando mientras exporta.
        let copias = match self.plug.estante.copias(&self.proy, exportar::FS as f32) {
            Ok(c) => c,
            Err(e) => return self.avisar(format!("No se puede exportar: {e}"), true),
        };
        let prestados: Vec<_> = copias.values().cloned().collect();
        let ins = self.banco.con_plugins(&self.proy, copias);
        let avance = Arc::new(AtomicU32::new(0));
        let (envia, fin) = mpsc::channel();
        let a = avance.clone();
        std::thread::spawn(move || {
            let r = if separadas {
                exportar::pistas_separadas(&ins, &ruta, &a).map(|n| format!("{n} pistas exportadas junto a {}", ruta.display()))
            } else {
                exportar::escribir_wav(&ruta, &exportar::renderizar(ins, Some(&a))).map(|_| format!("Exportado: {}", ruta.display()))
            };
            let _ = envia.send(r);
        });
        self.exportando = Some(Exportacion { avance, fin, prestados });
    }

    fn menu_archivo(&mut self, ui: &mut Ui) {
        let archivo = ui.menu_button("Archivo", |ui| {
            ui.set_min_width(230.0);
            let opcion = |ui: &mut Ui, t: &str, atajo: &str| ui.add(Button::new(t).shortcut_text(atajo)).clicked();
            if opcion(ui, "Nuevo con batería básica", "Ctrl+N") {
                self.pedir(Pendiente::Reemplazar(Box::new(demo::plantilla()), None));
            }
            if opcion(ui, "Nuevo vacío", "") {
                self.pedir(Pendiente::Reemplazar(Box::new(Proyecto::vacio()), None));
            }
            let sub = ui.menu_button("Ejemplos", |ui| {
                ui.set_min_width(270.0);
                for (i, (t, estilo, hacer)) in demo::EJEMPLOS.iter().enumerate() {
                    let r = ui.add(Button::new(*t).shortcut_text(*estilo));
                    if i + 1 == demo::EJEMPLOS.len() {
                        self.zonas.insert("ultimo ejemplo", r.rect);
                    }
                    if r.clicked() {
                        self.pedir(Pendiente::Reemplazar(Box::new(hacer()), None));
                    }
                }
            });
            self.zonas.insert("ejemplos", sub.response.rect);
            ui.separator();
            if opcion(ui, "Abrir…", "Ctrl+O") {
                self.pedir(Pendiente::ElegirArchivo);
            }
            if opcion(ui, "Guardar", "Ctrl+S") {
                self.guardar(false);
            }
            if opcion(ui, "Guardar como…", "Ctrl+Mayús+S") {
                self.guardar(true);
            }
            ui.separator();
            if opcion(ui, "Importar MIDI…", "")
                && let Some(r) = rfd::FileDialog::new().add_filter("MIDI", &["mid", "midi"]).pick_file()
            {
                match std::fs::read(&r).map_err(|e| e.to_string()).and_then(|d| midi::leer(&d)) {
                    Ok(m) => {
                        let i = midi::agregar(&mut self.proy, m);
                        self.elegir_patron(i);
                        self.avisar("MIDI importado como patrón nuevo", false);
                    }
                    Err(e) => self.avisar(e, true),
                }
            }
            if opcion(ui, "Exportar canción a WAV…", "Ctrl+R") {
                self.exportar(false);
            }
            if opcion(ui, "Exportar pistas separadas…", "") {
                self.exportar(true);
            }
            if opcion(ui, "Exportar MIDI…", "")
                && let Some(r) = rfd::FileDialog::new().add_filter("MIDI", &["mid"]).set_file_name(format!("{}.mid", self.proy.nombre)).save_file()
            {
                match std::fs::write(&r, midi::escribir(&self.proy)) {
                    Ok(()) => self.avisar("MIDI exportado", false),
                    Err(e) => self.avisar(e.to_string(), true),
                }
            }
        });
        self.zonas.insert("archivo", archivo.response.rect);
        if ui.button("Ayuda").clicked() {
            self.ayuda = !self.ayuda;
        }
        self.boton_audio(ui);
    }

    // ---------- Transporte ----------

    fn transporte(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.set_height(34.0);
            self.menu_archivo(ui);
            ui.separator();
            if icono(ui, Icono::Deshacer, false, MOSTAZA, "Deshacer (Ctrl+Z)").clicked() {
                self.mover_historial(true);
            }
            if icono(ui, Icono::Rehacer, false, MOSTAZA, "Rehacer (Ctrl+Y)").clicked() {
                self.mover_historial(false);
            }
            ui.separator();
            for (t, c) in [("Patrón", false), ("Canción", true)] {
                if ui.selectable_label(self.cancion == c, t).clicked() {
                    self.poner_modo(c);
                }
            }
            let tocando = self.tocando();
            let r = icono(ui, if tocando { Icono::Parar } else { Icono::Tocar }, tocando, VERDE, "Tocar o parar (Espacio)");
            self.zonas.insert("tocar", r.rect);
            if r.clicked() {
                self.alternar();
            }
            if icono(ui, Icono::Grabar, self.grabando, CORAL, "Grabar lo que toques en el patrón").clicked() {
                self.grabando = !self.grabando;
                if self.grabando {
                    self.poner_modo(false);
                    self.avisar("Grabación lista: pulsa Espacio y toca con el teclado o un controlador MIDI", false);
                }
            }
            if icono(ui, Icono::Metronomo, self.metronomo, MOSTAZA, "Metrónomo").clicked() {
                self.metronomo = !self.metronomo;
                self.mandar(Orden::Metronomo(self.metronomo));
            }
            ui.add(DragValue::new(&mut self.proy.tempo).range(40.0..=240.0).speed(0.2).fixed_decimals(1).suffix(" ppm")).on_hover_text("Tempo");
            ui.label(RichText::new("Balanceo").size(10.5).color(TENUE));
            let def = crate::parametros::DefParam::lineal("Balanceo", 0.0, 1.0, 0.0, "");
            perilla_sola(ui, &mut self.proy.balanceo, &def, MOSTAZA, 10.0, false);
            ui.separator();
            let pos = self.posicion() as u32;
            let seg = self.posicion() / PPN as f32 * 60.0 / self.proy.tempo;
            ui.label(RichText::new(format!("{:>3}:{:02}", pos / COMPAS + 1, pos % COMPAS / PASO + 1)).monospace().size(19.0).color(MOSTAZA)).on_hover_text("Compás y paso");
            ui.label(RichText::new(format!("{:02}:{:04.1}", (seg / 60.0) as u32, seg % 60.0)).monospace().size(12.0).color(TENUE));
            ui.separator();
            let mut elegido = self.patron;
            ComboBox::from_id_salt("patron").width(150.0).selected_text(self.proy.patrones[self.patron].nombre.clone()).show_ui(ui, |ui| {
                for (i, p) in self.proy.patrones.iter().enumerate() {
                    ui.selectable_value(&mut elegido, i, &p.nombre);
                }
            });
            if elegido != self.patron {
                self.elegir_patron(elegido);
            }
            if ui.button("+").on_hover_text("Patrón nuevo").clicked() {
                let i = self.proy.nuevo_patron();
                self.elegir_patron(i);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.alcance(ui);
                let carga = leer(&self.tablero.carga);
                ui.label(RichText::new(format!("CPU {:.0}%\n{} voces", carga * 100.0, self.tablero.voces.load(Relaxed))).size(10.0).color(if carga > 0.7 { CORAL } else { TENUE }));
            });
        });
    }

    /// Dibuja la onda que está saliendo, enganchada a un cruce por cero para que no tiemble.
    fn alcance(&self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(130.0, 30.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 3, FONDO);
        let q = self.tablero.pos_alcance.load(Relaxed);
        let m = |i: usize| leer(&self.tablero.alcance[(q + i) % LARGO_ALCANCE]);
        let ini = (1..LARGO_ALCANCE / 2).find(|i| m(*i - 1) < 0.0 && m(*i) >= 0.0).unwrap_or(0);
        let n = rect.width() as usize;
        let pts = (0..n).map(|x| pos2(rect.left() + x as f32, rect.center().y - m(ini + x * 7).clamp(-1.0, 1.0) * 14.0)).collect();
        p.line(pts, Stroke::new(1.2, VERDE));
    }

    // ---------- Atajos ----------

    fn atajos(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() || self.pendiente.is_some() {
            return;
        }
        let ctrl = Modifiers::COMMAND;
        let tecla = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if tecla(ctrl | Modifiers::SHIFT, Key::Z) || tecla(ctrl, Key::Y) {
            self.mover_historial(false);
        }
        if tecla(ctrl, Key::Z) {
            self.mover_historial(true);
        }
        if tecla(ctrl | Modifiers::SHIFT, Key::S) {
            self.guardar(true);
        }
        if tecla(ctrl, Key::S) {
            self.guardar(false);
        }
        if tecla(ctrl, Key::O) {
            self.pedir(Pendiente::ElegirArchivo);
        }
        if tecla(ctrl, Key::N) {
            self.pedir(Pendiente::Reemplazar(Box::new(demo::plantilla()), None));
        }
        if tecla(ctrl, Key::R) {
            self.exportar(false);
        }
        if tecla(Modifiers::NONE, Key::Space) {
            self.alternar();
        }
        if tecla(Modifiers::NONE, Key::F8) {
            self.alternar_grabacion();
        }
        for (k, f) in [(Key::F5, 0), (Key::F6, 1), (Key::F7, 2), (Key::F9, 3), (Key::F10, 4)] {
            if tecla(Modifiers::NONE, k) {
                match f {
                    0 => self.arriba = Arriba::Arreglo,
                    1 => self.abajo = Abajo::Canales,
                    2 => self.arriba = Arriba::Piano,
                    4 => self.arriba = Arriba::Conexiones,
                    _ => self.abajo = Abajo::Mezclador,
                }
            }
        }
        if tecla(Modifiers::NONE, Key::PageUp) {
            self.octava = (self.octava + 1).min(7);
        }
        if tecla(Modifiers::NONE, Key::PageDown) {
            self.octava = (self.octava - 1).max(1);
        }
        // El sistema entrega copiar y pegar como eventos, no como teclas.
        let (mut copiar, mut cortar, mut pegar) = (false, false, false);
        ctx.input(|i| {
            for e in &i.events {
                match e {
                    Event::Copy => copiar = true,
                    Event::Cut => cortar = true,
                    Event::Paste(_) => pegar = true,
                    Event::Key { key: Key::V, pressed: true, modifiers, .. } if modifiers.command => pegar = true,
                    _ => {}
                }
            }
        });
        let borrar = tecla(Modifiers::NONE, Key::Delete) || tecla(Modifiers::NONE, Key::Backspace);
        let todo = tecla(ctrl, Key::A);
        let duplicar = tecla(ctrl, Key::D);
        let e = Edicion { copiar: copiar || cortar, borrar: borrar || cortar, pegar, todo, duplicar };
        match self.arriba {
            Arriba::Arreglo => self.editar_clips(e),
            Arriba::Piano => self.editar_notas(e),
            Arriba::Conexiones if e.borrar => self.soltar_elegido(),
            Arriba::Conexiones => {}
        }

        // El teclado del computador como piano.
        let eventos: Vec<(u8, bool)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::Key { key, pressed, repeat: false, modifiers, .. } if !modifiers.command && !modifiers.alt => {
                        TECLAS.iter().find(|t| t.0 == *key).map(|t| ((self.octava * 12 + 12 + t.1).clamp(0, 127) as u8, *pressed))
                    }
                    _ => None,
                })
                .collect()
        });
        for (tono, abajo) in eventos {
            if abajo { self.nota_on(tono, 0.85) } else { self.nota_off(tono) }
        }
    }

    // ---------- Ventanas ----------

    fn ventanas(&mut self, ctx: &egui::Context) {
        self.ventana_audio(ctx);
        if let Some(i) = self.editando_auto {
            let mut abierta = true;
            Window::new("Automatización").open(&mut abierta).default_size([620.0, 260.0]).default_pos([330.0, 150.0]).show(ctx, |ui| self.editor_auto(ui, i));
            if !abierta {
                self.editando_auto = None;
            }
        }
        if let Some(p) = self.pendiente.clone() {
            Modal::new(egui::Id::unique("sin_guardar")).show(ctx, |ui| {
                ui.set_width(330.0);
                ui.heading("Hay cambios sin guardar");
                ui.label(format!("¿Guardar los cambios de «{}» antes de seguir?", self.proy.nombre));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Guardar").clicked() && self.guardar(false) {
                        self.pendiente = None;
                        self.cumplir(p.clone());
                    }
                    if ui.button("No guardar").clicked() {
                        self.pendiente = None;
                        self.cumplir(p.clone());
                    }
                    if ui.button("Cancelar").clicked() {
                        self.pendiente = None;
                    }
                });
            });
        }
        if let Some(e) = &self.exportando {
            let v = leer(&e.avance);
            Window::new("Exportando").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                ui.add(ProgressBar::new(v).desired_width(280.0).show_percentage());
            });
            if let Ok(r) = e.fin.try_recv() {
                let prestados = self.exportando.take().map_or(vec![], |e| e.prestados);
                self.plug.estante.jubilar(prestados);
                match r {
                    Ok(t) => self.avisar(t, false),
                    Err(t) => self.avisar(format!("No se pudo exportar: {t}"), true),
                }
            }
        }
        let equipo = self.audio.as_ref().map_or("sin audio".into(), |a| format!("{} a {:.0} Hz", a.equipo, a.fs));
        let midi = if self.nombres_midi.is_empty() { "ninguno (conéctalo antes de abrir el programa)".into() } else { self.nombres_midi.join(", ") };
        Window::new("Ayuda").open(&mut self.ayuda).default_width(560.0).show(ctx, |ui| {
            Grid::new("ayuda").num_columns(2).spacing([18.0, 5.0]).show(ui, |ui| {
                for (a, b) in [
                    ("Espacio", "Tocar o parar"),
                    ("F5 / F7 / F10", "Arreglo / piano / conexiones"),
                    ("F6 / F9", "Canales / mezclador"),
                    ("F8", "Grabar la entrada de audio, o terminar"),
                    ("Z a M, Q a P", "Tocar notas; RePág y AvPág cambian la octava"),
                    ("Clic / clic derecho", "Poner / borrar pasos, notas y clips"),
                    ("Arrastrar el borde", "Cambiar la duración de una nota o un clip"),
                    ("Ctrl + arrastrar", "Seleccionar varios"),
                    ("Ctrl + C, X, V, D, A", "Copiar, cortar, pegar, duplicar, todo"),
                    ("Rueda, Mayús, Ctrl", "Desplazar, de lado, acercar"),
                    ("Mayús + arrastrar en la regla", "Marcar la región que se repite"),
                    ("Perillas", "Arrastra; Mayús afina; doble clic restablece; clic derecho automatiza"),
                ] {
                    ui.label(RichText::new(a).color(MOSTAZA));
                    ui.label(b);
                    ui.end_row();
                }
                ui.label(RichText::new("Salida de audio").color(MOSTAZA));
                ui.label(equipo);
                ui.end_row();
                ui.label(RichText::new("Teclados MIDI").color(MOSTAZA));
                ui.label(midi);
                ui.end_row();
            });
        });
        if let Some((t, error, queda)) = &mut self.aviso {
            // `stable_dt` cuenta 1/60 s aunque la ventana esté quieta y se dibuje cada 250 ms.
            *queda -= ctx.input(|i| i.unstable_dt) as f64;
            Area::new(egui::Id::unique("aviso")).default_width(560.0).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0)).order(Order::Foreground).interactable(false).show(ctx, |ui| {
                Frame::new().fill(PANEL2).stroke(Stroke::new(1.0, if *error { CORAL } else { VERDE })).corner_radius(6).inner_margin(10).show(ui, |ui| {
                    let ancho = ui.painter().layout_no_wrap(t.clone(), TextStyle::Body.resolve(ui.style()), TEXTO).size().x;
                    ui.set_width((ancho + 2.0).min(560.0));
                    ui.label(t.as_str());
                });
            });
            if *queda <= 0.0 {
                self.aviso = None;
            }
        }
    }

    fn pestanas(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (t, a, k) in [("Arreglo", Arriba::Arreglo, "F5"), ("Piano", Arriba::Piano, "F7"), ("Conexiones", Arriba::Conexiones, "F10")] {
                if ui.selectable_label(self.arriba == a, t).on_hover_text(k).clicked() {
                    self.arriba = a;
                }
            }
            ui.separator();
            if self.arriba == Arriba::Conexiones {
                return self.barra_conexiones(ui);
            }
            for (i, h, t) in [(Icono::Lapiz, Herramienta::Dibujar, "Dibujar"), (Icono::Marco, Herramienta::Seleccionar, "Seleccionar"), (Icono::Tijera, Herramienta::Cortar, "Cortar en dos")] {
                if icono(ui, i, self.herramienta == h, MOSTAZA, t).clicked() {
                    self.herramienta = h;
                }
            }
            ui.label(RichText::new("Imán").size(10.5).color(TENUE));
            let opciones = [(1, "Libre"), (PASO / 4, "1/64"), (PASO / 2, "1/32"), (PPN / 6, "Tresillo"), (PASO, "Paso"), (PASO * 2, "1/8"), (PPN, "Pulso"), (COMPAS, "Compás")];
            ComboBox::from_id_salt("iman").width(74.0).selected_text(opciones.iter().find(|o| o.0 == self.iman).map_or("Paso", |o| o.1)).show_ui(ui, |ui| {
                for (v, t) in opciones {
                    ui.selectable_value(&mut self.iman, v, t);
                }
            });
            ui.separator();
            if self.arriba == Arriba::Arreglo { self.barra_arreglo(ui) } else { self.barra_piano(ui) }
        });
    }
}

#[derive(Clone, Copy)]
pub struct Edicion {
    pub copiar: bool,
    pub borrar: bool,
    pub pegar: bool,
    pub todo: bool,
    pub duplicar: bool,
}

/// Rueda y zoom de un lienzo. `alto` es el alto total del contenido.
pub fn navegar(ui: &Ui, r: &Response, v: &mut Vista, alto: f32) {
    if let Some(p) = r.hover_pos() {
        let (d, z, mayus) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.modifiers.shift));
        if z != 1.0 {
            // El punto bajo el cursor se queda quieto al acercar.
            let t = v.x + (p.x - r.rect.left()) / v.zoom;
            v.zoom = (v.zoom * z).clamp(0.008, 6.0);
            v.x = t - (p.x - r.rect.left()) / v.zoom;
        }
        if mayus && d.x == 0.0 {
            v.x -= d.y / v.zoom;
        } else {
            v.x -= d.x / v.zoom;
            v.y -= d.y;
        }
    }
    if r.dragged_by(PointerButton::Middle) {
        v.x -= r.drag_delta().x / v.zoom;
        v.y -= r.drag_delta().y;
    }
    v.x = v.x.max(0.0);
    v.y = v.y.clamp(0.0, (alto - r.rect.height()).max(0.0));
}

/// Líneas verticales de compás, pulso y paso, según lo que quepa.
pub fn rejilla(p: &Painter, r: Rect, v: &Vista, fin: Option<u32>) {
    let paso = [PASO, PPN, COMPAS, COMPAS * 4].into_iter().find(|t| *t as f32 * v.zoom >= 10.0).unwrap_or(COMPAS * 16);
    let mut t = (v.x as u32) / paso * paso;
    loop {
        let x = r.left() + (t as f32 - v.x) * v.zoom;
        if x > r.right() {
            break;
        }
        if x >= r.left() {
            p.vline(x, r.y_range(), Stroke::new(1.0, if t % COMPAS == 0 { LINEA2 } else { LINEA }));
        }
        t += paso;
    }
    if let Some(f) = fin {
        let x = r.left() + (f as f32 - v.x) * v.zoom;
        if x < r.right() {
            p.rect_filled(Rect::from_min_max(pos2(x.max(r.left()), r.top()), r.max), 0, Color32::from_black_alpha(90));
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, crudo: &mut egui::RawInput) {
        robot::intervenir(self, ctx, crudo);
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Ok(a) = &self.audio {
            a.limpiar();
        }
        for (enciende, tono, f) in self.midi_entra.try_iter().collect::<Vec<_>>() {
            self.anotar(enciende, tono, f);
        }
        let dt = ctx.input(|i| i.unstable_dt).min(0.3);
        let baja = 0.02f32.powf(dt);
        for (n, p) in self.niveles.iter_mut().zip(&self.tablero.picos) {
            for c in 0..2 {
                n[c] = f32::from_bits(p[c].swap(0, Relaxed)).max(n[c] * baja);
            }
        }
        for (n, p) in self.niveles_canal.iter_mut().zip(&self.tablero.pico_canal) {
            *n = f32::from_bits(p.swap(0, Relaxed)).max(*n * baja);
        }
        // Archivos soltados sobre la ventana.
        let soltados: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for r in soltados {
            self.soltar_archivo(r);
        }

        self.atender_plugins();
        self.vigilar_salida();
        self.atender_grabacion();
        self.atender_conexiones();
        self.atajos(&ctx);
        Panel::top("transporte").show(ui, |ui| self.transporte(ui));
        Panel::left("explorador").default_size(212.0).show(ui, |ui| self.explorador(ui));
        Panel::right("inspector").exact_size(318.0).show(ui, |ui| self.inspector(ui));
        Panel::bottom("abajo").resizable(true).default_size(300.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (t, a, k) in [("Canales", Abajo::Canales, "F6"), ("Mezclador", Abajo::Mezclador, "F9")] {
                    if ui.selectable_label(self.abajo == a, t).on_hover_text(k).clicked() {
                        self.abajo = a;
                    }
                }
                if self.abajo == Abajo::Canales {
                    ui.separator();
                    self.barra_canales(ui);
                }
            });
            match self.abajo {
                Abajo::Canales => self.canales(ui),
                Abajo::Mezclador => self.mezclador(ui),
            }
        });
        CentralPanel::default().show(ui, |ui| {
            self.pestanas(ui);
            match self.arriba {
                Arriba::Arreglo => self.arreglo(ui),
                Arriba::Piano => self.piano(ui),
                Arriba::Conexiones => self.conexiones(ui),
            }
        });
        self.ventanas(&ctx);
        self.historial(&ctx);
        self.sincronizar();

        let titulo = format!("{}{} — Leito Studio", if self.sin_guardar() { "• " } else { "" }, self.proy.nombre);
        if ctx.data(|d| d.get_temp::<String>(egui::Id::NULL)) != Some(titulo.clone()) {
            ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, titulo.clone()));
            ctx.send_viewport_cmd(ViewportCommand::Title(titulo));
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.salir && self.sin_guardar() && self.robot.is_none() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pendiente = Some(Pendiente::Salir);
        }
        if self.salir {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        // Mientras suena se dibuja seguido; en reposo basta con revisar de vez en cuando.
        let vivo = self.tocando() || self.tablero.voces.load(Relaxed) > 0 || self.exportando.is_some() || self.aviso.is_some() || self.robot.is_some() || self.plug.ocupado() || self.grab.ocupado() || self.arriba == Arriba::Conexiones || self.niveles[0][0] > 1e-3;
        let espera = std::time::Duration::from_millis(if vivo { 16 } else { 250 });
        ctx.request_repaint_after(espera);
        crate::vst::ventana::proximo_cuadro(espera);
    }
}
