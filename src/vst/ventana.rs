//! La ventana de Windows donde el plugin dibuja sus propios controles.

use super::*;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, GetMonitorInfoW, GetStockObject, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, RDW_INTERNALPAINT, RDW_UPDATENOW, RedrawWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

struct Datos {
    plugin: Arc<Plugin>,
    cerrada: Cell<bool>,
    lista: Cell<bool>,
    /// Tamaño del interior que pidió el plugin o puso la persona.
    medida: Cell<(i32, i32)>,
}

thread_local! {
    /// Cuándo le toca dibujarse de nuevo a la ventana principal.
    static PLAZO: Cell<Option<Instant>> = const { Cell::new(None) };
    /// La principal, mientras haya ventanas de plugins, y cuántas hay.
    static PRINCIPAL: Cell<(Manija, u32)> = const { Cell::new((null_mut(), 0)) };
}

/// La principal avisa en cuánto espera volver a dibujarse.
pub fn proximo_cuadro(espera: Duration) {
    PLAZO.set(Some(Instant::now() + espera));
}

/// Se llama con cada mensaje. Un plugin que se dibuja sin parar no deja que la cola se vacíe, y la principal solo
/// pide redibujarse cuando se vacía: se quedaría quieta. Si ya va tarde, se dibuja de una vez.
pub fn rescatar_principal() {
    let (h, n) = PRINCIPAL.get();
    if n > 0 && !h.is_null() && PLAZO.get().is_some_and(|t| Instant::now() > t + Duration::from_millis(10)) {
        // Ella misma pone el próximo plazo. Si está minimizada no se dibuja, y no hay que insistir.
        PLAZO.set(None);
        unsafe { RedrawWindow(h, null(), null_mut(), RDW_INTERNALPAINT | RDW_UPDATENOW) };
    }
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
                let t = ((l & 0xffff) as i32, ((l >> 16) & 0xffff) as i32);
                d.medida.set(t);
                d.plugin.f.estirar_vista(t.0, t.1);
                0
            }
            // Pasó a una pantalla con otra escala: cambia el borde, no lo de adentro.
            (WM_DPICHANGED, Some(d)) => {
                let t = d.medida.get();
                estirar(h, t.0, t.1);
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// La parte de la pantalla donde está `h` que no tapa la barra de tareas.
fn area_util(h: Manija) -> RECT {
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
        i.rcWork
    }
}

/// Cambia el tamaño del interior de la ventana, sin que se salga de la pantalla.
pub fn medir(h: Manija, w: i32, alto: i32) {
    estirar(h, w, alto);
    if !h.is_null() {
        unsafe {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(h, &mut r);
            acomodar(h, r.left, r.top);
        }
    }
}

/// Pone la ventana ahí, o lo más cerca que quepa. Si es más grande que la pantalla, se ve desde arriba.
fn acomodar(h: Manija, x: i32, y: i32) {
    unsafe {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(h, &mut r);
        let p = area_util(h);
        let x = x.min(p.right - (r.right - r.left)).max(p.left);
        let y = y.min(p.bottom - (r.bottom - r.top)).max(p.top);
        SetWindowPos(h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn estirar(h: Manija, w: i32, alto: i32) {
    if h.is_null() || w <= 0 || alto <= 0 {
        return;
    }
    unsafe {
        if let Some(d) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Datos).as_ref() {
            d.medida.set((w, alto));
        }
        let mut r = RECT { left: 0, top: 0, right: w, bottom: alto };
        AdjustWindowRectExForDpi(&mut r, GetWindowLongPtrW(h, GWL_STYLE) as u32, 0, GetWindowLongPtrW(h, GWL_EXSTYLE) as u32, GetDpiForWindow(h));
        SetWindowPos(h, null_mut(), 0, 0, r.right - r.left, r.bottom - r.top, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// La pone en el centro de `duena`, o de la pantalla si no hay.
fn centrar(h: Manija, duena: Manija) {
    unsafe {
        let cero = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let (mut r, mut d) = (cero, cero);
        GetWindowRect(h, &mut r);
        if duena.is_null() || IsIconic(duena) != 0 || GetWindowRect(duena, &mut d) == 0 {
            d = area_util(h);
        }
        let (x, y) = ((d.left + d.right - r.right + r.left) / 2, (d.top + d.bottom - r.bottom + r.top) / 2);
        // Primero pasa a esa pantalla; luego se acomoda dentro de ella.
        SetWindowPos(h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        acomodar(h, x, y);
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
            let v = Ventana { h: hwnd, datos: Box::new(Datos { plugin: plugin.clone(), cerrada: Cell::new(false), lista: Cell::new(false), medida: Cell::new((w, h)) }) };
            PRINCIPAL.set((duena, PRINCIPAL.get().1 + 1));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, &*v.datos as *const Datos as isize);
            // Nace en la pantalla de la principal, para que el plugin tome de una vez su escala.
            centrar(hwnd, duena);
            medir(hwnd, w, h);
            plugin.buzon.pidio.store(false, Relaxed);
            plugin.f.poner_vista(hwnd)?;
            if let (Some((w, h, _)), false) = (plugin.f.medida(), plugin.buzon.pidio.load(Relaxed)) {
                medir(hwnd, w, h);
            }
            centrar(hwnd, duena);
            v.datos.lista.set(true);
            ShowWindow(hwnd, SW_SHOW);
            Ok(v)
        }
    }

    pub fn cerrada(&self) -> bool {
        self.datos.cerrada.get()
    }

    pub fn entera(&self) -> bool {
        unsafe {
            let cero = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let (mut dentro, mut hijo, mut fuera) = (cero, cero, cero);
            GetClientRect(self.h, &mut dentro);
            GetWindowRect(GetWindow(self.h, GW_CHILD), &mut hijo);
            GetWindowRect(self.h, &mut fuera);
            let p = area_util(self.h);
            println!("      dentro {}x{}, plugin {}x{}, ventana {},{} a {},{}, pantalla {},{} a {},{}", dentro.right, dentro.bottom, hijo.right - hijo.left, hijo.bottom - hijo.top, fuera.left, fuera.top, fuera.right, fuera.bottom, p.left, p.top, p.right, p.bottom);
            hijo.right - hijo.left == dentro.right && hijo.bottom - hijo.top == dentro.bottom && fuera.top >= p.top && fuera.bottom <= p.bottom && fuera.left >= p.left && fuera.right <= p.right
        }
    }

    pub fn al_frente(&self) {
        unsafe { SetForegroundWindow(self.h) };
    }
}

impl Drop for Ventana {
    fn drop(&mut self) {
        PRINCIPAL.set((PRINCIPAL.get().0, PRINCIPAL.get().1 - 1));
        self.datos.lista.set(false);
        self.datos.plugin.f.quitar_vista();
        self.datos.plugin.buzon.ventana.store(0, Relaxed);
        unsafe {
            SetWindowLongPtrW(self.h, GWLP_USERDATA, 0);
            DestroyWindow(self.h);
        }
    }
}
