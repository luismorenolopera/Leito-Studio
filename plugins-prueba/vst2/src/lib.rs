//! Un VST2 mínimo para las pruebas: entrada × nivel + un seno por nota, desde la muestra exacta.

#![allow(deprecated)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use vst::api;
use vst::editor::Editor;
use vst::prelude::*;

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

struct Params(AtomicU32);

impl PluginParameters for Params {
    fn get_parameter(&self, _: i32) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    fn set_parameter(&self, _: i32, v: f32) {
        self.0.store(v.to_bits(), Relaxed);
    }
    fn get_parameter_name(&self, _: i32) -> String {
        "Nivel".into()
    }
    fn get_parameter_text(&self, _: i32) -> String {
        format!("{:.2}", self.get_parameter(0))
    }
    fn get_bank_data(&self) -> Vec<u8> {
        self.0.load(Relaxed).to_be_bytes().to_vec()
    }
    fn load_bank_data(&self, d: &[u8]) {
        self.0.store(u32::from_be_bytes(d.try_into().unwrap()), Relaxed);
    }
}

struct Ventana(Option<hija::Hija>);

impl Editor for Ventana {
    fn size(&self) -> (i32, i32) {
        (300, 160)
    }
    fn position(&self) -> (i32, i32) {
        (0, 0)
    }
    fn open(&mut self, padre: *mut std::ffi::c_void) -> bool {
        self.0 = hija::Hija::nueva(padre as usize, "Ventana de prueba VST2", 300, 160);
        self.0.is_some()
    }
    fn close(&mut self) {
        self.0 = None;
    }
    fn is_open(&mut self) -> bool {
        self.0.is_some()
    }
}

struct Prueba {
    params: Arc<Params>,
    fs: f32,
    /// (tono, muestra dentro del bloque en que empieza, en que termina)
    notas: Vec<(u8, i32, i32)>,
    fase: [f32; 128],
}

#[cfg(windows)]
fn soy_el_malo() -> bool {
    let malo: Vec<u16> = "se_cae.dll\0".encode_utf16().collect();
    !unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(malo.as_ptr()) }.is_null()
}

#[cfg(not(windows))]
fn soy_el_malo() -> bool {
    std::fs::read_to_string("/proc/self/maps").is_ok_and(|m| m.contains("/se_cae.so"))
}

impl Plugin for Prueba {
    fn new(_: HostCallback) -> Self {
        // Copiado con este nombre hace de plugin dañado.
        if soy_el_malo() {
            unsafe { std::ptr::null_mut::<u32>().write_volatile(1) };
        }
        Prueba { params: Arc::new(Params(AtomicU32::new(0.5f32.to_bits()))), fs: 44100.0, notas: Vec::with_capacity(64), fase: [0.0; 128] }
    }
    fn get_info(&self) -> Info {
        Info { name: "Prueba Dos".into(), vendor: "Leito".into(), unique_id: 71_002, category: Category::Synth, inputs: 2, outputs: 2, parameters: 1, preset_chunks: true, ..Default::default() }
    }
    fn set_sample_rate(&mut self, fs: f32) {
        self.fs = fs;
    }
    fn process_events(&mut self, e: &api::Events) {
        for e in e.events() {
            let Event::Midi(m) = e else { continue };
            match m.data[0] & 0xf0 {
                0x90 => {
                    self.fase[m.data[1] as usize] = 0.0;
                    self.notas.push((m.data[1], m.delta_frames, i32::MAX));
                }
                0x80 => self.notas.iter_mut().filter(|n| n.0 == m.data[1] && n.2 == i32::MAX).for_each(|n| n.2 = m.delta_frames),
                0xB0 if m.data[1] == 120 => self.notas.clear(),
                _ => {}
            }
        }
    }
    fn process(&mut self, b: &mut AudioBuffer<f32>) {
        let nivel = self.params.get_parameter(0);
        let n = b.samples();
        let (ent, mut sal) = b.split();
        for i in 0..n {
            let mut s = 0.0;
            for x in self.notas.iter().filter(|x| x.1 <= i as i32 && (i as i32) < x.2) {
                let f = &mut self.fase[x.0 as usize];
                *f += 440.0 * 2f32.powf((x.0 as f32 - 69.0) / 12.0) / self.fs;
                s += (*f * std::f32::consts::TAU).sin();
            }
            for c in 0..2 {
                sal.get_mut(c)[i] = (ent.get(c)[i] + s) * nivel;
            }
        }
        self.notas.retain(|x| x.2 == i32::MAX);
        self.notas.iter_mut().for_each(|x| x.1 = 0);
    }
    fn can_do(&self, c: CanDo) -> Supported {
        if matches!(c, CanDo::ReceiveMidiEvent) { Supported::Yes } else { Supported::Maybe }
    }
    fn get_parameter_object(&mut self) -> Arc<dyn PluginParameters> {
        self.params.clone()
    }
    fn get_editor(&mut self) -> Option<Box<dyn Editor>> {
        Some(Box::new(Ventana(None)))
    }
}

vst::plugin_main!(Prueba);
