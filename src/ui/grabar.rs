//! Los equipos de audio, la grabación de una entrada y el control de la pedalera GP-150.

use super::*;
use crate::ajustes::{self, Ajustes};
use crate::grabacion::{self, Entrada, Equipo, Par};
use crate::pedalera::{self, Pedalera, Pedido};
use std::time::{Duration, Instant};

/// Los canales de la pedalera que siempre traen los efectos.
const CON_EFECTOS: Par = (2, 3);
const SECA: Par = (0, 1);
/// Lo que se sigue grabando al reamplificar, para que se apaguen las repeticiones.
const COLA: Duration = Duration::from_secs(3);

enum Tarea {
    Cancion,
    /// El canal con la guitarra seca.
    Reamplificar(usize),
}

struct EnCurso {
    tarea: Tarea,
    pulso: u32,
    pares: Vec<Par>,
    desde: Instant,
    arranco: bool,
    /// Cuándo terminó de sonar lo que se reamplifica.
    acabo: Option<Instant>,
}

/// Para saber si la salida sigue viva.
pub struct VigiaSalida {
    latidos: u32,
    desde: Instant,
    /// Desde cuándo no hay que reabrirla.
    sana: Instant,
    intentos: u32,
    pub reaperturas: u32,
    cortes: u32,
    contando: Instant,
}

pub struct Estado {
    pub vigia: VigiaSalida,
    pub abierta: bool,
    ajustes: Ajustes,
    guardar: bool,
    salidas: Vec<Equipo>,
    entradas: Vec<Equipo>,
    puertos: Vec<String>,
    entrada: Option<Result<Entrada, String>>,
    niveles: Vec<f32>,
    curso: Option<EnCurso>,
    pub pedal: Option<Pedalera>,
    error_midi: Option<String>,
    /// Lo último que se le mandó a la pedalera; ella no cuenta cómo está.
    patch: u16,
    modulos: [Option<bool>; pedalera::MODULOS.len()],
    volumen: u8,
    expresion: u8,
    cambios_enviados: Option<Vec<(u32, u16)>>,
    tempo_enviado: Option<Option<f32>>,
}

impl Estado {
    /// `leer` es falso en las pruebas: ni usan ni cambian los ajustes de la persona.
    pub fn nuevo(leer: bool) -> Self {
        Estado {
            vigia: VigiaSalida { latidos: 0, desde: Instant::now(), sana: Instant::now(), intentos: 0, reaperturas: 0, cortes: 0, contando: Instant::now() },
            abierta: false,
            ajustes: if leer { Ajustes::leer() } else { Ajustes::default() },
            guardar: leer,
            salidas: vec![],
            entradas: vec![],
            puertos: vec![],
            entrada: None,
            niveles: vec![],
            curso: None,
            pedal: None,
            error_midi: None,
            patch: 1,
            modulos: [None; pedalera::MODULOS.len()],
            volumen: 50,
            expresion: 0,
            cambios_enviados: None,
            tempo_enviado: None,
        }
    }

    pub fn salida(&self) -> Option<&str> {
        self.ajustes.salida.as_deref()
    }

    pub fn ocupado(&self) -> bool {
        self.abierta || self.curso.is_some()
    }

    pub fn grabando(&self) -> Option<f32> {
        self.curso.as_ref()?;
        self.entrada.as_ref()?.as_ref().ok().map(Entrada::segundos)
    }

    pub fn mensajes(&self) -> usize {
        self.pedal.as_ref().map_or(0, |p| p.enviados.load(Relaxed))
    }

    pub fn equipo_entrada(&self) -> Option<(String, usize)> {
        self.entrada().map(|e| (e.equipo.clone(), e.canales()))
    }

    /// El pico del primer canal, para saber si la entrada recibe algo.
    pub fn nivel(&self) -> Option<f32> {
        self.entrada().map(|e| e.pico(0))
    }

    /// Con la ventana cerrada no hay razón para tener abierto un micrófono, salvo que haya cables puestos en ella.
    fn cerrar_entrada(&mut self) {
        if self.curso.is_none() && self.guardar && self.ajustes.entrada.as_deref() != Some(grabacion::PIPEWIRE) {
            self.entrada = None;
        }
    }

    fn entrada(&self) -> Option<&Entrada> {
        self.entrada.as_ref()?.as_ref().ok()
    }

    /// Para el robot: la entrada de verdad, que tiene que estar recibiendo lo que suena.
    pub fn bucle(&mut self) {
        self.entrada = Some(Entrada::abrir(None));
        self.ajustes = Ajustes { fuente: Some((0, 1)), ..Default::default() };
        self.pedal = None;
    }

