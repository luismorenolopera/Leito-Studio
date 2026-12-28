//! Leito Funk: instrumento VST3 disco-funk años 70 (Wurlitzer, Clavinet Auto-Wah, Metales y Talkbox Solo).

pub mod dsp;
mod ventana;

use dsp::{Ajustes, MODOS, MotorFunk};
use nice_plug::prelude::*;
use nice_plug_egui::{EguiEditor, EguiEditorState, EguiNiceSettings, RepaintNotifier, create_egui_editor};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use ventana::Ventana;

#[derive(Default)]
pub struct Vivo {
    pub nivel: AtomicU32,
    pub wah: AtomicU32,
}

#[derive(Params)]
pub struct Controles {
    pub vivo: Vivo,
    #[id = "modo"]
    pub modo: IntParam,
    #[id = "brillo"]
    pub brillo: FloatParam,
    #[id = "wah"]
    pub wah: FloatParam,
    #[id = "mordida"]
    pub mordida: FloatParam,
    #[id = "cuerpo"]
    pub cuerpo: FloatParam,
    #[id = "tremolo"]
    pub tremolo: FloatParam,
    #[id = "deslizar"]
    pub deslizar: FloatParam,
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
            vivo: Vivo::default(),
            modo: IntParam::new("Modo", 0, IntRange::Linear { min: 0, max: 3 })
                .with_value_to_string(Arc::new(|v| MODOS[v.clamp(0, 3) as usize].to_string())),
            brillo: pct("Brillo", 0.6),
            wah: pct("Wah", 0.55),
            mordida: pct("Mordida", 0.35),
            cuerpo: pct("Cuerpo", 0.5),
            tremolo: pct("Trémolo", 0.25),
            deslizar: pct("Deslizar", 0.0),
            volumen: pct("Volumen", 0.75).with_smoother(SmoothingStyle::Linear(15.0)),
        }
    }
}

impl Controles {
    fn ajustes(&self) -> Ajustes {
        Ajustes {
            modo: self.modo.value().clamp(0, 3) as usize,
            brillo: self.brillo.value(),
            wah: self.wah.value(),
            mordida: self.mordida.value(),
            cuerpo: self.cuerpo.value(),
            tremolo: self.tremolo.value(),
            deslizar: self.deslizar.value(),
        }
    }
}

pub struct LeitoFunk {
    controles: Arc<Controles>,
    pantalla: Arc<EguiEditorState>,
    motor: MotorFunk,
}

impl Default for LeitoFunk {
    fn default() -> Self {
        let medida = nice_plug::editor::dpi::LogicalSize::new(ventana::ANCHO as f64, ventana::ALTO as f64);
        LeitoFunk {
            controles: Arc::new(Controles::default()),
            pantalla: EguiEditorState::from_size(medida, 1.0),
            motor: MotorFunk::nuevo(48_000.0),
        }
    }
}

impl Plugin for LeitoFunk {
    const NAME: &'static str = "Leito Funk";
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
            EguiNiceSettings::new().with_tile("Leito Funk"),
            Ventana::nueva(self.controles.clone()),
        )
    }

    fn activate(&mut self, _: &AudioIOLayout, c: &BufferConfig, _: &mut impl ActivateContext<Self>) -> bool {
        self.motor = MotorFunk::nuevo(c.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.motor.callar();
    }

    fn process(&mut self, b: &mut Buffer, _: &mut AuxiliaryBuffers, cx: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let mut sigue = cx.next_event();
        let mut a = self.controles.ajustes();
        for (i, cuadro) in b.iter_samples().enumerate() {
            while let Some(e) = sigue {
                if e.timing() > i as u32 {
                    break;
                }
                a = self.controles.ajustes();
                match e {
                    NoteEvent::NoteOn { key, velocity, .. } => {
                        key.number().into_iter().for_each(|k| self.motor.apretar(k, velocity, &a));
                    }
                    NoteEvent::NoteOff { key, .. } => {
                        key.number().into_iter().for_each(|k| self.motor.soltar(k, &a));
                    }
                    _ => {}
                }
                sigue = cx.next_event();
            }
            let v = self.controles.volumen.smoothed.next();
            let g = v * v * 1.6;
            for (s, x) in cuadro.into_iter().zip(self.motor.muestra(&a)) {
                *s = x * g;
            }
        }
        self.controles.vivo.nivel.store(self.motor.nivel.to_bits(), Relaxed);
        self.controles.vivo.wah.store(self.motor.nivel_wah.to_bits(), Relaxed);
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for LeitoFunk {
    const VST3_CLASS_ID: [u8; 16] = *b"LeitoFunk70sV001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nice_export_vst3!(LeitoFunk);
