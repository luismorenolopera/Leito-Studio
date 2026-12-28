//! Dos VST3 mínimos para las pruebas, hechos con nice-plug: un sinte de senos y una ganancia.

use nice_plug::prelude::*;
use nice_plug_core::context::gui::GuiContext;
use nice_plug_core::editor::dpi::NativeSize;
use nice_plug_core::editor::{EditorHandle, HostMethods, SpawnedEditor};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Una ventana hija que solo se pinta de un color. En Windows es un letrero; en Linux, un rectángulo.
#[cfg(not(windows))]
mod hija {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::*;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    pub struct Hija(RustConnection, Window);

    impl Hija {
        pub fn nueva(padre: usize, _: &str, w: i32, h: i32) -> Option<Self> {
            let (x, n) = x11rb::connect(None).ok()?;
            let id = x.generate_id().ok()?;
            let blanco = x.setup().roots[n].white_pixel;
            x.create_window(0, id, padre as u32, 0, 0, w as u16, h as u16, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new().background_pixel(blanco)).ok()?.check().ok()?;
            x.map_window(id).ok()?;
            x.sync().ok()?;
            Some(Hija(x, id))
        }
        #[allow(dead_code)]
        pub fn medir(&self, w: i32, h: i32) {
            let _ = self.0.configure_window(self.1, &ConfigureWindowAux::new().width(w as u32).height(h as u32));
            let _ = self.0.sync();
        }
    }

    impl Drop for Hija {
        fn drop(&mut self) {
            let _ = self.0.destroy_window(self.1);
            let _ = self.0.sync();
        }
    }
}

#[cfg(windows)]
mod hija {
    use windows_sys::Win32::UI::WindowsAndMessaging as w;

    pub struct Hija(isize);

    impl Hija {
        pub fn nueva(padre: usize, titulo: &str, ancho: i32, alto: i32) -> Option<Self> {
            let t = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
            let h = unsafe {
                w::CreateWindowExW(0, t("STATIC").as_ptr(), t(titulo).as_ptr(), w::WS_CHILD | w::WS_VISIBLE, 0, 0, ancho, alto, padre as _, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
            };
            (!h.is_null()).then_some(Hija(h as isize))
        }
        #[allow(dead_code)]
        pub fn medir(&self, ancho: i32, alto: i32) {
            unsafe { w::MoveWindow(self.0 as _, 0, 0, ancho, alto, 1) };
        }
    }

    impl Drop for Hija {
        fn drop(&mut self) {
            unsafe { w::DestroyWindow(self.0 as _) };
        }
    }
}

#[derive(Params)]
struct Params_ {
    #[id = "nivel"]
    nivel: FloatParam,
    #[id = "modo"]
    modo: IntParam,
}

impl Default for Params_ {
    fn default() -> Self {
        Params_ { nivel: FloatParam::new("Nivel", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 }), modo: IntParam::new("Modo", 0, IntRange::Linear { min: 0, max: 3 }) }
    }
}

// ---------- El editor, que se puede estirar ----------

use hija::Hija;

struct Vista(Arc<[AtomicU32; 2]>);

#[derive(Debug)]
struct Nunca;
impl std::fmt::Display for Nunca {
    fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result {
        Ok(())
    }
}
impl std::error::Error for Nunca {}

impl EditorHandle for Vista {
    type Window = Hija;
    type Error = Nunca;
    fn run_until_closed(_: Hija) -> Result<(), Nunca> {
        Ok(())
    }
    fn set_parent(&self, _: ParentWindowHandle, _: &Hija) -> Result<(), Nunca> {
        Ok(())
    }
    fn show(&self, _: &Hija) -> Result<(), Nunca> {
        Ok(())
    }
    fn hide(&self, _: &Hija) -> Result<(), Nunca> {
        Ok(())
    }
    fn set_size(&self, t: NativeSize<u32>, v: &Hija) -> Result<(), Nunca> {
        self.0[0].store(t.width, Relaxed);
        self.0[1].store(t.height, Relaxed);
        v.medir(t.width as i32, t.height as i32);
        Ok(())
    }
    fn host_main_thread_callback(&self, _: &Hija) {}
    fn param_value_changed(&self, _: &str, _: f32) {}
    fn param_modulation_changed(&self, _: &str, _: f32) {}
}

struct Dibujo(Arc<[AtomicU32; 2]>);

