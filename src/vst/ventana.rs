//! La ventana de Windows donde el plugin dibuja sus propios controles.

use super::*;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

struct Datos {
    plugin: Arc<Plugin>,
    cerrada: Cell<bool>,
    lista: Cell<bool>,
}

pub struct Ventana {
    h: Manija,
    datos: Box<Datos>,
}

fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn mensajes(h: Manija, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let d = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Datos).as_ref();
        match (m, d) {
            (WM_CLOSE, Some(d)) => {
                // Se cierra en el próximo cuadro, fuera de los mensajes del plugin.
                d.cerrada.set(true);
                ShowWindow(h, SW_HIDE);
                0
            }
            (WM_SIZE, Some(d)) if d.lista.get() && w as u32 != SIZE_MINIMIZED && !d.plugin.buzon.ajustando.load(Relaxed) => {
                d.plugin.f.estirar_vista((l & 0xffff) as i32, ((l >> 16) & 0xffff) as i32);
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// Cambia el tamaño del interior de la ventana.
pub fn medir(h: Manija, w: i32, alto: i32) {
    if h.is_null() || w <= 0 || alto <= 0 {
        return;
    }
    unsafe {
        let mut r = RECT { left: 0, top: 0, right: w, bottom: alto };
        AdjustWindowRectExForDpi(&mut r, GetWindowLongPtrW(h, GWL_STYLE) as u32, 0, GetWindowLongPtrW(h, GWL_EXSTYLE) as u32, GetDpiForWindow(h));
        SetWindowPos(h, null_mut(), 0, 0, r.right - r.left, r.bottom - r.top, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

impl Ventana {
    /// `duena` es la ventana principal: la del plugin queda siempre encima de ella.
    pub fn abrir(plugin: Arc<Plugin>, titulo: &str, duena: Manija) -> Result<Self, String> {
        unsafe {
            let escala = if duena.is_null() { 1.0 } else { GetDpiForWindow(duena) as f32 / 96.0 };
            let clase = ancho("LeitoStudioPlugin");
            let modulo = GetModuleHandleW(null());
            // Si ya está registrada, falla y no importa.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(mensajes),
                hInstance: modulo,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: GetStockObject(BLACK_BRUSH),
                lpszClassName: clase.as_ptr(),
                ..std::mem::zeroed()
            });
            plugin.f.preparar_vista(escala).inspect_err(|_| plugin.f.quitar_vista())?;
            let (w, h, estira) = plugin.f.medida().unwrap_or((PROVISIONAL.0, PROVISIONAL.1, true));
            let estilo = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN | if estira { WS_THICKFRAME } else { 0 };
            let hwnd = CreateWindowExW(0, clase.as_ptr(), ancho(titulo).as_ptr(), estilo, CW_USEDEFAULT, CW_USEDEFAULT, w, h, duena, null_mut(), modulo, null());
            if hwnd.is_null() {
                plugin.f.quitar_vista();
                return Err("Windows no pudo crear la ventana".into());
            }
            plugin.buzon.ventana.store(hwnd as usize as u64, Relaxed);
            // Si algo falla de aquí en adelante, soltar `v` deshace todo.
            let v = Ventana { h: hwnd, datos: Box::new(Datos { plugin: plugin.clone(), cerrada: Cell::new(false), lista: Cell::new(false) }) };
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, &*v.datos as *const Datos as isize);
            medir(hwnd, w, h);
            plugin.f.poner_vista(hwnd)?;
            if let Some((w, h, _)) = plugin.f.medida() {
                medir(hwnd, w, h);
            }
            v.datos.lista.set(true);
            ShowWindow(hwnd, SW_SHOW);
            Ok(v)
        }
    }

    pub fn cerrada(&self) -> bool {
        self.datos.cerrada.get()
    }

    pub fn al_frente(&self) {
        unsafe { SetForegroundWindow(self.h) };
    }
}

impl Drop for Ventana {
    fn drop(&mut self) {
        self.datos.lista.set(false);
        self.datos.plugin.f.quitar_vista();
        self.datos.plugin.buzon.ventana.store(0, Relaxed);
        unsafe {
            SetWindowLongPtrW(self.h, GWLP_USERDATA, 0);
            DestroyWindow(self.h);
        }
    }
}
