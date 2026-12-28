//! La ventana de X11 donde el plugin dibuja sus propios controles. En Wayland pasa por XWayland.

use super::*;
use std::cell::Cell;
use std::sync::{Arc, OnceLock};
use x11rb::connection::Connection;
use x11rb::properties::WmSizeHints;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

x11rb::atom_manager! {
    Atomos: Galletas {
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
        WM_STATE,
        _NET_SUPPORTING_WM_CHECK,
        _NET_WM_NAME,
        _NET_ACTIVE_WINDOW,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DIALOG,
        UTF8_STRING,
    }
}

struct Pantalla {
    x: RustConnection,
    raiz: Window,
    atomos: Atomos,
    escala: f32,
    /// Último tamaño conocido de cada ventana abierta, y si la persona pidió cerrarla.
    abiertas: Mutex<HashMap<Window, Abierta>>,
}

#[derive(Clone, Copy, Default)]
struct Abierta {
    tam: (i32, i32),
    /// Tamaño que cambió desde afuera y el plugin todavía no sabe.
    nuevo: Option<(i32, i32)>,
    cerrar: bool,
    fija: bool,
}

/// Xlib, que es lo que usan casi todos los plugins, cierra el programa entero ante cualquier error, aunque
/// sea inofensivo. Aquí solo se anota. Si la ventana principal ya puso su propio aviso, se deja ese.
fn aguantar_errores() {
    use std::ffi::{c_int, c_void};
    type Aviso = Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int>;
    unsafe extern "C" fn anotar(_: *mut c_void, e: *mut c_void) -> c_int {
        static YA: AtomicBool = AtomicBool::new(false);
        if !YA.swap(true, Relaxed) {
            // XErrorEvent: después de cuatro palabras van el código del error y el del pedido.
            let [error, pedido] = unsafe { *(e as *const u8).add(32).cast::<[u8; 2]>() };
            eprintln!("Un plugin hizo un pedido inválido a X11 (error {error}, pedido {pedido}); este y los siguientes se ignoran");
        }
        0
    }
    unsafe {
        let h = libc::dlopen(c"libX11.so.6".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
        let f = if h.is_null() { h } else { libc::dlsym(h, c"XSetErrorHandler".as_ptr()) };
        if f.is_null() {
            return;
        }
        let poner: unsafe extern "C" fn(Aviso) -> Aviso = std::mem::transmute(f);
        let habia = poner(Some(anotar));
        // Con `None` Xlib vuelve al suyo; así se sabe cuál es.
        poner(None);
        let de_xlib = poner(Some(anotar));
        if habia.map(|f| f as usize) != de_xlib.map(|f| f as usize) {
            poner(habia);
        }
    }
}

/// Una sola conexión para todas las ventanas. `None` si no hay servidor X.
fn pantalla() -> Option<&'static Pantalla> {
    static P: OnceLock<Option<Pantalla>> = OnceLock::new();
    P.get_or_init(|| {
        aguantar_errores();
        let (x, n) = x11rb::connect(None).ok()?;
        let raiz = x.setup().roots[n].root;
        let atomos = Atomos::new(&x).ok()?.reply().ok()?;
        let ppp: Option<f32> = x11rb::resource_manager::new_from_default(&x).ok().and_then(|d| d.get_string("Xft.dpi", "")?.trim().parse().ok());
        Some(Pantalla { x, raiz, atomos, escala: ppp.map_or(1.0, |p| (p / 96.0).clamp(1.0, 4.0)), abiertas: Default::default() })
    })
    .as_ref()
}

impl Pantalla {
    /// Anota lo que le pasó a cada ventana desde la última vez.
    fn atender(&self) {
        while let Ok(Some(e)) = self.x.poll_for_event() {
            let mut a = self.abiertas.lock().unwrap();
            match e {
                Event::ConfigureNotify(c) => {
                    if let Some(v) = a.get_mut(&c.window) {
                        let t = (c.width as i32, c.height as i32);
                        v.nuevo = (t != v.tam).then_some(t);
                    }
                }
                Event::ClientMessage(m) if m.data.as_data32()[0] == self.atomos.WM_DELETE_WINDOW => {
                    if let Some(v) = a.get_mut(&m.window) {
                        v.cerrar = true;
                    }
                }
                _ => {}
            }
        }
    }