    /// Para el robot: una pedalera de mentira, que además cuenta los mensajes que recibe.
    pub fn simular(&mut self, tablero: Arc<Tablero>) {
        self.entrada = Some(Ok(Entrada::simulada()));
        self.ajustes.fuente = Some(CON_EFECTOS);
        self.ajustes.con_seca = true;
        self.pedal = Some(Pedalera::con("Valeton GP-150 (simulada)", tablero, |_| true));
        self.abierta = true;
    }
}

impl App {
    /// Vuelve a mirar qué hay conectado. Si aparece la GP-150 y no se había elegido otra cosa, la usa.
    fn buscar_equipos(&mut self) {
        if self.robot.is_some() {
            return;
        }
        let g = &mut self.grab;
        (g.salidas, g.entradas, g.puertos) = (grabacion::equipos(false), grabacion::equipos(true), pedalera::puertos());
        if g.ajustes.entrada.is_none()
            && let Some(e) = g.entradas.iter().find(|e| pedalera::es_gp150(&e.nombre))
        {
            g.ajustes.entrada = Some(e.id.clone());
            g.entrada = None;
        }
        // En Linux el nombre del puerto trae un número que cambia al reconectarla.
        if g.ajustes.midi.as_ref().is_none_or(|m| pedalera::es_gp150(m) && !g.puertos.contains(m)) {
            g.ajustes.midi = g.puertos.iter().find(|p| pedalera::es_gp150(p)).cloned().or(g.ajustes.midi.take());
        }
        if g.pedal.is_none() {
            self.conectar_pedalera();
        }
    }

    fn conectar_pedalera(&mut self) {
        let g = &mut self.grab;
        (g.pedal, g.error_midi) = (None, None);
        (g.cambios_enviados, g.tempo_enviado) = (None, None);
        g.modulos = [None; pedalera::MODULOS.len()];
        let Some(n) = &g.ajustes.midi else { return };
        match Pedalera::conectar(n, self.tablero.clone()) {
            Ok(p) => g.pedal = Some(p),
            Err(e) => g.error_midi = Some(e),
        }
    }

    fn guardar_ajustes(&self) {
        if self.grab.guardar {
            self.grab.ajustes.guardar();
        }
    }

    fn abrir_entrada(&mut self) {
        let e = Entrada::abrir(self.grab.ajustes.entrada.as_deref());
        if let Ok(e) = &e {
            let f = grabacion::fuentes(e.seis, e.canales());
            if !f.iter().any(|f| Some(f.0) == self.grab.ajustes.fuente) {
                self.grab.ajustes.fuente = f.first().map(|f| f.0);
            }
        }
        self.grab.entrada = Some(e);
    }

    /// Pone el mismo equipo de salida y de entrada.
    pub(super) fn poner_equipos(&mut self, id: &str) -> Result<(), String> {
        if self.grab.curso.is_some() {
            return Err("Termina primero la grabación".into());
        }
        if self.grab.salida() != Some(id) || self.audio.is_err() {
            self.cambiar_salida(Some(id.into()));
        }
        self.grab.ajustes.entrada = Some(id.into());
        self.grab.ajustes.fuente = Some(CON_EFECTOS);
        self.abrir_entrada();
        self.guardar_ajustes();
        match (&self.audio, &self.grab.entrada) {
            (Err(e), _) | (_, Some(Err(e))) => Err(e.clone()),
            _ => Ok(()),
        }
    }

    /// Una vez por cuadro: si la tarjeta deja de pedir audio, la vuelve a abrir y sigue donde iba.
    pub(super) fn vigilar_salida(&mut self) {
        const QUIETA: Duration = Duration::from_millis(1500);
        if self.crecer_bloque() {
            return;
        }
        let ahora = self.tablero.latidos.load(Relaxed);
        let v = &mut self.grab.vigia;
        if ahora != v.latidos {
            // Se da por sana cuando lleva un rato andando.
            if v.desde.elapsed() < QUIETA && v.sana.elapsed() > Duration::from_secs(5) {
                v.intentos = 0;
            }
            (v.latidos, v.desde) = (ahora, Instant::now());
            return;
        }
        // Si está calculando un bloque no se detuvo: va lenta, o un plugin se demora.
        let espera = if v.intentos < 3 { QUIETA } else { Duration::from_secs(6) };
        if self.audio.is_err() || v.desde.elapsed() < espera || self.tablero.ocupado.load(Relaxed) {
            return;
        }
        v.intentos += 1;
        v.reaperturas += 1;
        (v.desde, v.sana) = (Instant::now(), Instant::now());
        let intentos = v.intentos;
        let causa = crate::motor::salida::ULTIMO_ERROR.lock().unwrap().take();
        eprintln!("La salida de audio se detuvo ({}); se abre otra vez", causa.as_deref().unwrap_or("sin aviso"));
        self.reanudar_salida();
        if intentos == 3 {
            let equipo = self.audio.as_ref().map_or(String::new(), |a| a.equipo.clone());
            self.avisar(format!("«{equipo}» no está recibiendo audio. Elige otra Salida en Audio o, en Linux, únela a un equipo en Conexiones."), true);
        }
    }

