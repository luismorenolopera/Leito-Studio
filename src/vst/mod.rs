//! Plugins VST2 y VST3. Aquí está lo común; cada formato vive en su archivo.
//!
//! Hay dos hilos: la interfaz crea, configura, guarda y muestra los plugins, y el audio solo llama
//! a `procesar`. Los plugins siempre se crean y se liberan en el hilo de la interfaz.

pub mod buscar;
#[cfg(test)]
mod pruebas;
mod v2;
mod v3;
#[cfg(windows)]
pub mod ventana;
#[cfg(not(windows))]
#[path = "ventana_x11.rs"]
pub mod ventana;

use crate::modelo::{DatosPlugin, Destino, Estado, Ficha, Formato, Proyecto};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Una ventana del sistema: HWND en Windows y el número de la ventana en X11.
pub type Manija = *mut std::ffi::c_void;

/// Una nota dentro de un bloque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Evento {
    pub espera: u32,
    pub tono: u8,
    pub fuerza: f32,
    pub enciende: bool,
}

/// Lo que un plugin puede preguntar sobre la canción.
#[derive(Clone, Copy, Debug, Default)]
pub struct Transporte {
    pub tempo: f64,
    /// Posición en negras al empezar el bloque.
    pub negras: f64,
    pub muestra: f64,
    pub tocando: bool,
}

#[derive(Clone, Debug)]
pub struct ParamPlugin {
    pub id: u32,
    pub nombre: String,
    pub unidad: String,
    /// Posiciones además de la primera; 0 si es continuo.
    pub pasos: u32,
    pub defecto: f64,
}

pub(super) const REVISAR_PARAMS: u32 = 1;
pub(super) const REACTIVAR: u32 = 2;

/// Lo que el plugin cambia por su cuenta, desde cualquier hilo.
pub(super) struct Buzon {
    /// Valores que faltan por llegarle al audio.
    entrada: Mutex<Vec<(u32, f64)>>,
    banderas: AtomicU32,
    tocado: AtomicBool,
    base: Mutex<HashMap<u32, f64>>,
    hilo: std::thread::ThreadId,
    /// Ventana que lo contiene, para cuando pide cambiar de tamaño.
    pub ventana: AtomicU64,
    /// Con esto no se atiende el WM_SIZE que provoca el propio plugin.
    pub ajustando: AtomicBool,
    /// Si pidió un tamaño mientras se abría. Ese vale más que el que diga después, que puede estar viejo.
    pub pidio: AtomicBool,
}

impl Buzon {
    fn nuevo() -> Arc<Self> {
        Arc::new(Buzon {
            entrada: Mutex::new(Vec::with_capacity(256)),
            banderas: AtomicU32::new(0),
            tocado: AtomicBool::new(false),
            base: Default::default(),
            hilo: std::thread::current().id(),
            ventana: AtomicU64::new(0),
            ajustando: AtomicBool::new(false),
            pidio: AtomicBool::new(false),
        })
    }

    pub fn avisar(&self, b: u32) {
        self.banderas.fetch_or(b, Relaxed);
    }

    fn encolar(&self, id: u32, v: f64) {
        let mut e = self.entrada.lock().unwrap();
        match e.iter_mut().find(|x| x.0 == id) {
            Some(x) => x.1 = v,
            None => e.push((id, v)),
        }
    }

    /// La persona movió un control en la ventana del plugin.
    pub fn editado(&self, id: u32, v: f64, encolar: bool) {
        if encolar {
            self.encolar(id, v);
        }
        // Algunos VST2 avisan también lo que les manda la automatización, desde el hilo de audio.
        if std::thread::current().id() == self.hilo {
            self.tocado.store(true, Relaxed);
            if let Some(b) = self.base.lock().unwrap().get_mut(&id) {
                *b = v;
            }
        }
    }

    pub fn hwnd(&self) -> Manija {
        self.ventana.load(Relaxed) as usize as Manija
    }
}

