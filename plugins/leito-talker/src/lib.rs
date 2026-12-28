//! Leito Talker: vocoder / talkbox monofónico de alta dicción estilo DigiTech Talker (Daft Punk).

mod ventana;
pub mod voz;

use nice_plug::params::persist::PersistentField;
use nice_plug::prelude::*;
use nice_plug_egui::{EguiEditor, EguiEditorState, EguiNiceSettings, RepaintNotifier, create_egui_editor};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use ventana::Ventana;
use voz::{AjustesTalker, Talker, VozAnalizada};

pub type Fuente = (String, f32);

pub struct BancoVoz {
    pub fuente: Mutex<Fuente>,
    pub voz: Mutex<Arc<VozAnalizada>>,
    pub viejas: Mutex<Vec<Arc<VozAnalizada>>>,
    pub nivel: AtomicU32,
}

impl Default for BancoVoz {
    fn default() -> Self {
        BancoVoz {
            fuente: Mutex::new((String::new(), 0.45)),
            voz: Mutex::new(Arc::new(VozAnalizada::de_fabrica())),
            viejas: Mutex::new(Vec::with_capacity(16)),
            nivel: AtomicU32::new(0),
        }
    }
}

impl BancoVoz {
    pub fn cargar(&self, (ruta, corte): Fuente) {
        let corte = if corte.is_finite() { corte.clamp(0.0, 1.0) } else { 0.45 };
        let nueva = if ruta.is_empty() {
            Ok(VozAnalizada::de_fabrica())
        } else {
            voz::leer_wav(&ruta).map(|(x, fs)| {
                let nombre = std::path::Path::new(&ruta).file_stem().map_or(String::new(), |n| n.to_string_lossy().into());
                VozAnalizada::analizar(&x, fs, corte, nombre)
            })
        };
        self.viejas.lock().unwrap().clear();
        *self.fuente.lock().unwrap() = (ruta, corte);
        if let Ok(v) = nueva {
            *self.voz.lock().unwrap() = Arc::new(v);
        }
    }
}

impl PersistentField<'_, Fuente> for BancoVoz {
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
    pub banco: BancoVoz,
    #[id = "palabra"]
    pub palabra: IntParam,
    #[id = "velocidad"]
    pub velocidad: FloatParam,
    #[id = "formante"]
    pub formante: FloatParam,
    #[id = "deslizar"]
    pub deslizar: FloatParam,
    #[id = "pecho"]
    pub pecho: FloatParam,
    #[id = "diccion"]
    pub diccion: FloatParam,
    #[id = "brillo"]
    pub brillo: FloatParam,
    #[id = "volumen"]
    pub volumen: FloatParam,
}

impl Default for Controles {
    fn default() -> Self {
        let pct = |nombre: &str, v: f32| {
            FloatParam::new(nombre, v, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit(" %")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage())
        };
        Controles {
            banco: BancoVoz::default(),
            palabra: IntParam::new("Palabra", 0, IntRange::Linear { min: 0, max: 64 }),
            velocidad: pct("Velocidad", 0.52),
            formante: pct("Formante", 0.50),
            deslizar: pct("Deslizar", 0.08),
            pecho: pct("Pecho", 0.65),
            diccion: pct("Dicción", 0.72),
            brillo: pct("Brillo", 0.62),
            volumen: pct("Volumen", 0.78).with_smoother(SmoothingStyle::Linear(15.0)),
        }
    }
}

impl Controles {
    fn ajustes(&self) -> AjustesTalker {
        AjustesTalker {
            palabra: self.palabra.value().max(0) as usize,
            velocidad: 4f32.powf(self.velocidad.value() - 0.5),
            formante: (self.formante.value() - 0.5) * 10.0,
            deslizar: self.deslizar.value().powi(2) * 0.5,
            pecho: self.pecho.value(),
            diccion: self.diccion.value(),
            brillo: self.brillo.value(),
        }
    }
}

pub struct LeitoTalker {
    controles: Arc<Controles>,
    pantalla: Arc<EguiEditorState>,
    talker: Talker,
    va: Option<i64>,
}

impl Default for LeitoTalker {
    fn default() -> Self {
        let controles = Arc::new(Controles::default());
        let medida = nice_plug::editor::dpi::LogicalSize::new(ventana::ANCHO as f64, ventana::ALTO as f64);
        let v = controles.banco.voz.lock().unwrap().clone();
        LeitoTalker {
            controles,
            pantalla: EguiEditorState::from_size(medida, 1.0),
            talker: Talker::nuevo(48_000.0, v),
            va: None,
        }
    }
}

impl Plugin for LeitoTalker {
    const NAME: &'static str = "Leito Talker";
    const VENDOR: &'static str = "Leito Studio";
    const URL: &'static str = "https://github.com/luismorenolopera/Leito-Studio";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;
    type Editor = EguiEditor<Ventana>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.controles.clone()
    }

    fn editor(&mut self, _: AsyncExecutor<Self>) -> Option<Self::Editor> {
        create_egui_editor(
            self.pantalla.clone(),
            RepaintNotifier::new(),
            EguiNiceSettings::new().with_tile("Leito Talker"),
            Ventana::nueva(self.controles.clone()),
        )
    }

    fn activate(&mut self, _: &AudioIOLayout, c: &BufferConfig, _: &mut impl ActivateContext<Self>) -> bool {
        self.talker = Talker::nuevo(c.sample_rate, self.controles.banco.voz.lock().unwrap().clone());
        self.va = None;
        true
    }

    fn reset(&mut self) {
        self.talker.callar();
        self.va = None;
    }

    fn process(&mut self, b: &mut Buffer, _: &mut AuxiliaryBuffers, cx: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let c = self.controles.clone();
        if let (Ok(v), Ok(mut viejas)) = (c.banco.voz.try_lock(), c.banco.viejas.try_lock())
            && !Arc::ptr_eq(&v, &self.talker.voz)
            && viejas.len() < viejas.capacity()
        {
            viejas.push(self.talker.cambiar_voz(v.clone()));
        }
        let t = cx.transport();
        let aqui = t.pos_samples().filter(|_| t.playing);
        if aqui.is_some_and(|p| self.va.is_none_or(|v| (p - v).abs() > 64)) {
            self.talker.desde_el_principio();
        }
        self.va = aqui.map(|p| p + b.samples() as i64);

        let mut sigue = cx.next_event();
        let mut a = c.ajustes();
        for (i, cuadro) in b.iter_samples().enumerate() {
            while let Some(e) = sigue {
                if e.timing() > i as u32 {
                    break;
                }
                a = c.ajustes();
                match e {
                    NoteEvent::NoteOn { key, velocity, .. } => {
                        key.number().into_iter().for_each(|k| self.talker.apretar(k, velocity, &a));
                    }
                    NoteEvent::NoteOff { key, .. } => {
                        key.number().into_iter().for_each(|k| self.talker.soltar(k));
                    }
                    _ => {}
                }
                sigue = cx.next_event();
            }
            let vol = c.volumen.smoothed.next();
            let g = vol * vol * 1.65;
            for (s, x) in cuadro.into_iter().zip(self.talker.muestra(&a)) {
                *s = x * g;
            }
        }
        c.banco.nivel.store(self.talker.nivel.to_bits(), Relaxed);
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for LeitoTalker {
    const VST3_CLASS_ID: [u8; 16] = *b"LeitoTalkerDP001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nice_export_vst3!(LeitoTalker);