    /// Con varios cortes seguidos el bloque es muy chico para este sistema: lo duplica y sigue donde iba.
    fn crecer_bloque(&mut self) -> bool {
        const CADA: Duration = Duration::from_millis(1000);
        let v = &mut self.grab.vigia;
        if v.contando.elapsed() < CADA {
            return false;
        }
        let cortes = crate::motor::salida::CORTES.load(Relaxed);
        let nuevos = cortes - v.cortes;
        (v.cortes, v.contando) = (cortes, Instant::now());
        let ahora = grabacion::BLOQUE_LINUX.load(Relaxed);
        // Uno o dos sueltos pueden venir de abrir un plugin o de otro programa.
        if !cfg!(target_os = "linux") || nuevos < 3 || ahora >= grabacion::BLOQUE_MAX || self.audio.is_err() {
            return false;
        }
        grabacion::BLOQUE_LINUX.store(ahora * 2, Relaxed);
        eprintln!("{nuevos} cortes de audio: el bloque pasa a {} muestras", ahora * 2);
        self.grab.vigia.reaperturas += 1;
        self.reanudar_salida();
        true
    }

    /// Abre otra vez la salida y sigue tocando desde la misma posición.
    fn reanudar_salida(&mut self) {
        if self.grab.curso.is_some() {
            // Lo grabado hasta aquí se conserva.
            self.recoger();
        }
        let (tocaba, pos) = (self.tocando(), self.posicion().max(0.0) as u32);
        self.reabrir_salida();
        if self.grab.entrada().is_some() && self.robot.is_none() {
            self.abrir_entrada();
        }
        if tocaba && self.audio.is_ok() {
            self.mandar(Orden::IrA(pos));
            self.mandar(Orden::Tocar);
        }
    }

    /// Cambia la tarjeta de sonido por la que se oye el programa.
    fn cambiar_salida(&mut self, id: Option<String>) {
        self.grab.ajustes.salida = id;
        self.guardar_ajustes();
        self.reabrir_salida();
    }

    fn reabrir_salida(&mut self) {
        let antes = self.audio.as_ref().map_or(0.0, |a| a.fs);
        self.audio = Err("Cambiando de equipo".into());
        self.tablero.tocando.store(false, Relaxed);
        self.audio = Audio::abrir(self.grab.salida(), self.banco.instantanea(&self.proy), self.tablero.clone());
        self.enviado = None;
        if self.audio.as_ref().map_or(0.0, |a| a.fs) != antes {
            // Con otra frecuencia los plugins se abren de nuevo, con lo que tengan ahora.
            let igual = self.base == self.proy;
            self.plug.estante.capturar(&mut self.proy);
            if igual {
                self.base = self.proy.clone();
            }
            self.plug.estante.vaciar();
        }
        self.grab.vigia.desde = Instant::now();
        match &self.audio {
            Ok(a) => *self.ordenes_midi.lock().unwrap() = Some(a.ordenes.clone()),
            Err(e) => self.avisar(format!("Sin audio: {e}"), true),
        }
        self.mandar(Orden::ModoCancion(self.cancion));
        self.mandar(Orden::Patron(self.patron));
        self.mandar(Orden::Metronomo(self.metronomo));
    }

    // ---------- Grabar ----------