/// Lo que cada formato sabe hacer. Todo menos `procesar` se llama desde la interfaz.
trait Motorcito {
    fn params(&self) -> Vec<ParamPlugin>;
    fn valor(&self, id: u32) -> f64;
    fn texto(&self, id: u32, v: f64) -> String;
    /// Cambia el valor que ve la interfaz del plugin.
    fn mostrar(&self, id: u32, v: f64);
    fn estado(&self) -> Vec<u8>;
    fn cargar(&self, d: &[u8]) -> bool;
    fn latencia(&self) -> u32;
    fn reactivar(&self);
    fn reiniciar(&self);
    /// Procesa el bloque en su sitio. `false` si no pudo y el bloque quedó igual.
    fn procesar(&self, b: &mut [[f32; 2]], ev: &[Evento], par: &[(u32, f64)], t: &Transporte, callar: bool, salen: &mut Vec<(u32, f64)>) -> bool;
    fn tiene_ventana(&self) -> bool;
    /// Crea el editor, sin mostrarlo todavía.
    fn preparar_vista(&self, escala: f32) -> Result<(), String>;
    fn poner_vista(&self, padre: Manija) -> Result<(), String>;
    /// Tamaño del editor y si se puede estirar. Algunos plugins solo lo saben después de `poner_vista`, o más tarde.
    fn medida(&self) -> Option<(i32, i32, bool)>;
    fn estirar_vista(&self, ancho: i32, alto: i32);
    fn quitar_vista(&self);
    fn latido(&self) {}
}

/// El tamaño de una ventana mientras el plugin no dice el suyo.
const PROVISIONAL: (i32, i32) = (800, 600);

struct Cruce {
    ultimos: Vec<(u32, f64)>,
    mandar: Vec<(u32, f64)>,
    salen: Vec<(u32, f64)>,
}

pub struct Plugin {
    f: Box<dyn Motorcito>,
    buzon: Arc<Buzon>,
    cruce: Mutex<Cruce>,
    /// Del audio a la interfaz: para que los controles se muevan con la automatización.
    salida: Mutex<Vec<(u32, f64)>>,
    olvidar: AtomicBool,
    callar: AtomicBool,
    lista: Mutex<Arc<Vec<ParamPlugin>>>,
}

// El reparto entre hilos es el que pide cada formato, y `cruce` evita que dos hilos procesen a la vez.
unsafe impl Send for Plugin {}
unsafe impl Sync for Plugin {}

impl Plugin {
    pub fn crear(ficha: &Ficha, estado: &[u8], fs: f32, exporta: bool) -> Result<Arc<Self>, String> {
        // Los plugins que vienen con el programa se encuentran aunque el proyecto sea de otro computador.
        let propio = Path::new(&ficha.ruta).file_name().filter(|_| !Path::new(&ficha.ruta).exists()).and_then(buscar::incluido);
        let ficha = &propio.map_or_else(|| ficha.clone(), |r| Ficha { ruta: r.to_string_lossy().into(), ..ficha.clone() });
        let buzon = Buzon::nuevo();
        let f: Box<dyn Motorcito> = match ficha.formato {
            Formato::Vst3 => Box::new(v3::V3::nuevo(ficha, estado, fs, exporta, buzon.clone())?),
            Formato::Vst2 => Box::new(v2::V2::nuevo(ficha, estado, fs, exporta, buzon.clone())?),
        };
        let lista = Mutex::new(Arc::new(f.params()));
        let v = || Vec::with_capacity(512);
        Ok(Arc::new(Plugin {
            f,
            buzon,
            cruce: Mutex::new(Cruce { ultimos: v(), mandar: v(), salen: v() }),
            salida: Mutex::new(v()),
            olvidar: AtomicBool::new(false),
            callar: AtomicBool::new(false),
            lista,
        }))
    }

