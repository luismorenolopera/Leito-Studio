//! Leito Robot: canta con una voz grabada. Cada nota dice la siguiente palabra, en ese tono y con sonido de máquina.

pub mod habla;
pub mod robot;
mod ventana;

use habla::{BANDAS, Habla};
use nice_plug::params::persist::PersistentField;
use nice_plug::prelude::*;
use nice_plug_egui::{EguiEditor, EguiEditorState, EguiNiceSettings, RepaintNotifier, create_egui_editor};
use robot::{Ajustes, Robot};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use ventana::Ventana;

/// Archivo de la voz, vacío para la de fábrica, y qué tan partida va.
pub type Fuente = (String, f32);

/// La voz cargada y lo que comparten el sonido y la ventana.
pub struct Voz {
    fuente: Mutex<Fuente>,
    habla: Mutex<Arc<Habla>>,
    /// Voces que el sonido ya no usa. Se sueltan desde otro hilo.
    viejas: Mutex<Vec<Arc<Habla>>>,
    aviso: Mutex<String>,
    /// Trozo que se quiere oír, o -1.
    probar: AtomicI32,
    dice: AtomicI32,
    niveles: [AtomicU32; BANDAS],
}

impl Default for Voz {
    fn default() -> Self {
        Voz {
            fuente: Mutex::new((String::new(), 0.5)),
            habla: Mutex::new(Arc::new(Habla::de_fabrica())),
            viejas: Mutex::new(Vec::with_capacity(16)),
            aviso: Default::default(),
            probar: AtomicI32::new(-1),
            dice: AtomicI32::new(-1),
            niveles: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }
}

impl Voz {
    /// Lee y parte la voz. Si no se puede, sigue la que estaba, pero se recuerda el archivo: puede volver.
    pub fn cargar(&self, (ruta, corte): Fuente) {
        let corte = if corte.is_finite() { corte.clamp(0.0, 1.0) } else { 0.5 };
        let nueva = if ruta.is_empty() {
            Ok(Habla::de_fabrica())
        } else {
            habla::leer(&ruta).map(|(x, fs)| {
                let nombre = std::path::Path::new(&ruta).file_stem().map_or(String::new(), |n| n.to_string_lossy().into());
                Habla::analizar(&x, fs, corte, nombre)
            })
        };
        self.viejas.lock().unwrap().clear();
        *self.fuente.lock().unwrap() = (ruta, corte);
        *self.aviso.lock().unwrap() = match nueva {
            Ok(h) => {
                *self.habla.lock().unwrap() = Arc::new(h);
                String::new()
            }
            Err(e) => e,
        };
    }
}

impl PersistentField<'_, Fuente> for Voz {
    fn set(&self, f: Fuente) {
        self.cargar(f);
    }
    fn map<F: Fn(&Fuente) -> R, R>(&self, f: F) -> R {
        f(&self.fuente.lock().unwrap())
    }
}

#[derive(Params)]
pub struct Controles {
    #[persist = "voz"]
    pub voz: Voz,
    #[id = "palabra"]
    pub palabra: IntParam,
    #[id = "velocidad"]
    pub velocidad: FloatParam,
    #[id = "cabeza"]
    pub cabeza: FloatParam,
    #[id = "deslizar"]
    pub deslizar: FloatParam,
    #[id = "grosor"]
    pub grosor: FloatParam,
    #[id = "aire"]
    pub aire: FloatParam,
    #[id = "brillo"]
    pub brillo: FloatParam,
    #[id = "volumen"]
    pub volumen: FloatParam,
}

impl Default for Controles {
    fn default() -> Self {
        let por_ciento = |nombre: &str, v: f32| FloatParam::new(nombre, v, FloatRange::Linear { min: 0.0, max: 1.0 }).with_unit(" %").with_value_to_string(formatters::v2s_f32_percentage(0)).with_string_to_value(formatters::s2v_f32_percentage());
        Controles {
            voz: Default::default(),
            palabra: IntParam::new("Palabra", 0, IntRange::Linear { min: 0, max: 64 }).with_value_to_string(Arc::new(|v| if v == 0 { "Siguiente".into() } else { v.to_string() })).with_string_to_value(Arc::new(|t| t.trim().parse().ok().or(Some(0)))),
            velocidad: por_ciento("Velocidad", 0.5),
            cabeza: por_ciento("Cabeza", 0.5),
            deslizar: por_ciento("Deslizar", 0.1),
            grosor: por_ciento("Grosor", 0.35),
            aire: por_ciento("Aire", 0.5),
            brillo: por_ciento("Brillo", 0.5),
            volumen: por_ciento("Volumen", 0.7).with_smoother(SmoothingStyle::Linear(15.0)),
        }
    }
}