impl Editor for Dibujo {
    type Handle = Vista;
    fn spawn(&self, padre: Option<ParentWindowHandle>, _: bool, _: Option<f64>, _: GuiContext, _: Option<HostMethods>) -> Result<SpawnedEditor<Vista>, Box<dyn std::error::Error>> {
        let padre = match padre {
            Some(ParentWindowHandle::Win32Hwnd(p)) => p.get() as usize,
            Some(ParentWindowHandle::XcbWindow(p)) => p.get() as usize,
            Some(ParentWindowHandle::XlibWindow(p)) => p as usize,
            _ => return Err("sin ventana".into()),
        };
        let NativeSize { width, height } = self.size();
        let window = Hija::nueva(padre, "Ventana de prueba VST3", width as i32, height as i32).ok_or("no se pudo crear")?;
        Ok(SpawnedEditor { handle: Vista(self.0.clone()), window })
    }
    fn size(&self) -> NativeSize<u32> {
        NativeSize { width: self.0[0].load(Relaxed), height: self.0[1].load(Relaxed) }
    }
    fn resize_hint(&self) -> ResizeHint {
        ResizeHint::resizable()
    }
}

// ---------- El sinte ----------

struct Sinte {
    params: Arc<Params_>,
    fs: f32,
    /// Por tono: suena y en qué fase va.
    notas: [Option<f32>; 128],
}

impl Default for Sinte {
    fn default() -> Self {
        Sinte { params: Default::default(), fs: 44100.0, notas: [None; 128] }
    }
}

impl Plugin for Sinte {
    const NAME: &'static str = "Prueba Tres";
    const VENDOR: &'static str = "Leito";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = "1.0.0";
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() }];
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    type Editor = Dibujo;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }
    fn editor(&mut self, _: AsyncExecutor<Self>) -> Option<Dibujo> {
        Some(Dibujo(Arc::new([AtomicU32::new(320), AtomicU32::new(180)])))
    }
    fn activate(&mut self, _: &AudioIOLayout, c: &BufferConfig, _: &mut impl ActivateContext<Self>) -> bool {
        self.fs = c.sample_rate;
        true
    }
    fn reset(&mut self) {
        self.notas = [None; 128];
    }
    fn process(&mut self, b: &mut Buffer, _: &mut AuxiliaryBuffers, cx: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let mut sigue = cx.next_event();
        for (i, cuadro) in b.iter_samples().enumerate() {
            while let Some(e) = sigue {
                if e.timing() > i as u32 {
                    break;
                }
                match e {
                    NoteEvent::NoteOn { key, .. } => self.notas[key.number().unwrap() as usize] = Some(0.0),
                    NoteEvent::NoteOff { key, .. } => self.notas[key.number().unwrap() as usize] = None,
                    _ => {}
                }
                sigue = cx.next_event();
            }
            let mut s = 0.0;
            for (t, f) in self.notas.iter_mut().enumerate() {
                let Some(f) = f else { continue };
                *f += 440.0 * 2f32.powf((t as f32 - 69.0) / 12.0) / self.fs;
                s += (*f * std::f32::consts::TAU).sin();
            }
            for v in cuadro {
                *v = s * self.params.nivel.value();
            }
        }
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for Sinte {
    const VST3_CLASS_ID: [u8; 16] = *b"LeitoStudioSint1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument];
}

// ---------- La ganancia ----------

#[derive(Default)]
struct Ganancia(Arc<Params_>);

impl Plugin for Ganancia {
    const NAME: &'static str = "Prueba Ganancia";
    const VENDOR: &'static str = "Leito";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = "1.0.0";
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] =
        &[AudioIOLayout { main_input_channels: NonZeroU32::new(2), main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() }];
    type Editor = ();
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.0.clone()
    }
    fn activate(&mut self, _: &AudioIOLayout, _: &BufferConfig, cx: &mut impl ActivateContext<Self>) -> bool {
        cx.set_latency_samples(480);
        true
    }
    fn process(&mut self, b: &mut Buffer, _: &mut AuxiliaryBuffers, _: &mut impl ProcessContext<Self>) -> ProcessStatus {
        for cuadro in b.iter_samples() {
            for v in cuadro {
                *v *= self.0.nivel.value();
            }
        }
        ProcessStatus::Normal
    }
}

impl Vst3Plugin for Ganancia {
    const VST3_CLASS_ID: [u8; 16] = *b"LeitoStudioGana1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx];
}

nice_export_vst3!(Sinte, Ganancia);