    /// Hilo de audio. Si el plugin está ocupado, el bloque queda como estaba y devuelve `false`.
    pub fn procesar(&self, b: &mut [[f32; 2]], ev: &[Evento], autos: &[(u32, f64)], t: &Transporte) -> bool {
        let Ok(mut c) = self.cruce.try_lock() else { return false };
        let c = &mut *c;
        if self.olvidar.swap(false, Relaxed) {
            c.ultimos.clear();
        }
        c.mandar.clear();
        c.salen.clear();
        if let Ok(mut e) = self.buzon.entrada.try_lock() {
            let n = e.len().min(v3::MAX_COLAS / 2);
            c.mandar.extend(e.drain(..n));
        }
        // La automatización solo se manda cuando cambia, y le gana a lo que mueva la persona.
        for &(id, v) in autos {
            if c.ultimos.contains(&(id, v)) || !anotar(&mut c.ultimos, id, v) {
                continue;
            }
            c.mandar.retain(|m| m.0 != id);
            if c.mandar.len() < v3::MAX_COLAS {
                c.mandar.push((id, v));
            }
            if c.salen.len() < c.salen.capacity() {
                c.salen.push((id, v));
            }
        }
        self.f.procesar(b, ev, &c.mandar, t, self.callar.swap(false, Relaxed), &mut c.salen);
        if !c.salen.is_empty()
            && let Ok(mut s) = self.salida.try_lock()
        {
            for x in &c.salen {
                anotar(&mut s, x.0, x.1);
            }
        }
        true
    }

    /// Corta colas y notas en el próximo bloque.
    pub fn callar(&self) {
        self.callar.store(true, Relaxed);
    }

    pub fn params(&self) -> Arc<Vec<ParamPlugin>> {
        self.lista.lock().unwrap().clone()
    }

    pub fn valor(&self, id: u32) -> f64 {
        // Lo que se acaba de mover puede no haber llegado todavía.
        let pendiente = self.buzon.entrada.lock().unwrap().iter().find(|e| e.0 == id).map(|e| e.1);
        pendiente.unwrap_or_else(|| self.f.valor(id))
    }

    pub fn texto(&self, id: u32, v: f64) -> String {
        self.f.texto(id, v)
    }

    pub fn latencia(&self) -> u32 {
        self.f.latencia()
    }

    /// Cambia un parámetro desde la interfaz del programa.
    pub fn poner(&self, id: u32, v: f64) {
        self.f.mostrar(id, v);
        self.buzon.editado(id, v, true);
    }

    pub fn tiene_ventana(&self) -> bool {
        self.f.tiene_ventana()
    }

    /// Lo que falta por pasar entre el audio y la ventana del plugin. Una vez por cuadro.
    fn atender(&self) {
        let salen = std::mem::replace(&mut *self.salida.lock().unwrap(), Vec::with_capacity(512));
        for (id, v) in salen {
            self.f.mostrar(id, v);
        }
        let b = self.buzon.banderas.swap(0, Relaxed);
        if b & REACTIVAR != 0 {
            let _audio = self.cruce.lock().unwrap();
            self.f.reactivar();
        }
        if b != 0 {
            *self.lista.lock().unwrap() = Arc::new(self.f.params());
        }
        self.f.latido();
    }