    /// Muestra la ventana y espera a que el escritorio la reciba. yabridge busca esa señal al abrir un plugin de
    /// Windows, para saber dónde está la ventana; sin ella puede correr los clics de lugar.
    fn mostrar(&self, w: Window) {
        let tiene = |w: Window, a: Atom| self.x.get_property(false, w, a, AtomEnum::ANY, 0, 1).ok().and_then(|r| r.reply().ok()).is_some_and(|r| r.type_ != 0);
        let _ = self.x.map_window(w);
        let _ = self.x.sync();
        // Sin un escritorio que las administre no hay a quién esperar.
        if !tiene(self.raiz, self.atomos._NET_SUPPORTING_WM_CHECK) {
            return;
        }
        for _ in 0..40 {
            if tiene(w, self.atomos.WM_STATE) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn limites(&self, w: Window, t: (i32, i32), fija: bool) {
        let mut h = WmSizeHints::new();
        if fija {
            (h.min_size, h.max_size) = (Some(t), Some(t));
        }
        let _ = h.set_normal_hints(&self.x, w);
    }
}

fn id(m: Manija) -> Window {
    m as usize as Window
}

/// Cambia el tamaño del interior de la ventana.
pub fn medir(m: Manija, w: i32, alto: i32) {
    let (Some(p), false) = (pantalla(), m.is_null() || w <= 0 || alto <= 0) else { return };
    let (w, alto) = (w.min(16_000), alto.min(16_000));
    if let Some(a) = p.abiertas.lock().unwrap().get_mut(&id(m)) {
        (a.tam, a.nuevo) = ((w, alto), None);
        p.limites(id(m), a.tam, a.fija);
    }
    let _ = p.x.configure_window(id(m), &ConfigureWindowAux::new().width(w as u32).height(alto as u32));
    let _ = p.x.sync();
}

/// En X11 cada plugin atiende sus propios mensajes y no le quita cuadros a la principal.
pub fn proximo_cuadro(_: std::time::Duration) {}

pub struct Ventana {
    m: Manija,
    plugin: Arc<Plugin>,
    cerrada: Cell<bool>,
    /// Hasta cuándo se le sigue preguntando el tamaño, si no lo ha dicho.
    sin_medida: Cell<Option<std::time::Instant>>,
}

impl Ventana {
    /// `duena` es la ventana principal: la del plugin queda siempre encima de ella.
    pub fn abrir(plugin: Arc<Plugin>, titulo: &str, duena: Manija) -> Result<Self, String> {
        let p = pantalla().ok_or("Las ventanas de los plugins necesitan X11 o XWayland")?;
        plugin.f.preparar_vista(p.escala).inspect_err(|_| plugin.f.quitar_vista())?;
        let (w, h, estira) = plugin.f.medida().unwrap_or((PROVISIONAL.0, PROVISIONAL.1, true));
        let (w, h) = (w.clamp(1, 16_000), h.clamp(1, 16_000));
        let crear = || -> Result<Window, Box<dyn std::error::Error>> {
            let v = p.x.generate_id()?;
            let aux = CreateWindowAux::new().background_pixel(0).event_mask(EventMask::STRUCTURE_NOTIFY);
            // Con 0 en profundidad y visual se heredan los de la raíz.
            p.x.create_window(0, v, p.raiz, 0, 0, w as u16, h as u16, 0, WindowClass::INPUT_OUTPUT, 0, &aux)?.check()?;
            p.x.change_property8(PropMode::REPLACE, v, AtomEnum::WM_NAME, AtomEnum::STRING, titulo.as_bytes())?;
            p.x.change_property8(PropMode::REPLACE, v, p.atomos._NET_WM_NAME, p.atomos.UTF8_STRING, titulo.as_bytes())?;
            p.x.change_property8(PropMode::REPLACE, v, AtomEnum::WM_CLASS, AtomEnum::STRING, b"leito-studio\0leito-studio\0")?;
            p.x.change_property32(PropMode::REPLACE, v, p.atomos.WM_PROTOCOLS, AtomEnum::ATOM, &[p.atomos.WM_DELETE_WINDOW])?;
            // Los escritorios de mosaico, como Hyprland, dejan flotar los diálogos en vez de estirarlos.
            p.x.change_property32(PropMode::REPLACE, v, p.atomos._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, &[p.atomos._NET_WM_WINDOW_TYPE_DIALOG])?;
            if !duena.is_null() {
                p.x.change_property32(PropMode::REPLACE, v, AtomEnum::WM_TRANSIENT_FOR, AtomEnum::WINDOW, &[id(duena)])?;
            }
            // El plugin usa otra conexión: la ventana tiene que existir antes de dársela.
            p.x.sync()?;
            Ok(v)
        };
        let v = crear().map_err(|e| {
            plugin.f.quitar_vista();
            format!("No se pudo crear la ventana: {e}")
        })?;
        let m = v as usize as Manija;
        p.abiertas.lock().unwrap().insert(v, Abierta { tam: (w, h), fija: !estira, ..Default::default() });
        plugin.buzon.ventana.store(v as u64, Relaxed);
        // Si algo falla de aquí en adelante, soltar `ventana` deshace todo.
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let ventana = Ventana { m, plugin, cerrada: Cell::new(false), sin_medida: Cell::new(Some(limite)) };
        // Con el tamaño que se sepa hasta ahora.
        medir(m, w, h);
        p.mostrar(v);
        ventana.plugin.buzon.pidio.store(false, Relaxed);
        ventana.plugin.f.poner_vista(m)?;
        ventana.tomar_medida();
        Ok(ventana)
    }

    /// Le da a la ventana el tamaño que diga el plugin, si ya lo dice.
    fn tomar_medida(&self) -> bool {
        let (Some(p), Some((w, h, estira))) = (pantalla(), self.plugin.f.medida()) else { return false };
        if let Some(a) = p.abiertas.lock().unwrap().get_mut(&id(self.m)) {
            a.fija = !estira;
        }
        if !self.plugin.buzon.pidio.load(Relaxed) {
            medir(self.m, w, h);
        }
        self.sin_medida.set(None);
        true
    }

    /// Atiende lo que pasó con la ventana y dice si ya la cerraron. Se llama en cada cuadro.
    pub fn cerrada(&self) -> bool {
        let Some(p) = pantalla() else { return true };
        p.atender();
        if let Some(limite) = self.sin_medida.get()
            && !self.tomar_medida()
            && std::time::Instant::now() > limite
        {
            self.sin_medida.set(None);
        }
        let nuevo = {
            let mut a = p.abiertas.lock().unwrap();
            let Some(a) = a.get_mut(&id(self.m)) else { return true };
            self.cerrada.set(self.cerrada.get() || a.cerrar);
            // Un escritorio puede estirar aunque se le pida que no; el plugin de tamaño fijo se queda como está.
            let t = a.nuevo.take().inspect(|t| a.tam = *t);
            t.filter(|_| !a.fija)
        };
        if let (Some((w, h)), false) = (nuevo, self.cerrada.get()) {
            self.plugin.f.estirar_vista(w, h);
        }
        self.cerrada.get()
    }

    /// Si la ventana mide lo que dice el plugin. Dónde queda lo decide el escritorio.
    pub fn entera(&self) -> bool {
        let Some(p) = pantalla() else { return false };
        let a = p.abiertas.lock().unwrap().get(&id(self.m)).copied().unwrap_or_default();
        let hijo = || {
            let h = *p.x.query_tree(id(self.m)).ok()?.reply().ok()?.children.first()?;
            let g = p.x.get_geometry(h).ok()?.reply().ok()?;
            Some((g.width as i32, g.height as i32))
        };
        let hijo = hijo();
        println!("      ventana {:?}, plugin {hijo:?}", a.tam);
        hijo.is_none_or(|h| h == a.tam)
    }

    pub fn al_frente(&self) {
        let Some(p) = pantalla() else { return };
        let e = ClientMessageEvent::new(32, id(self.m), p.atomos._NET_ACTIVE_WINDOW, [1, 0, 0, 0, 0]);
        let _ = p.x.send_event(false, p.raiz, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, e);
        let _ = p.x.configure_window(id(self.m), &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        let _ = p.x.flush();
    }
}

impl Drop for Ventana {
    fn drop(&mut self) {
        self.plugin.f.quitar_vista();
        self.plugin.buzon.ventana.store(0, Relaxed);
        if let Some(p) = pantalla() {
            p.abiertas.lock().unwrap().remove(&id(self.m));
            let _ = p.x.destroy_window(id(self.m));
            let _ = p.x.sync();
        }
    }
}