    pub(super) fn alternar_grabacion(&mut self) {
        if self.grab.curso.is_some() {
            // La toma se recoge en el próximo cuadro, cuando el motor ya paró.
            self.mandar(Orden::Parar);
            if let Some(c) = &mut self.grab.curso {
                c.acabo = Some(Instant::now() - COLA);
            }
            return;
        }
        if self.grab.entrada.is_none() {
            self.buscar_equipos();
            self.abrir_entrada();
            if self.grab.entrada().is_some() && self.grab.ajustes.entrada.as_deref() == Some(grabacion::PIPEWIRE) {
                // PipeWire tarda en poner los cables: grabar ya tomaría lo que no es.
                return self.avisar("Entrada abierta. Espera un momento y vuelve a pulsar F8.", false);
            }
        }
        let Some(e) = self.grab.entrada() else {
            self.grab.abierta = true;
            return self.avisar("Elige primero una entrada de audio que funcione", true);
        };
        if self.audio.is_err() {
            return self.avisar("Sin salida de audio no se puede grabar: la canción es la que marca el tiempo", true);
        }
        let g = &self.grab.ajustes;
        let mut pares = vec![g.fuente.unwrap_or((0, 0))];
        if g.con_seca && self.puede_seca() && pares[0] != SECA {
            pares.push(SECA);
        }
        e.empezar(&pares);
        if self.tocando() {
            self.mandar(Orden::Parar);
        }
        self.poner_modo(true);
        let pulso = self.posicion().max(0.0) as u32;
        self.tablero.inicio.store(0, Relaxed);
        self.mandar(Orden::SinFin(true));
        self.mandar(Orden::IrA(pulso));
        self.mandar(Orden::Tocar);
        self.grab.curso = Some(EnCurso { tarea: Tarea::Cancion, pulso, pares, desde: Instant::now(), arranco: false, acabo: None });
    }

    /// La pedalera en modo Normal: seis canales de entrada.
    fn puede_seca(&self) -> bool {
        self.grab.entrada().is_some_and(|e| e.seis)
    }