    /// Todo lo que hay que guardar para dejarlo igual.
    pub fn estado(&self) -> Vec<u8> {
        // Los cambios recientes tienen que haber llegado al audio. Si no está sonando, se pasan aquí.
        for _ in 0..10 {
            if self.buzon.entrada.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        while !self.buzon.entrada.lock().unwrap().is_empty() {
            self.procesar(&mut [[0.0; 2]; crate::motor::BLOQUE], &[], &[], &Transporte { tempo: 120.0, ..Default::default() });
        }
        let _audio = self.cruce.lock().unwrap();
        self.f.estado()
    }

    /// Los parámetros automatizados vuelven a donde estaban antes de la automatización.
    pub fn restaurar(&self) {
        self.olvidar.store(true, Relaxed);
        for (id, v) in self.buzon.base.lock().unwrap().iter() {
            self.f.mostrar(*id, *v);
            self.buzon.encolar(*id, *v);
        }
    }

    /// Como recién abierto, para exportar varias veces con el mismo plugin.
    pub fn reiniciar(&self) {
        self.restaurar();
        let _audio = self.cruce.lock().unwrap();
        self.f.reiniciar();
    }
}

/// Pone o cambia el valor de un parámetro sin pedir memoria. `false` si no cabe.
fn anotar(v: &mut Vec<(u32, f64)>, id: u32, valor: f64) -> bool {
    if let Some(i) = v.iter().position(|x| x.0 == id) {
        v[i].1 = valor;
    } else if v.len() < v.capacity() {
        v.push((id, valor));
    } else {
        return false;
    }
    true
}

/// Los plugins abiertos del proyecto, por su identificador.
#[derive(Default)]
pub struct Estante {
    pub vivos: HashMap<u64, Result<Arc<Plugin>, String>>,
    /// Ya no se usan, pero el audio todavía puede tenerlos.
    jubilados: Vec<Arc<Plugin>>,
    /// Cómo estaban los que se quitaron, por si se deshace.
    recuerdos: HashMap<u64, Estado>,
    ventanas: HashMap<u64, ventana::Ventana>,
}

impl Estante {
    /// Abre los plugins que falten y retira los que sobren.
    pub fn ajustar(&mut self, p: &Proyecto, fs: f32) -> HashMap<u64, Arc<Plugin>> {
        let quieren: HashMap<u64, &DatosPlugin> = p.plugins().map(|d| (d.id, d)).collect();
        let sobran: Vec<u64> = self.vivos.keys().filter(|id| !quieren.contains_key(id)).copied().collect();
        for id in sobran {
            self.ventanas.remove(&id);
            if let Some(Ok(v)) = self.vivos.remove(&id) {
                self.recuerdos.insert(id, Estado(v.estado().into()));
                self.jubilados.push(v);
            }
        }
        for (id, d) in &quieren {
            if !self.vivos.contains_key(id) {
                let estado = self.recuerdos.remove(id).unwrap_or_else(|| d.estado.clone());
                self.vivos.insert(*id, Plugin::crear(&d.ficha, &estado.0, fs, false));
            }
        }
        // Se recuerda el valor de lo que se automatiza, para volver a él al parar.
        let autos = automatizados(p);
        for (id, v) in &self.vivos {
            let Ok(v) = v else { continue };
            let mut base = v.buzon.base.lock().unwrap();
            base.retain(|k, _| autos.contains(&(*id, *k)));
            for (_, k) in autos.iter().filter(|a| a.0 == *id) {
                base.entry(*k).or_insert_with(|| v.valor(*k));
            }
        }
        self.vivos.iter().filter_map(|(id, v)| Some((*id, v.as_ref().ok()?.clone()))).collect()
    }

    /// Una vez por cuadro.
    pub fn atender(&mut self) {
        self.ventanas.retain(|_, v| !v.cerrada());
        for v in self.vivos.values().flatten() {
            v.atender();
        }
        // El último en soltarlo tiene que ser este hilo.
        self.jubilados.retain(|v| Arc::strong_count(v) > 1);
    }

    pub fn vivo(&self, id: u64) -> Option<&Arc<Plugin>> {
        self.vivos.get(&id)?.as_ref().ok()
    }

    /// Guarda en el proyecto cómo está cada plugin.
    pub fn capturar(&self, p: &mut Proyecto) {
        for d in p.plugins_mut() {
            if let Some(v) = self.vivo(d.id) {
                let nuevo = v.estado();
                if *d.estado.0 != *nuevo {
                    d.estado = Estado(nuevo.into());
                }
                v.buzon.tocado.store(false, Relaxed);
            }
        }
    }

    /// Alguien movió algo dentro de un plugin desde la última captura.
    pub fn tocado(&self) -> bool {
        self.vivos.values().flatten().any(|v| v.buzon.tocado.load(Relaxed))
    }

    pub fn restaurar(&self) {
        for v in self.vivos.values().flatten() {
            v.restaurar();
        }
    }

    /// Otro juego de plugins, igual al que se está usando, para exportar sin tocar el que suena.
    pub fn copias(&self, p: &Proyecto, fs: f32) -> Result<HashMap<u64, Arc<Plugin>>, String> {
        let autos = automatizados(p);
        let mut m = HashMap::new();
        for d in p.plugins() {
            let vivo = self.vivo(d.id);
            let estado = vivo.map_or_else(|| d.estado.0.to_vec(), |v| v.estado());
            let c = Plugin::crear(&d.ficha, &estado, fs, true).map_err(|e| format!("{}: {e}", d.ficha.nombre))?;
            let base = match vivo {
                Some(v) => v.buzon.base.lock().unwrap().clone(),
                None => autos.iter().filter(|a| a.0 == d.id).map(|a| (a.1, c.valor(a.1))).collect(),
            };
            *c.buzon.base.lock().unwrap() = base;
            c.restaurar();
            m.insert(d.id, c);
        }
        Ok(m)
    }