impl Controles {
    fn ajustes(&self) -> Ajustes {
        Ajustes {
            palabra: self.palabra.value() as usize,
            velocidad: 4f32.powf(self.velocidad.value() - 0.5),
            cabeza: (self.cabeza.value() - 0.5) * 8.0,
            deslizar: self.deslizar.value().powi(2) * 0.8,
            grosor: self.grosor.value(),
            aire: self.aire.value(),
            brillo: self.brillo.value(),
        }
    }
}

pub struct LeitoRobot {
    controles: Arc<Controles>,
    pantalla: Arc<EguiEditorState>,
    robot: Robot,
    /// Muestra en la que debería ir la canción, para notar los saltos.
    va: Option<i64>,
}

impl Default for LeitoRobot {
    fn default() -> Self {
        let controles = Arc::new(Controles::default());
        let medida = nice_plug::editor::dpi::LogicalSize::new(ventana::ANCHO as f64, ventana::ALTO as f64);
        let habla = controles.voz.habla.lock().unwrap().clone();
        LeitoRobot { controles, pantalla: EguiEditorState::from_size(medida, 1.0), robot: Robot::nuevo(48_000.0, habla), va: None }
    }
}

impl Plugin for LeitoRobot {
    const NAME: &'static str = "Leito Robot";
    const VENDOR: &'static str = "Leito Studio";
    const URL: &'static str = "https://github.com/luismorenolopera/Leito-Studio";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() }];
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;
    type Editor = EguiEditor<Ventana>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.controles.clone()
    }

    fn editor(&mut self, _: AsyncExecutor<Self>) -> Option<Self::Editor> {
        create_egui_editor(self.pantalla.clone(), RepaintNotifier::new(), EguiNiceSettings::new().with_tile("Leito Robot"), Ventana::nueva(self.controles.clone()))
    }

    fn activate(&mut self, _: &AudioIOLayout, c: &BufferConfig, _: &mut impl ActivateContext<Self>) -> bool {
        self.robot = Robot::nuevo(c.sample_rate, self.controles.voz.habla.lock().unwrap().clone());
        self.va = None;
        true
    }

    fn reset(&mut self) {
        self.robot.callar();
        self.va = None;
    }

    fn process(&mut self, b: &mut Buffer, _: &mut AuxiliaryBuffers, cx: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let c = self.controles.clone();
        // Si la ventana está cambiando la voz, se toma en la próxima vuelta: el sonido no espera.
        if let (Ok(h), Ok(mut viejas)) = (c.voz.habla.try_lock(), c.voz.viejas.try_lock())
            && !Arc::ptr_eq(&h, &self.robot.habla)
            && viejas.len() < viejas.capacity()
        {
            viejas.push(self.robot.cambiar_habla(h.clone()));
        }
        let t = cx.transport();
        let aqui = t.pos_samples().filter(|_| t.playing);
        if aqui.is_some_and(|p| self.va.is_none_or(|v| (p - v).abs() > 64)) {
            self.robot.desde_el_principio();
        }
        self.va = aqui.map(|p| p + b.samples() as i64);
        let k = c.voz.probar.swap(-1, Relaxed);
        if k >= 0 {
            self.robot.probar(k as usize);
        }
        let mut sigue = cx.next_event();
        let mut a = c.ajustes();
        for (i, cuadro) in b.iter_samples().enumerate() {
            while let Some(e) = sigue {
                if e.timing() > i as u32 {
                    break;
                }
                a = c.ajustes();
                match e {
                    NoteEvent::NoteOn { key, velocity, .. } => key.number().into_iter().for_each(|k| self.robot.apretar(k as f32, velocity, a.palabra, a.deslizar > 0.01)),
                    NoteEvent::NoteOff { key, .. } => key.number().into_iter().for_each(|k| self.robot.soltar(k as f32)),
                    _ => {}
                }
                sigue = cx.next_event();
            }
            let v = c.volumen.smoothed.next();
            for (s, x) in cuadro.into_iter().zip(self.robot.muestra(&a)) {
                *s = x * v * v * 1.6;
            }
        }
        let (niveles, dice) = self.robot.cara();
        niveles.iter().zip(&c.voz.niveles).for_each(|(v, a)| a.store(v.to_bits(), Relaxed));
        c.voz.dice.store(dice.map_or(-1, |k| k as i32), Relaxed);
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for LeitoRobot {
    const VST3_CLASS_ID: [u8; 16] = *b"LeitoRobotVoz001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nice_export_vst3!(LeitoRobot);