    /// Por qué no se puede reamplificar el canal elegido, si no se puede.
    pub(super) fn impide_reamplificar(&self) -> Option<&'static str> {
        let c = self.proy.canales.get(self.canal);
        if !c.is_some_and(|c| self.banco.ya_leida(&c.ruta_muestra).is_some()) {
            Some("Elige abajo el canal que tiene la guitarra seca.")
        } else if !self.puede_seca() {
            Some("Elige la GP-150 como entrada, en USB Mode: Normal.")
        } else if self.audio.as_ref().map_or(0, |a| a.canales) < 4 {
            Some("Elige la GP-150 como salida: hacen falta sus cuatro canales.")
        } else {
            None
        }
    }

    fn reamplificar(&mut self) {
        let canal = self.canal;
        let Some(m) = self.proy.canales.get(canal).and_then(|c| self.banco.ya_leida(&c.ruta_muestra)) else { return };
        let Some(e) = self.grab.entrada() else { return };
        let pares = vec![CON_EFECTOS];
        e.empezar(&pares);
        self.mandar(Orden::Parar);
        self.tablero.inicio.store(0, Relaxed);
        self.tablero.reamplificado.store(0, Relaxed);
        self.mandar(Orden::Reamplificar(m));
        self.grab.curso = Some(EnCurso { tarea: Tarea::Reamplificar(canal), pulso: 0, pares, desde: Instant::now(), arranco: false, acabo: None });
    }

    pub(super) fn cancelar_grabacion(&mut self) {
        if self.grab.curso.take().is_some() {
            self.mandar(Orden::SinFin(false));
            if let Some(e) = self.grab.entrada() {
                e.terminar(0, 0.0);
            }
        }
    }

    /// Una vez por cuadro.
    pub(super) fn atender_grabacion(&mut self) {
        let (toca, inicio, reamp) = (self.tocando(), self.tablero.inicio.load(Relaxed), leer(&self.tablero.reamplificado));
        if let Some(c) = &mut self.grab.curso {
            c.arranco |= inicio > 0;
            let tope = c.desde.elapsed().as_secs() >= grabacion::MAX_SEGUNDOS as u64;
            let listo = match c.tarea {
                Tarea::Cancion => c.arranco && !toca && c.desde.elapsed() > Duration::from_millis(200),
                Tarea::Reamplificar(_) => {
                    if reamp >= 1.0 && c.acabo.is_none() {
                        c.acabo = Some(Instant::now());
                    }
                    c.acabo.is_some_and(|t| t.elapsed() >= COLA)
                }
            };
            if tope && !listo {
                self.mandar(Orden::Parar);
            }
            if listo {
                self.recoger();
            } else if !self.grab.curso.as_ref().is_some_and(|c| c.arranco || c.desde.elapsed() < Duration::from_secs(3)) {
                self.cancelar_grabacion();
                self.avisar("El equipo de audio no respondió; no se grabó nada", true);
            }
        }
        let g = &mut self.grab;
        if let Some(p) = &g.pedal {
            let mut bien = true;
            if g.cambios_enviados.as_ref() != Some(&self.proy.cambios_patch) {
                bien &= p.pedir(Pedido::Cambios(self.proy.cambios_patch.clone()));
                g.cambios_enviados = Some(self.proy.cambios_patch.clone());
            }
            let t = g.ajustes.seguir_tempo.then_some(self.proy.tempo);
            if g.tempo_enviado != Some(t) {
                bien &= p.pedir(Pedido::Tempo(t));
                g.tempo_enviado = Some(t);
            }
            if !bien {
                (g.pedal, g.error_midi) = (None, Some("La pedalera se desconectó".into()));
            }
        }
    }

    /// Convierte lo grabado en archivos, canales y clips.
    fn recoger(&mut self) {
        let Some(c) = self.grab.curso.take() else { return };
        self.mandar(Orden::SinFin(false));
        let (ajuste, inicio) = (self.grab.ajustes.ajuste, self.tablero.inicio.load(Relaxed));
        let Some(e) = self.grab.entrada() else { return };
        let fs = e.fs();
        let tomas = e.terminar(inicio, ajuste).unwrap_or_default();
        if tomas.first().is_none_or(|t| t.len() < fs as usize / 10) {
            return self.avisar("La toma quedó vacía: no llegó sonido de la entrada", true);
        }
        let callada = tomas[0].iter().flatten().all(|v| v.abs() < 1e-4);
        let carpeta = if self.robot.is_some() { std::env::temp_dir().join("leito-tomas") } else { ajustes::grabaciones() };
        if let Err(e) = std::fs::create_dir_all(&carpeta) {
            return self.avisar(format!("No se pudo guardar la toma en {}: {e}", carpeta.display()), true);
        }
        let primero = self.proy.canales.len();
        for (d, par) in tomas.iter().zip(&c.pares) {
            let (base, seca) = match c.tarea {
                Tarea::Reamplificar(i) => (format!("{} reamplificada", self.proy.canales.get(i).map_or("Toma", |c| c.nombre.as_str())), false),
                Tarea::Cancion if *par == SECA && c.pares.len() > 1 => (format!("{} seca", self.proy.nombre), true),
                Tarea::Cancion => (format!("{} toma", self.proy.nombre), false),
            };
            let limpio: String = base.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
            let ruta = (1..).map(|n| carpeta.join(format!("{limpio} {n:02}.wav"))).find(|r| !r.exists()).unwrap();
            if let Err(e) = exportar::escribir_wav_a(&ruta, d, fs as u32) {
                return self.avisar(format!("No se pudo guardar la toma: {e}"), true);
            }
            let antes = self.proy.canales.len();
            self.canal_de_archivo(ruta);
            if self.proy.canales.len() == antes {
                return;
            }
            // La seca se guarda para después: si sonara, taparía a la otra.
            self.proy.canales[antes].silencio = seca;
            self.poner_toma(&c, antes, d.len() as f32 / fs);
        }
        self.elegir_canal(primero);
        self.pincel = Contenido::Audio(primero);
        self.arriba = Arriba::Arreglo;
        if callada {
            self.avisar("La toma quedó en silencio. Revisa el volumen y qué canales se graban.", true);
        } else {
            self.avisar(if matches!(c.tarea, Tarea::Cancion) { "Toma puesta en el arreglo" } else { "Toma reamplificada; la seca quedó silenciada" }, false);
        }
    }

    fn poner_toma(&mut self, c: &EnCurso, canal: usize, segundos: f32) {
        if let Tarea::Reamplificar(seco) = c.tarea {
            let copias: Vec<Clip> = self.proy.clips.iter().filter(|x| x.contenido == Contenido::Audio(seco)).map(|x| Clip { contenido: Contenido::Audio(canal), ..x.clone() }).collect();
            for x in copias {
                self.poner_libre(x);
            }
            if let Some(s) = self.proy.canales.get_mut(seco) {
                s.silencio = true;
            }
            return;
        }
        let duracion = (segundos * self.proy.tempo / 60.0 * PPN as f32).ceil().max(1.0) as u32;
        self.poner_libre(Clip { pista: 0, inicio: c.pulso, duracion, desfase: 0, contenido: Contenido::Audio(canal) });
    }

    /// Pone un clip en la primera pista donde quepa.
    fn poner_libre(&mut self, mut c: Clip) {
        let choca = |t: usize| self.proy.clips.iter().any(|x| x.pista == t && x.inicio < c.inicio + c.duracion && x.inicio + x.duracion > c.inicio);
        c.pista = (0..PISTAS_ARREGLO).find(|t| !choca(*t)).unwrap_or(PISTAS_ARREGLO - 1);
        self.proy.clips.push(c);
    }

    // ---------- Ventana ----------

    pub(super) fn boton_audio(&mut self, ui: &mut Ui) {
        if let Some(s) = self.grab.grabando() {
            if ui.add(Button::new(RichText::new(format!("■ {:02}:{:02}", s as u32 / 60, s as u32 % 60)).color(FONDO)).fill(CORAL)).on_hover_text("Terminar la grabación (F8)").clicked() {
                self.alternar_grabacion();
            }
        } else if ui.selectable_label(self.grab.abierta, "Audio").on_hover_text("Equipos, grabar guitarra o voz y control de la GP-150").clicked() {
            self.grab.abierta = !self.grab.abierta;
            if self.grab.abierta {
                self.buscar_equipos();
                if self.grab.entrada.is_none() {
                    self.abrir_entrada();
                }
            } else {
                self.grab.cerrar_entrada();
            }
        }
    }

    pub(super) fn ventana_audio(&mut self, ctx: &egui::Context) {
        let mut abierta = self.grab.abierta;
        if !abierta {
            return;
        }
        Window::new("Audio y pedalera").open(&mut abierta).default_pos([330.0, 90.0]).default_width(620.0).resizable(false).show(ctx, |ui| {
            ui.columns(2, |c| {
                self.panel_equipos(&mut c[0]);
                self.panel_pedalera(&mut c[1]);
            });
        });
        if !abierta {
            self.grab.abierta = false;
            self.grab.cerrar_entrada();
        }
    }

    fn panel_equipos(&mut self, ui: &mut Ui) {
        let quieto = self.grab.curso.is_none();
        let titulo = |ui: &mut Ui, t: &str| ui.label(RichText::new(t).color(MOSTAZA));
        let nota = |ui: &mut Ui, t: &str| ui.label(RichText::new(t).size(10.5).color(TENUE));
        ui.horizontal(|ui| {
            titulo(ui, "Equipos");
            if ui.add_enabled(quieto, Button::new("Actualizar").small()).on_hover_text("Buscar lo que se acaba de conectar").clicked() {
                self.grab.entrada = None;
                self.buscar_equipos();
                self.abrir_entrada();
            }
        });
        let sale = self.audio.as_ref().map_or("Sin audio".into(), |a| format!("{} ({:.0} kHz)", a.equipo, a.fs / 1000.0));
        if let Some(id) = elegir(ui, quieto, "Salida", &sale, &self.grab.salidas, self.grab.ajustes.salida.as_ref()) {
            self.cambiar_salida(id);
        }
        let entra = match &self.grab.entrada {
            Some(Ok(e)) => format!("{} ({:.0} kHz)", e.equipo, e.fs() / 1000.0),
            Some(Err(_)) => "No se pudo abrir".into(),
            None => "Sin abrir".into(),
        };
        if let Some(id) = elegir(ui, quieto, "Entrada", &entra, &self.grab.entradas, self.grab.ajustes.entrada.as_ref()) {
            self.grab.ajustes.entrada = id;
            self.abrir_entrada();
            self.guardar_ajustes();
        }
        if let Some(Err(e)) = &self.grab.entrada {
            ui.label(RichText::new(e).size(11.0).color(CORAL));
        }

        ui.add_space(8.0);
        titulo(ui, "Grabar");
        let Some(e) = self.grab.entrada() else {
            nota(ui, "Elige una entrada para grabar guitarra, voz o cualquier instrumento.");
            return;
        };
        let fuentes = grabacion::fuentes(e.seis, e.canales());
        let picos: Vec<f32> = (0..e.canales()).map(|c| e.pico(c)).collect();
        self.grab.niveles.resize(picos.len(), 0.0);
        let baja = 0.02f32.powf(ui.input(|i| i.unstable_dt).min(0.3));
        self.grab.niveles.iter_mut().zip(&picos).for_each(|(n, p)| *n = p.max(*n * baja));
        let seca = self.puede_seca();
        let g = &mut self.grab;
        let antes = g.ajustes.clone();
        ui.add_enabled_ui(quieto, |ui| {
            let ahora = fuentes.iter().find(|f| Some(f.0) == g.ajustes.fuente).map_or("Elegir…", |f| f.1.as_str());
            ComboBox::from_id_salt("fuente").width(270.0).selected_text(ahora).show_ui(ui, |ui| {
                for (p, t) in &fuentes {
                    ui.selectable_value(&mut g.ajustes.fuente, Some(*p), t);
                }
            });
            if seca && g.ajustes.fuente != Some(SECA) {
                ui.checkbox(&mut g.ajustes.con_seca, "Guardar también la señal seca (1-2)").on_hover_text("Sirve para cambiarle el sonido después. En la pedalera: GLOBAL → USB Settings → REC Mode L y R en Dry");
            }
        });
        let par = g.ajustes.fuente.unwrap_or((0, 0));
        for c in if par.0 == par.1 { vec![par.0] } else { vec![par.0, par.1] } {
            let (r, _) = ui.allocate_exact_size(vec2(270.0, 7.0), Sense::hover());
            let v = g.niveles.get(c).copied().unwrap_or(0.0);
            let lleno = ((20.0 * v.max(1e-5).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
            ui.painter().rect_filled(r, 2, FONDO);
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * lleno, r.height())), 2, if v > 0.98 { CORAL } else { VERDE });
        }
        ui.horizontal(|ui| {
            ui.label("Adelantar");
            ui.add_enabled(quieto, DragValue::new(&mut g.ajustes.ajuste).range(-300.0..=300.0).speed(0.2).fixed_decimals(1).suffix(" ms")).on_hover_text("El atraso del equipo ya se descuenta. Si aun así la toma queda tarde, sube este valor; si queda antes, bájalo.");
        });
        if g.ajustes != antes {
            self.guardar_ajustes();
        }
        ui.add_space(4.0);
        let r = match self.grab.grabando() {
            Some(s) => ui.add(Button::new(RichText::new(format!("■  Terminar   {:.0} s", s)).color(FONDO)).fill(CORAL).min_size(vec2(270.0, 30.0))),
            None => ui.add(Button::new(RichText::new("●  Grabar  (F8)").color(CORAL)).min_size(vec2(270.0, 30.0))),
        };
        self.zonas.insert("grabar audio", r.rect);
        if r.clicked() {
            self.alternar_grabacion();
        }
        nota(ui, "La canción suena desde la posición actual mientras grabas. La toma queda en el arreglo y como WAV en Documentos.");

        if seca {
            ui.add_space(8.0);
            titulo(ui, "Reamplificar");
            let impide = self.impide_reamplificar();
            let nombre = self.proy.canales.get(self.canal).map_or(String::new(), |c| c.nombre.clone());
            if ui.add_enabled(quieto && impide.is_none(), Button::new(if impide.is_none() { format!("Pasar «{nombre}» por la pedalera") } else { "Pasar por la pedalera".into() })).clicked() {
                self.reamplificar();
            }
            nota(ui, impide.unwrap_or("Manda la guitarra seca a la GP-150, con el patch que tenga puesto, y graba el resultado."));
        }
    }

    fn panel_pedalera(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Valeton GP-150").color(MOSTAZA));
        let ahora = self.grab.pedal.as_ref().map_or("Sin conectar", |p| p.nombre.as_str()).to_string();
        let mut elegido = None;
        ComboBox::from_id_salt("midi").width(270.0).selected_text(ahora).show_ui(ui, |ui| {
            if ui.selectable_label(self.grab.pedal.is_none(), "Sin conectar").clicked() {
                elegido = Some(None);
            }
            for p in &self.grab.puertos {
                if ui.selectable_label(self.grab.ajustes.midi.as_ref() == Some(p), p).clicked() {
                    elegido = Some(Some(p.clone()));
                }
            }
        });
        if let Some(e) = elegido {
            self.grab.ajustes.midi = e;
            self.guardar_ajustes();
            self.conectar_pedalera();
        }
        if let Some(e) = &self.grab.error_midi {
            ui.label(RichText::new(e).size(11.0).color(CORAL));
        }
        let pos = self.posicion().max(0.0) as u32 / COMPAS;
        let g = &mut self.grab;
        let mut manda: Vec<Vec<u8>> = vec![];
        let conectada = g.pedal.is_some();
        ui.add_enabled_ui(conectada, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Patch");
                let antes = g.patch;
                if ui.button("−").clicked() {
                    g.patch = g.patch.saturating_sub(1).max(1);
                }
                ui.add(DragValue::new(&mut g.patch).range(1..=pedalera::PATCHES).speed(0.1));
                if ui.button("+").clicked() {
                    g.patch = (g.patch + 1).min(pedalera::PATCHES);
                }
                if g.patch != antes {
                    manda.extend(pedalera::patch(g.patch));
                    g.modulos = [None; pedalera::MODULOS.len()];
                }
                if ui.button("Afinador").clicked() {
                    manda.push(pedalera::control(pedalera::AFINADOR, 127));
                }
            });
            ui.add_space(2.0);
            Grid::new("modulos").spacing([4.0, 4.0]).show(ui, |ui| {
                for (i, (n, cc)) in pedalera::MODULOS.iter().enumerate() {
                    // La pedalera no cuenta cuáles están prendidos: sin color, todavía no se sabe.
                    let b = Button::new(RichText::new(*n).size(11.0).color(if g.modulos[i] == Some(true) { FONDO } else { TEXTO })).min_size(vec2(42.0, 24.0));
                    let b = if g.modulos[i] == Some(true) { b.fill(VERDE) } else { b };
                    if ui.add(b).clicked() {
                        let si = g.modulos[i] != Some(true);
                        g.modulos[i] = Some(si);
                        manda.push(pedalera::control(*cc, if si { 127 } else { 0 }));
                    }
                    if i % 6 == 5 {
                        ui.end_row();
                    }
                }
            });
            for (t, v, cc) in [("Volumen del patch", &mut g.volumen, pedalera::VOLUMEN), ("Pedal de expresión", &mut g.expresion, pedalera::EXPRESION)] {
                if ui.add(Slider::new(v, 0..=100).text(t)).changed() {
                    manda.push(pedalera::control(cc, *v));
                }
            }
        });
        let antes = g.ajustes.seguir_tempo;
        ui.checkbox(&mut g.ajustes.seguir_tempo, "Usar el tempo de la canción").on_hover_text("Los retardos de la pedalera quedan a tiempo");
        let cambio = g.ajustes.seguir_tempo != antes;
        if !manda.is_empty()
            && let Some(p) = &g.pedal
        {
            p.pedir(Pedido::Mensajes(manda));
        }
        if cambio {
            self.guardar_ajustes();
        }

        ui.add_space(8.0);
        ui.label(RichText::new("Cambios de patch en la canción").color(MOSTAZA));
        let mut quitar = None;
        ScrollArea::vertical().id_salt("cambios").max_height(110.0).show(ui, |ui| {
            for (i, (compas, patch)) in self.proy.cambios_patch.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let mut c = *compas + 1;
                    ui.label("Compás");
                    ui.add(DragValue::new(&mut c).range(1..=9999).speed(0.1));
                    *compas = c.max(1) - 1;
                    ui.label("→ patch");
                    ui.add(DragValue::new(patch).range(1..=pedalera::PATCHES).speed(0.1));
                    if ui.button("×").on_hover_text("Quitar").clicked() {
                        quitar = Some(i);
                    }
                });
            }
        });
        if let Some(i) = quitar {
            self.proy.cambios_patch.remove(i);
        }
        if ui.button(format!("+ Cambio en el compás {}", pos + 1)).clicked() {
            let patch = self.grab.patch;
            match self.proy.cambios_patch.iter_mut().find(|c| c.0 == pos) {
                Some(c) => c.1 = patch,
                None => self.proy.cambios_patch.push((pos, patch)),
            }
            self.proy.cambios_patch.sort();
        }
        ui.label(RichText::new("Al tocar en modo Canción, la pedalera cambia sola. Se guardan con el proyecto.").size(10.5).color(TENUE));
    }
}

/// Lista de equipos. Devuelve el elegido cuando cambia; `None` dentro es el predeterminado del sistema.
fn elegir(ui: &mut Ui, activo: bool, titulo: &str, ahora: &str, lista: &[Equipo], id: Option<&String>) -> Option<Option<String>> {
    let mut nuevo = None;
    ui.add_enabled_ui(activo, |ui| {
        ui.label(RichText::new(titulo).size(10.5).color(TENUE));
        ComboBox::from_id_salt(titulo).width(270.0).truncate().selected_text(ahora).show_ui(ui, |ui| {
            if ui.selectable_label(id.is_none(), "La predeterminada del sistema").clicked() && id.is_some() {
                nuevo = Some(None);
            }
            for e in lista {
                if ui.selectable_label(id == Some(&e.id), &e.nombre).clicked() && id != Some(&e.id) {
                    nuevo = Some(Some(e.id.clone()));
                }
            }
        });
    });
    nuevo
}