    /// Recibe plugins que otro hilo pudo haber estado usando.
    pub fn jubilar(&mut self, v: impl IntoIterator<Item = Arc<Plugin>>) {
        self.jubilados.extend(v);
    }

    /// Cierra todo, para abrir otro proyecto.
    pub fn vaciar(&mut self) {
        self.ventanas.clear();
        self.jubilados.extend(self.vivos.drain().filter_map(|v| v.1.ok()));
        self.recuerdos.clear();
    }

    pub fn abrir_ventana(&mut self, id: u64, titulo: &str, duena: Manija) -> Result<(), String> {
        if let Some(v) = self.ventanas.get(&id) {
            v.al_frente();
            return Ok(());
        }
        let p = self.vivo(id).ok_or("El plugin no está abierto")?.clone();
        self.ventanas.insert(id, ventana::Ventana::abrir(p, titulo, duena)?);
        Ok(())
    }

    /// Si cada ventana cabe en la pantalla y muestra todo lo que dibuja su plugin.
    pub fn ventanas_enteras(&self) -> bool {
        self.ventanas.values().all(|v| v.entera())
    }

    pub fn ventanas_abiertas(&self) -> usize {
        self.ventanas.len()
    }
}

impl Drop for Estante {
    fn drop(&mut self) {
        // Las ventanas se cierran antes que sus plugins.
        self.ventanas.clear();
    }
}

fn automatizados(p: &Proyecto) -> std::collections::HashSet<(u64, u32)> {
    p.automatizaciones
        .iter()
        .filter_map(|a| match a.destino {
            Destino::CanalParam(c, k) => Some((p.canales.get(c)?.plugin.as_ref()?.id, k as u32)),
            Destino::EfectoParam(t, r, k) => Some((p.mezcla.get(t)?.efectos.get(r)?.as_ref()?.plugin.as_ref()?.id, k as u32)),
            _ => None,
        })
        .collect()
}

/// Carga la biblioteca del plugin. Nunca se descarga: muchos dejan hilos o ventanas pendientes.
fn cargar_dll(ruta: &Path) -> Result<*mut std::ffi::c_void, String> {
    let ruta = std::path::absolute(ruta).map_err(|e| e.to_string())?;
    if !ruta.is_file() {
        return Err(format!("No se encontró {}", ruta.display()));
    }
    buscar::arquitectura(&ruta)?;
    abrir_dll(&ruta)
}

#[cfg(windows)]
fn abrir_dll(ruta: &Path) -> Result<*mut std::ffi::c_void, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let ancho: Vec<u16> = ruta.as_os_str().encode_wide().chain([0]).collect();
    let h = unsafe { LoadLibraryExW(ancho.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if h.is_null() { Err(format!("Windows no pudo cargarlo: {}", std::io::Error::last_os_error())) } else { Ok(h) }
}

#[cfg(not(windows))]
fn abrir_dll(ruta: &Path) -> Result<*mut std::ffi::c_void, String> {
    use std::os::unix::ffi::OsStrExt;
    let r = std::ffi::CString::new(ruta.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let h = unsafe { libc::dlopen(r.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if !h.is_null() {
        return Ok(h);
    }
    let e = unsafe { libc::dlerror() };
    let e = if e.is_null() { "sin detalles".into() } else { unsafe { std::ffi::CStr::from_ptr(e) }.to_string_lossy().into_owned() };
    Err(format!("Linux no pudo cargarlo: {e}"))
}

#[cfg(not(windows))]
fn funcion(h: *mut std::ffi::c_void, nombre: &std::ffi::CStr) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe { std::mem::transmute(libc::dlsym(h, nombre.as_ptr())) }
}

#[cfg(windows)]
fn funcion(h: *mut std::ffi::c_void, nombre: &std::ffi::CStr) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe { windows_sys::Win32::System::LibraryLoader::GetProcAddress(h, nombre.as_ptr() as *const u8) }
}
