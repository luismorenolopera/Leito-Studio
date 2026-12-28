//! El Leito Lama: un gato que canta. Un VST3 de una sola voz, con vocales que se mueven y eco.

mod ventana;
pub mod voz;

use nice_plug::prelude::*;
use nice_plug_egui::{EguiEditor, EguiEditorState, EguiNiceSettings, RepaintNotifier, create_egui_editor};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use ventana::Ventana;
use voz::{Gestos, Voz};

#[derive(Params)]
pub struct Controles {
    #[id = "vocal"]
    pub vocal: FloatParam,
    #[id = "garganta"]
    pub garganta: FloatParam,
    #[id = "silabas"]
    pub silabas: FloatParam,
    #[id = "deslizar"]
    pub deslizar: FloatParam,
    #[id = "cabeza"]
    pub cabeza: FloatParam,
    #[id = "vibrato"]
    pub vibrato: FloatParam,
    #[id = "eco"]
    pub eco: FloatParam,
    #[id = "volumen"]
    pub volumen: FloatParam,
}

impl Default for Controles {
    fn default() -> Self {
        let por_ciento = |nombre: &str, v: f32| FloatParam::new(nombre, v, FloatRange::Linear { min: 0.0, max: 1.0 }).with_unit(" %").with_value_to_string(formatters::v2s_f32_percentage(0)).with_string_to_value(formatters::s2v_f32_percentage());
        let vocal = |v: f32| ["u", "o", "a", "e", "i"][(v * 4.0).round() as usize % 5].to_string();
        Controles {
            vocal: FloatParam::new("Vocal", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 }).with_smoother(SmoothingStyle::Linear(15.0)).with_value_to_string(Arc::new(vocal)),
            garganta: por_ciento("Garganta", 0.0),
            silabas: por_ciento("Sílabas", 0.6),
            deslizar: por_ciento("Deslizar", 0.35),
            cabeza: por_ciento("Cabeza", 0.5),
            vibrato: por_ciento("Vibrato", 0.4),
            eco: por_ciento("Eco", 0.35),
            volumen: por_ciento("Volumen", 0.7).with_smoother(SmoothingStyle::Linear(15.0)),
        }
    }
}

/// Lo que comparten el sonido y la ventana.
pub struct Vivo {
    /// Nota que pide el panel; NaN si no lo están tocando.
    mano: AtomicU32,
    volumen: AtomicU32,
    vocal: AtomicU32,
}

impl Default for Vivo {
    fn default() -> Self {
        Vivo { mano: AtomicU32::new(f32::NAN.to_bits()), volumen: AtomicU32::new(0), vocal: AtomicU32::new(0.5f32.to_bits()) }
    }
}

impl Vivo {
    pub fn tocar(&self, nota: Option<f32>) {
        self.mano.store(nota.unwrap_or(f32::NAN).to_bits(), Relaxed);
    }
    pub fn mano(&self) -> Option<f32> {
        Some(f32::from_bits(self.mano.load(Relaxed))).filter(|v| v.is_finite())
    }
    pub fn boca(&self) -> (f32, f32) {
        (f32::from_bits(self.volumen.load(Relaxed)), f32::from_bits(self.vocal.load(Relaxed)))
    }
}

pub struct LeitoLama {
    controles: Arc<Controles>,
    vivo: Arc<Vivo>,
    /// Dice si la ventana está abierta.
    pantalla: Arc<EguiEditorState>,
    voz: Voz,
}

impl Default for LeitoLama {
    fn default() -> Self {
        let medida = nice_plug::editor::dpi::LogicalSize::new(ventana::ANCHO as f64, ventana::ALTO as f64);
        LeitoLama { controles: Default::default(), vivo: Default::default(), pantalla: EguiEditorState::from_size(medida, 1.0), voz: Voz::nueva(48_000.0) }
    }
}

impl Plugin for LeitoLama {
    const NAME: &'static str = "El Leito Lama";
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
        create_egui_editor(self.pantalla.clone(), RepaintNotifier::new(), EguiNiceSettings::new().with_tile("El Leito Lama"), Ventana::nueva(self.controles.clone(), self.vivo.clone()))
    }

    fn activate(&mut self, _: &AudioIOLayout, c: &BufferConfig, _: &mut impl ActivateContext<Self>) -> bool {
        self.voz = Voz::nueva(c.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.voz.callar();
    }

    fn process(&mut self, b: &mut Buffer, _: &mut AuxiliaryBuffers, cx: &mut impl ProcessContext<Self>) -> ProcessStatus {
        self.voz.tempo(cx.transport().tempo.unwrap_or(120.0) as f32);
        // Si cierran la ventana con el dedo puesto, que no se quede cantando.
        let (c, mano) = (self.controles.clone(), self.vivo.mano().filter(|_| self.pantalla.is_open()));
        let mut sigue = cx.next_event();
        for (i, cuadro) in b.iter_samples().enumerate() {
            while let Some(e) = sigue {
                if e.timing() > i as u32 {
                    break;
                }
                match e {
                    NoteEvent::NoteOn { key, velocity, .. } => key.number().into_iter().for_each(|k| self.voz.apretar(k as f32, velocity)),
                    NoteEvent::NoteOff { key, .. } => key.number().into_iter().for_each(|k| self.voz.soltar(k as f32)),
                    _ => {}
                }
                sigue = cx.next_event();
            }
            let g = Gestos {
                vocal: c.vocal.smoothed.next(),
                garganta: c.garganta.value(),
                silabas: c.silabas.value(),
                deslizar: c.deslizar.value().powi(2) * 0.8,
                cabeza: c.cabeza.value(),
                vibrato: c.vibrato.value(),
                eco: c.eco.value(),
            };
            let v = c.volumen.smoothed.next();
            for (s, x) in cuadro.into_iter().zip(self.voz.muestra(&g, mano)) {
                *s = x * v * v * 1.6;
            }
        }
        let (volumen, vocal) = self.voz.boca();
        self.vivo.volumen.store(volumen.to_bits(), Relaxed);
        self.vivo.vocal.store(vocal.to_bits(), Relaxed);
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for LeitoLama {
    const VST3_CLASS_ID: [u8; 16] = *b"ElLeitoLamaVoz01";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nice_export_vst3!(LeitoLama);
