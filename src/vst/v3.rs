//! VST3, sobre las definiciones de la biblioteca `vst3`.

use super::*;
use std::cell::{Cell, RefCell, UnsafeCell};
use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;
use std::ptr::null_mut;
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::Vst::IAttributeList_::AttrID;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComWrapper, Interface};

#[cfg(windows)]
mod sistema {
    pub const VENTANA: vst3::Steinberg::FIDString = vst3::Steinberg::kPlatformTypeHWND;
    pub const CARPETA: &str = "x86_64-win";
    pub const BINARIO: &str = "vst3";
    pub const ENTRADA: &std::ffi::CStr = c"InitDll";
}
#[cfg(not(windows))]
mod sistema {
    pub const VENTANA: vst3::Steinberg::FIDString = vst3::Steinberg::kPlatformTypeX11EmbedWindowID;
    pub const CARPETA: &str = "x86_64-linux";
    pub const BINARIO: &str = "so";
    pub const ENTRADA: &std::ffi::CStr = c"ModuleEntry";
}
use sistema::*;

/// Parámetros distintos que caben en un bloque.
pub const MAX_COLAS: usize = 256;

// ---------- Lo que el plugin espera del programa ----------

struct Anfitrion;

impl Class for Anfitrion {
    type Interfaces = (IHostApplication,);
}

impl IHostApplicationTrait for Anfitrion {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        let mut s = [0; 128];
        for (a, b) in s.iter_mut().zip("Leito Studio".encode_utf16()) {
            *a = b as TChar;
        }
        unsafe { *name = s };
        kResultOk
    }

    unsafe fn createInstance(&self, cid: *mut TUID, _iid: *mut TUID, obj: *mut *mut c_void) -> tresult {
        let cid = unsafe { *(cid as *const [u8; 16]) };
        let p = if cid == IMessage::IID {
            let m = Mensaje { nombre: RefCell::new(Default::default()), atributos: ComWrapper::new(Atributos::default()) };
            ComWrapper::new(m).to_com_ptr::<IMessage>().map(|p| p.into_raw() as *mut c_void)
        } else if cid == IAttributeList::IID {
            ComWrapper::new(Atributos::default()).to_com_ptr::<IAttributeList>().map(|p| p.into_raw() as *mut c_void)
        } else {
            None
        };
        unsafe { *obj = p.unwrap_or(null_mut()) };
        if p.is_some() { kResultOk } else { kNoInterface }
    }
}

struct Mensaje {
    nombre: RefCell<std::ffi::CString>,
    atributos: ComWrapper<Atributos>,
}

impl Class for Mensaje {
    type Interfaces = (IMessage,);
}

impl IMessageTrait for Mensaje {
    unsafe fn getMessageID(&self) -> FIDString {
        self.nombre.borrow().as_ptr()
    }
    unsafe fn setMessageID(&self, id: FIDString) {
        if !id.is_null() {
            *self.nombre.borrow_mut() = unsafe { CStr::from_ptr(id) }.to_owned();
        }
    }
    unsafe fn getAttributes(&self) -> *mut IAttributeList {
        self.atributos.as_com_ref::<IAttributeList>().map_or(null_mut(), |r| r.as_ptr())
    }
}

enum Atributo {
    Entero(i64),
    Real(f64),
    Texto(Vec<TChar>),
    Bytes(Vec<u8>),
}

#[derive(Default)]
struct Atributos(RefCell<HashMap<Vec<u8>, Atributo>>);

impl Class for Atributos {
    type Interfaces = (IAttributeList,);
}

impl Atributos {
    unsafe fn poner(&self, id: AttrID, a: Atributo) -> tresult {
        if id.is_null() {
            return kInvalidArgument;
        }
        self.0.borrow_mut().insert(unsafe { CStr::from_ptr(id) }.to_bytes().to_vec(), a);
        kResultOk
    }
    unsafe fn leer(&self, id: AttrID, f: impl FnOnce(&Atributo) -> bool) -> tresult {
        if id.is_null() {
            return kInvalidArgument;
        }
        if self.0.borrow().get(unsafe { CStr::from_ptr(id) }.to_bytes()).is_some_and(f) { kResultOk } else { kResultFalse }
    }
}

impl IAttributeListTrait for Atributos {
    unsafe fn setInt(&self, id: AttrID, v: int64) -> tresult {
        unsafe { self.poner(id, Atributo::Entero(v)) }
    }
    unsafe fn getInt(&self, id: AttrID, v: *mut int64) -> tresult {
        unsafe { self.leer(id, |a| if let Atributo::Entero(x) = a { *v = *x; true } else { false }) }
    }
    unsafe fn setFloat(&self, id: AttrID, v: f64) -> tresult {
        unsafe { self.poner(id, Atributo::Real(v)) }
    }
    unsafe fn getFloat(&self, id: AttrID, v: *mut f64) -> tresult {
        unsafe { self.leer(id, |a| if let Atributo::Real(x) = a { *v = *x; true } else { false }) }
    }
    unsafe fn setString(&self, id: AttrID, s: *const TChar) -> tresult {
        if s.is_null() {
            return kInvalidArgument;
        }
        unsafe {
            let n = (0..).take_while(|i| *s.add(*i) != 0).count();
            let mut v = std::slice::from_raw_parts(s, n).to_vec();
            v.push(0);
            self.poner(id, Atributo::Texto(v))
        }
    }
    unsafe fn getString(&self, id: AttrID, s: *mut TChar, bytes: uint32) -> tresult {
        let caben = bytes as usize / 2;
        if caben == 0 {
            return kInvalidArgument;
        }
        unsafe {
            self.leer(id, |a| {
                let Atributo::Texto(x) = a else { return false };
                let n = x.len().min(caben);
                std::ptr::copy_nonoverlapping(x.as_ptr(), s, n);
                *s.add(n - 1) = 0;
                true
            })
        }
    }
    unsafe fn setBinary(&self, id: AttrID, d: *const c_void, n: uint32) -> tresult {
        let v = if d.is_null() { vec![] } else { unsafe { std::slice::from_raw_parts(d as *const u8, n as usize) }.to_vec() };
        unsafe { self.poner(id, Atributo::Bytes(v)) }
    }
    unsafe fn getBinary(&self, id: AttrID, d: *mut *const c_void, n: *mut uint32) -> tresult {
        unsafe {
            self.leer(id, |a| {
                let Atributo::Bytes(x) = a else { return false };
                *d = x.as_ptr() as *const c_void;
                *n = x.len() as u32;
                true
            })
        }
    }
}

struct Manejador(Arc<Buzon>);

impl Class for Manejador {
    type Interfaces = (IComponentHandler,);
}

impl IComponentHandlerTrait for Manejador {
    unsafe fn beginEdit(&self, _: ParamID) -> tresult {
        kResultOk
    }
    unsafe fn performEdit(&self, id: ParamID, v: ParamValue) -> tresult {
        self.0.editado(id, v, true);
        kResultOk
    }
    unsafe fn endEdit(&self, _: ParamID) -> tresult {
        kResultOk
    }
    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        const REABRIR: i32 = RestartFlags_::kLatencyChanged as i32 | RestartFlags_::kIoChanged as i32 | RestartFlags_::kReloadComponent as i32;
        self.0.avisar(REVISAR_PARAMS | if flags & REABRIR != 0 { REACTIVAR } else { 0 });
        kResultOk
    }
}

struct Marco {
    buzon: Arc<Buzon>,
    #[cfg(not(windows))]
    vueltas: vueltas::Vueltas,
}

#[cfg(windows)]
impl Class for Marco {
    type Interfaces = (IPlugFrame,);
}

#[cfg(not(windows))]
impl Class for Marco {
    type Interfaces = (IPlugFrame, Linux::IRunLoop);
}

/// En Linux los plugins no tienen mensajes propios: le piden al programa que vigile sus archivos y relojes.
#[cfg(not(windows))]
mod vueltas {
    use super::*;
    use std::time::{Duration, Instant};
    use vst3::Steinberg::Linux::*;

    #[derive(Default)]
    pub struct Vueltas {
        archivos: RefCell<Vec<(ComPtr<IEventHandler>, i32)>>,
        relojes: RefCell<Vec<(ComPtr<ITimerHandler>, Duration, Instant)>>,
    }

    impl Vueltas {
        /// Una vez por cuadro. Se trabaja sobre copias porque el plugin puede agregar o quitar mientras tanto.
        pub fn atender(&self) {
            let archivos = self.archivos.borrow().clone();
            for (a, fd) in archivos {
                let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
                let sigue = self.archivos.borrow().iter().any(|x| x.1 == fd && x.0.as_ptr() == a.as_ptr());
                if sigue && unsafe { libc::poll(&mut p, 1, 0) } > 0 {
                    unsafe { a.onFDIsSet(fd) };
                }
            }
            let ahora = Instant::now();
            let mut tocan = vec![];
            for (r, cada, sigue) in self.relojes.borrow_mut().iter_mut() {
                if *sigue <= ahora {
                    *sigue = ahora + *cada;
                    tocan.push(r.clone());
                }
            }
            for r in tocan {
                if self.relojes.borrow().iter().any(|x| x.0.as_ptr() == r.as_ptr()) {
                    unsafe { r.onTimer() };
                }
            }
        }
    }

    impl IRunLoopTrait for Marco {
        unsafe fn registerEventHandler(&self, a: *mut IEventHandler, fd: FileDescriptor) -> tresult {
            let Some(a) = (unsafe { vst3::ComRef::from_raw(a) }) else { return kInvalidArgument };
            self.vueltas.archivos.borrow_mut().push((a.to_com_ptr(), fd));
            kResultOk
        }
        unsafe fn unregisterEventHandler(&self, a: *mut IEventHandler) -> tresult {
            // Se sueltan después de cerrar la lista: soltar uno puede volver a entrar aquí.
            let van: Vec<_> = self.vueltas.archivos.borrow_mut().extract_if(.., |x| x.0.as_ptr() == a).collect();
            if van.is_empty() { kInvalidArgument } else { kResultOk }
        }
        unsafe fn registerTimer(&self, r: *mut ITimerHandler, ms: TimerInterval) -> tresult {
            let Some(r) = (unsafe { vst3::ComRef::from_raw(r) }) else { return kInvalidArgument };
            let cada = Duration::from_millis((ms as u64).max(1));
            self.vueltas.relojes.borrow_mut().push((r.to_com_ptr(), cada, Instant::now() + cada));
            kResultOk
        }
        unsafe fn unregisterTimer(&self, r: *mut ITimerHandler) -> tresult {
            let van: Vec<_> = self.vueltas.relojes.borrow_mut().extract_if(.., |x| x.0.as_ptr() == r).collect();
            if van.is_empty() { kInvalidArgument } else { kResultOk }
        }
    }
}

impl IPlugFrameTrait for Marco {
    unsafe fn resizeView(&self, vista: *mut IPlugView, r: *mut ViewRect) -> tresult {
        let (Some(v), false) = (unsafe { vst3::ComRef::from_raw(vista) }, r.is_null()) else { return kInvalidArgument };
        let (w, h) = unsafe { ((*r).right - (*r).left, (*r).bottom - (*r).top) };
        self.buzon.pidio.store(true, Relaxed);
        self.buzon.ajustando.store(true, Relaxed);
        ventana::medir(self.buzon.hwnd(), w, h);
        // El plugin espera la respuesta antes de volver de aquí.
        unsafe { v.onSize(r) };
        self.buzon.ajustando.store(false, Relaxed);
        kResultOk
    }
}

/// Un archivo en memoria.
struct Memoria(RefCell<(Vec<u8>, usize)>);

impl Class for Memoria {
    type Interfaces = (IBStream,);
}

impl Memoria {
    fn nueva(d: &[u8]) -> ComWrapper<Self> {
        ComWrapper::new(Memoria(RefCell::new((d.to_vec(), 0))))
    }
}

fn flujo(m: &ComWrapper<Memoria>) -> *mut IBStream {
    m.as_com_ref::<IBStream>().unwrap().as_ptr()
}

impl IBStreamTrait for Memoria {
    unsafe fn read(&self, b: *mut c_void, n: int32, leidos: *mut int32) -> tresult {
        let (d, pos) = &mut *self.0.borrow_mut();
        let k = (n.max(0) as usize).min(d.len().saturating_sub(*pos));
        unsafe {
            std::ptr::copy_nonoverlapping(d.as_ptr().add((*pos).min(d.len())), b as *mut u8, k);
            if !leidos.is_null() {
                *leidos = k as i32;
            }
        }
        *pos += k;
        kResultOk
    }
    unsafe fn write(&self, b: *mut c_void, n: int32, escritos: *mut int32) -> tresult {
        let (d, pos) = &mut *self.0.borrow_mut();
        let k = n.max(0) as usize;
        if d.len() < *pos + k {
            d.resize(*pos + k, 0);
        }
        unsafe {
            std::ptr::copy_nonoverlapping(b as *const u8, d.as_mut_ptr().add(*pos), k);
            if !escritos.is_null() {
                *escritos = k as i32;
            }
        }
        *pos += k;
        kResultOk
    }
    unsafe fn seek(&self, a: int64, modo: int32, queda: *mut int64) -> tresult {
        let (d, pos) = &mut *self.0.borrow_mut();
        let desde = match modo {
            0 => 0,
            1 => *pos as i64,
            2 => d.len() as i64,
            _ => return kInvalidArgument,
        };
        *pos = (desde + a).clamp(0, 1 << 31) as usize;
        if !queda.is_null() {
            unsafe { *queda = *pos as i64 };
        }
        kResultOk
    }
    unsafe fn tell(&self, pos: *mut int64) -> tresult {
        unsafe { *pos = self.0.borrow().1 as i64 };
        kResultOk
    }
}

// ---------- Listas para el audio, sin pedir memoria ----------

struct Lista(UnsafeCell<Vec<Event>>);

impl Class for Lista {
    type Interfaces = (IEventList,);
}

impl IEventListTrait for Lista {
    unsafe fn getEventCount(&self) -> int32 {
        unsafe { (*self.0.get()).len() as i32 }
    }
    unsafe fn getEvent(&self, i: int32, e: *mut Event) -> tresult {
        match unsafe { &*self.0.get() }.get(i as usize) {
            Some(x) => {
                unsafe { *e = *x };
                kResultOk
            }
            None => kInvalidArgument,
        }
    }
    unsafe fn addEvent(&self, _: *mut Event) -> tresult {
        // Los eventos que el plugin saca no se usan.
        kResultOk
    }
}

#[derive(Default)]
struct Cola {
    id: Cell<u32>,
    n: Cell<usize>,
    punto: Cell<(i32, f64)>,
}

impl Class for Cola {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for Cola {
    unsafe fn getParameterId(&self) -> ParamID {
        self.id.get()
    }
    unsafe fn getPointCount(&self) -> int32 {
        self.n.get() as i32
    }
    unsafe fn getPoint(&self, i: int32, espera: *mut int32, v: *mut ParamValue) -> tresult {
        if i != 0 || self.n.get() == 0 {
            return kInvalidArgument;
        }
        let p = self.punto.get();
        unsafe {
            *espera = p.0;
            *v = p.1;
        }
        kResultOk
    }
    unsafe fn addPoint(&self, espera: int32, v: ParamValue, i: *mut int32) -> tresult {
        // Basta con el último valor del bloque.
        self.punto.set((espera, v));
        self.n.set(1);
        if !i.is_null() {
            unsafe { *i = 0 };
        }
        kResultOk
    }
}

struct Cambios {
    colas: Vec<ComWrapper<Cola>>,
    n: Cell<usize>,
}

impl Cambios {
    fn nuevos(n: usize) -> ComWrapper<Self> {
        ComWrapper::new(Cambios { colas: (0..n).map(|_| ComWrapper::new(Cola::default())).collect(), n: Cell::new(0) })
    }
    fn agregar(&self, id: u32) -> Option<(usize, &ComWrapper<Cola>)> {
        let i = (0..self.n.get()).find(|i| self.colas[*i].id.get() == id).unwrap_or(self.n.get());
        let c = self.colas.get(i)?;
        if i == self.n.get() {
            c.id.set(id);
            c.n.set(0);
            self.n.set(i + 1);
        }
        Some((i, c))
    }
}

impl Class for Cambios {
    type Interfaces = (IParameterChanges,);
}

fn cola(c: &ComWrapper<Cola>) -> *mut IParamValueQueue {
    c.as_com_ref::<IParamValueQueue>().map_or(null_mut(), |r| r.as_ptr())
}

impl IParameterChangesTrait for Cambios {
    unsafe fn getParameterCount(&self) -> int32 {
        self.n.get() as i32
    }
    unsafe fn getParameterData(&self, i: int32) -> *mut IParamValueQueue {
        if i < 0 || i as usize >= self.n.get() { null_mut() } else { cola(&self.colas[i as usize]) }
    }
    unsafe fn addParameterData(&self, id: *const ParamID, i: *mut int32) -> *mut IParamValueQueue {
        let Some((k, c)) = self.agregar(unsafe { *id }) else { return null_mut() };
        if !i.is_null() {
            unsafe { *i = k as i32 };
        }
        cola(c)
    }
}

// ---------- El módulo ----------

fn tira(s: &[c_char]) -> String {
    let b: Vec<u8> = s.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    String::from_utf8_lossy(&b).trim().to_string()
}

fn ancha(s: &[TChar]) -> String {
    let b: Vec<u16> = s.iter().take_while(|c| **c != 0).map(|c| *c as u16).collect();
    String::from_utf16_lossy(&b).trim().to_string()
}

/// Windows guarda los primeros ocho bytes de un identificador en otro orden. En los proyectos va siempre
/// como en Windows, para que uno hecho allí encuentre el mismo plugin en Linux.
fn ordenar(t: &TUID) -> TUID {
    #[cfg(windows)]
    return *t;
    #[cfg(not(windows))]
    std::array::from_fn(|i| t[[3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15][i]])
}

fn a_hex(t: &TUID) -> String {
    ordenar(t).iter().map(|b| format!("{:02X}", *b as u8)).collect()
}

fn de_hex(s: &str) -> Option<TUID> {
    let mut t: TUID = [0; 16];
    if s.len() != 32 || !s.is_ascii() {
        return None;
    }
    for (i, b) in t.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()? as c_char;
    }
    Some(ordenar(&t))
}

/// Un .vst3 puede ser un archivo o una carpeta con el archivo adentro.
pub fn binario(ruta: &Path) -> Result<PathBuf, String> {
    if ruta.is_file() {
        return Ok(ruta.to_path_buf());
    }
    let dir = ruta.join("Contents").join(CARPETA);
    std::fs::read_dir(&dir)
        .ok()
        .and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(BINARIO))))
        .ok_or_else(|| if ruta.exists() { "No trae versión de 64 bits para este sistema".into() } else { format!("No se encontró {}", ruta.display()) })
}

fn fabrica(ruta: &Path) -> Result<ComPtr<IPluginFactory>, String> {
    static INICIADOS: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
    let bin = binario(ruta)?;
    let h = cargar_dll(&bin)?;
    let mut ini = INICIADOS.lock().unwrap();
    if !ini.contains(&bin) {
        if let Some(f) = funcion(h, ENTRADA) {
            // Linux recibe la biblioteca; Windows no mira el argumento.
            let f: unsafe extern "system" fn(*mut c_void) -> bool = unsafe { std::mem::transmute(f) };
            if !unsafe { f(h) } {
                return Err("El plugin no quiso iniciar".into());
            }
        }
        ini.push(bin);
    }
    let f = funcion(h, c"GetPluginFactory").ok_or("No es un plugin VST3")?;
    let f: unsafe extern "system" fn() -> *mut IPluginFactory = unsafe { std::mem::transmute(f) };
    unsafe { ComPtr::from_raw(f()) }.ok_or_else(|| "El plugin no entregó su fábrica".into())
}

/// Los plugins que trae un archivo.
pub fn examinar(ruta: &Path) -> Result<Vec<Ficha>, String> {
    let f = fabrica(ruta)?;
    let mut fichas = vec![];
    unsafe {
        let mut casa: PFactoryInfo = std::mem::zeroed();
        f.getFactoryInfo(&mut casa);
        let f2 = f.cast::<IPluginFactory2>();
        for i in 0..f.countClasses() {
            let mut c: PClassInfo = std::mem::zeroed();
            if f.getClassInfo(i, &mut c) != kResultOk || tira(&c.category) != "Audio Module Class" {
                continue;
            }
            let mut c2: PClassInfo2 = std::mem::zeroed();
            let hay2 = f2.as_ref().is_some_and(|f| f.getClassInfo2(i, &mut c2) == kResultOk);
            let (sub, marca) = if hay2 { (tira(&c2.subCategories), tira(&c2.vendor)) } else { Default::default() };
            fichas.push(Ficha {
                nombre: tira(&c.name),
                fabricante: if marca.is_empty() { tira(&casa.vendor) } else { marca },
                formato: Formato::Vst3,
                ruta: ruta.to_string_lossy().into(),
                clase: a_hex(&c.cid),
                instrumento: sub.split('|').any(|s| s == "Instrument"),
            });
        }
    }
    Ok(fichas)
}

// ---------- El plugin ----------

/// Canales de los buses de una dirección y los punteros que pide VST3.
struct Buses {
    datos: Vec<Vec<f32>>,
    _punteros: Vec<Vec<*mut f32>>,
    buses: Vec<AudioBusBuffers>,
}

impl Buses {
    fn nuevos(canales: &[usize]) -> Self {
        let mut datos: Vec<Vec<f32>> = (0..canales.iter().sum()).map(|_| vec![0.0; crate::motor::BLOQUE]).collect();
        let mut resto = datos.iter_mut().map(|d| d.as_mut_ptr());
        let mut punteros: Vec<Vec<*mut f32>> = canales.iter().map(|n| resto.by_ref().take(*n).collect()).collect();
        let buses = punteros
            .iter_mut()
            .map(|p| AudioBusBuffers { numChannels: p.len() as i32, silenceFlags: 0, __field0: AudioBusBuffers__type0 { channelBuffers32: p.as_mut_ptr() } })
            .collect();
        Buses { datos, _punteros: punteros, buses }
    }
    fn principal(&self) -> usize {
        self.buses.first().map_or(0, |b| b.numChannels as usize)
    }
}

struct AudioV3 {
    ent: Buses,
    sal: Buses,
    eventos: ComWrapper<Lista>,
    sobran: ComWrapper<Lista>,
    cambios: ComWrapper<Cambios>,
    salen: ComWrapper<Cambios>,
}

pub struct V3 {
    comp: ComPtr<IComponent>,
    proc: ComPtr<IAudioProcessor>,
    ctrl: Option<ComPtr<IEditController>>,
    /// El controlador es otro objeto, con su propio cierre.
    aparte: bool,
    enlace: Option<(ComPtr<IConnectionPoint>, ComPtr<IConnectionPoint>)>,
    _manejador: ComWrapper<Manejador>,
    _anfitrion: ComWrapper<Anfitrion>,
    marco: ComWrapper<Marco>,
    vista: RefCell<Option<ComPtr<IPlugView>>>,
    audio: UnsafeCell<AudioV3>,
    fs: f32,
    modo: i32,
}

const AUDIO: MediaType = MediaTypes_::kAudio as MediaType;
const NOTAS: MediaType = MediaTypes_::kEvent as MediaType;
const ENTRA: BusDirection = BusDirections_::kInput as BusDirection;
const SALE: BusDirection = BusDirections_::kOutput as BusDirection;

unsafe fn crear<I: Interface>(f: &ComPtr<IPluginFactory>, cid: &TUID) -> Option<ComPtr<I>> {
    let mut p: *mut c_void = null_mut();
    unsafe {
        f.createInstance(cid.as_ptr(), I::IID.as_ptr() as FIDString, &mut p);
        ComPtr::from_raw(p as *mut I)
    }
}

impl V3 {
    pub fn nuevo(ficha: &Ficha, estado: &[u8], fs: f32, exporta: bool, buzon: Arc<Buzon>) -> Result<Self, String> {
        let f = fabrica(Path::new(&ficha.ruta))?;
        let cid = de_hex(&ficha.clase).ok_or("Identificador dañado")?;
        let anfitrion = ComWrapper::new(Anfitrion);
        let host = anfitrion.as_com_ref::<IHostApplication>().unwrap().as_ptr() as *mut FUnknown;
        unsafe {
            if let Some(f3) = f.cast::<IPluginFactory3>() {
                f3.setHostContext(host);
            }
            let comp: ComPtr<IComponent> = crear(&f, &cid).ok_or("El archivo ya no trae este plugin")?;
            if comp.initialize(host) != kResultOk {
                return Err("El plugin no quiso iniciar".into());
            }
            let Some(proc) = comp.cast::<IAudioProcessor>() else {
                comp.terminate();
                return Err("El plugin no procesa audio".into());
            };
            let mut aparte = false;
            let ctrl = comp.cast::<IEditController>().or_else(|| {
                let mut c: TUID = [0; 16];
                if comp.getControllerClassId(&mut c) != kResultOk {
                    return None;
                }
                let k: ComPtr<IEditController> = crear(&f, &c)?;
                aparte = k.initialize(host) == kResultOk;
                aparte.then_some(k)
            });
            let manejador = ComWrapper::new(Manejador(buzon.clone()));
            let mut enlace = None;
            if let Some(k) = &ctrl {
                k.setComponentHandler(manejador.as_com_ref::<IComponentHandler>().unwrap().as_ptr());
                if aparte
                    && let (Some(a), Some(b)) = (comp.cast::<IConnectionPoint>(), k.cast::<IConnectionPoint>())
                {
                    a.connect(b.as_ptr());
                    b.connect(a.as_ptr());
                    enlace = Some((a, b));
                }
            }
            let lista = |n| ComWrapper::new(Lista(UnsafeCell::new(Vec::with_capacity(n))));
            let audio = AudioV3 { ent: Buses::nuevos(&[]), sal: Buses::nuevos(&[]), eventos: lista(1024), sobran: lista(0), cambios: Cambios::nuevos(MAX_COLAS), salen: Cambios::nuevos(64) };
            let v = V3 {
                comp,
                proc,
                ctrl,
                aparte,
                enlace,
                _manejador: manejador,
                _anfitrion: anfitrion,
                marco: ComWrapper::new(Marco {
                    buzon,
                    #[cfg(not(windows))]
                    vueltas: Default::default(),
                }),
                vista: RefCell::new(None),
                audio: UnsafeCell::new(audio),
                fs,
                modo: if exporta { ProcessModes_::kOffline } else { ProcessModes_::kRealtime } as i32,
            };
            if estado.is_empty() || !v.cargar(estado) {
                // El controlador arranca con lo que tenga el componente.
                let m = Memoria::nueva(&[]);
                if v.comp.getState(flujo(&m)) == kResultOk
                    && let Some(k) = &v.ctrl
                {
                    m.0.borrow_mut().1 = 0;
                    k.setComponentState(flujo(&m));
                }
            }
            if v.proc.canProcessSampleSize(SymbolicSampleSizes_::kSample32 as i32) != kResultOk {
                return Err("El plugin no acepta audio de 32 bits".into());
            }
            v.activar()?;
            Ok(v)
        }
    }

    unsafe fn activar(&self) -> Result<(), String> {
        unsafe {
            // Se pide estéreo en el bus principal; los demás quedan como los trae el plugin.
            let pedir = |dir| -> Vec<SpeakerArrangement> {
                (0..self.comp.getBusCount(AUDIO, dir))
                    .map(|i| {
                        let mut a = SpeakerArr::kStereo;
                        if i > 0 {
                            self.proc.getBusArrangement(dir, i, &mut a);
                        }
                        a
                    })
                    .collect()
            };
            let (mut e, mut s) = (pedir(ENTRA), pedir(SALE));
            self.proc.setBusArrangements(e.as_mut_ptr(), e.len() as i32, s.as_mut_ptr(), s.len() as i32);
            let canales = |dir| -> Vec<usize> {
                (0..self.comp.getBusCount(AUDIO, dir))
                    .map(|i| {
                        let mut b: BusInfo = std::mem::zeroed();
                        self.comp.getBusInfo(AUDIO, dir, i, &mut b);
                        self.comp.activateBus(AUDIO, dir, i, (i == 0) as TBool);
                        b.channelCount.clamp(0, 64) as usize
                    })
                    .collect()
            };
            let a = &mut *self.audio.get();
            (a.ent, a.sal) = (Buses::nuevos(&canales(ENTRA)), Buses::nuevos(&canales(SALE)));
            if self.comp.getBusCount(NOTAS, ENTRA) > 0 {
                self.comp.activateBus(NOTAS, ENTRA, 0, 1);
            }
            let mut c = ProcessSetup { processMode: self.modo, symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32, maxSamplesPerBlock: crate::motor::BLOQUE as i32, sampleRate: self.fs as f64 };
            self.proc.setupProcessing(&mut c);
            if self.comp.setActive(1) != kResultOk {
                return Err("El plugin no quiso activarse".into());
            }
            // Hay plugins que responden «no implementado» y funcionan igual.
            self.proc.setProcessing(1);
        }
        Ok(())
    }

    fn apagar(&self) {
        unsafe {
            self.proc.setProcessing(0);
            self.comp.setActive(0);
        }
    }

}

impl Motorcito for V3 {
    fn params(&self) -> Vec<ParamPlugin> {
        let Some(k) = &self.ctrl else { return vec![] };
        use ParameterInfo_::ParameterFlags_ as F;
        unsafe {
            (0..k.getParameterCount())
                .filter_map(|i| {
                    let mut p: ParameterInfo = std::mem::zeroed();
                    if k.getParameterInfo(i, &mut p) != kResultOk || p.flags & (F::kIsHidden as i32 | F::kIsReadOnly as i32) != 0 {
                        return None;
                    }
                    Some(ParamPlugin { id: p.id, nombre: ancha(&p.title), unidad: ancha(&p.units), pasos: p.stepCount.max(0) as u32, defecto: p.defaultNormalizedValue })
                })
                .collect()
        }
    }

    fn valor(&self, id: u32) -> f64 {
        self.ctrl.as_ref().map_or(0.0, |k| unsafe { k.getParamNormalized(id) })
    }

    fn texto(&self, id: u32, v: f64) -> String {
        let mut s: String128 = [0; 128];
        match &self.ctrl {
            Some(k) if unsafe { k.getParamStringByValue(id, v, &mut s) } == kResultOk => ancha(&s),
            _ => format!("{v:.2}"),
        }
    }

    fn mostrar(&self, id: u32, v: f64) {
        if let Some(k) = &self.ctrl {
            unsafe { k.setParamNormalized(id, v) };
        }
    }

    fn estado(&self) -> Vec<u8> {
        let (a, b) = (Memoria::nueva(&[]), Memoria::nueva(&[]));
        unsafe {
            self.comp.getState(flujo(&a));
            if let Some(k) = &self.ctrl {
                k.getState(flujo(&b));
            }
        }
        let (a, b) = (a.0.borrow(), b.0.borrow());
        let mut v = (a.0.len() as u32).to_le_bytes().to_vec();
        v.extend(&a.0);
        v.extend(&b.0);
        v
    }

    fn cargar(&self, d: &[u8]) -> bool {
        let Some((n, resto)) = d.split_first_chunk::<4>() else { return false };
        let n = u32::from_le_bytes(*n) as usize;
        if n > resto.len() {
            return false;
        }
        let (a, b) = resto.split_at(n);
        unsafe {
            let bien = a.is_empty() || self.comp.setState(flujo(&Memoria::nueva(a))) == kResultOk;
            if let Some(k) = &self.ctrl {
                k.setComponentState(flujo(&Memoria::nueva(a)));
                if !b.is_empty() {
                    k.setState(flujo(&Memoria::nueva(b)));
                }
            }
            bien
        }
    }

    fn latencia(&self) -> u32 {
        unsafe { self.proc.getLatencySamples() }
    }

    fn reactivar(&self) {
        self.apagar();
        let _ = unsafe { self.activar() };
    }

    fn reiniciar(&self) {
        self.reactivar();
    }

    fn procesar(&self, b: &mut [[f32; 2]], ev: &[Evento], par: &[(u32, f64)], t: &Transporte, callar: bool, salen: &mut Vec<(u32, f64)>) -> bool {
        // `cruce` garantiza que solo un hilo llega aquí.
        let a = unsafe { &mut *self.audio.get() };
        let n = b.len();
        for d in &mut a.ent.datos {
            d[..n].fill(0.0);
        }
        for d in &mut a.sal.datos {
            d[..n].fill(0.0);
        }
        match a.ent.principal() {
            0 => {}
            1 => b.iter().zip(&mut a.ent.datos[0]).for_each(|(s, x)| *x = (s[0] + s[1]) * 0.5),
            _ => (0..2).for_each(|c| b.iter().zip(&mut a.ent.datos[c]).for_each(|(s, x)| *x = s[c])),
        }
        let lista = unsafe { &mut *a.eventos.0.get() };
        lista.clear();
        for e in ev.iter().take(lista.capacity()) {
            let tipo = if e.enciende { Event_::EventTypes_::kNoteOnEvent } else { Event_::EventTypes_::kNoteOffEvent } as u16;
            let cuerpo = if e.enciende {
                Event__type0 { noteOn: NoteOnEvent { channel: 0, pitch: e.tono as i16, tuning: 0.0, velocity: e.fuerza, length: 0, noteId: -1 } }
            } else {
                Event__type0 { noteOff: NoteOffEvent { channel: 0, pitch: e.tono as i16, velocity: 0.0, noteId: -1, tuning: 0.0 } }
            };
            lista.push(Event { busIndex: 0, sampleOffset: e.espera as i32, ppqPosition: t.negras, flags: 0, r#type: tipo, __field0: cuerpo });
        }
        a.cambios.n.set(0);
        a.salen.n.set(0);
        for (id, v) in par {
            if let Some((_, c)) = a.cambios.agregar(*id) {
                c.punto.set((0, *v));
                c.n.set(1);
            }
        }
        use ProcessContext_::StatesAndFlags_ as F;
        let mut ctx: ProcessContext = unsafe { std::mem::zeroed() };
        ctx.state = (F::kTempoValid | F::kTimeSigValid | F::kProjectTimeMusicValid | F::kBarPositionValid) as u32 | if t.tocando { F::kPlaying as u32 } else { 0 };
        ctx.sampleRate = self.fs as f64;
        ctx.projectTimeSamples = t.muestra as i64;
        ctx.projectTimeMusic = t.negras;
        ctx.barPositionMusic = (t.negras / 4.0).floor() * 4.0;
        ctx.tempo = t.tempo;
        (ctx.timeSigNumerator, ctx.timeSigDenominator) = (4, 4);
        for x in a.ent.buses.iter_mut().chain(&mut a.sal.buses) {
            x.silenceFlags = 0;
        }
        let mut d = ProcessData {
            processMode: self.modo,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
            numSamples: n as i32,
            numInputs: a.ent.buses.len() as i32,
            numOutputs: a.sal.buses.len() as i32,
            inputs: a.ent.buses.as_mut_ptr(),
            outputs: a.sal.buses.as_mut_ptr(),
            inputParameterChanges: a.cambios.as_com_ref::<IParameterChanges>().unwrap().as_ptr(),
            outputParameterChanges: a.salen.as_com_ref::<IParameterChanges>().unwrap().as_ptr(),
            inputEvents: a.eventos.as_com_ref::<IEventList>().unwrap().as_ptr(),
            outputEvents: a.sobran.as_com_ref::<IEventList>().unwrap().as_ptr(),
            processContext: &mut ctx,
        };
        let bien = unsafe {
            if callar {
                self.proc.setProcessing(0);
                self.proc.setProcessing(1);
            }
            self.proc.process(&mut d) == kResultOk
        };
        for c in a.salen.colas.iter().take(a.salen.n.get()).filter(|c| c.n.get() > 0) {
            if salen.len() < salen.capacity() {
                salen.push((c.id.get(), c.punto.get().1));
            }
        }
        if !bien || a.sal.principal() == 0 {
            return false;
        }
        let der = (a.sal.principal() > 1) as usize;
        for (i, s) in b.iter_mut().enumerate() {
            *s = [a.sal.datos[0][i], a.sal.datos[der][i]];
        }
        true
    }

    #[cfg(not(windows))]
    fn latido(&self) {
        self.marco.vueltas.atender();
    }

    fn tiene_ventana(&self) -> bool {
        // Solo se sabe pidiéndola; `abrir` avisa si no hay.
        self.ctrl.is_some()
    }

    fn preparar_vista(&self, escala: f32) -> Result<(), String> {
        let k = self.ctrl.as_ref().ok_or("Este plugin no tiene ventana")?;
        unsafe {
            let v = ComPtr::from_raw(k.createView(ViewType::kEditor)).ok_or("Este plugin no tiene ventana")?;
            if v.isPlatformTypeSupported(VENTANA) != kResultOk {
                return Err("La ventana del plugin no es para este sistema".into());
            }
            v.setFrame(self.marco.as_com_ref::<IPlugFrame>().unwrap().as_ptr());
            if let Some(e) = v.cast::<IPlugViewContentScaleSupport>() {
                e.setContentScaleFactor(escala);
            }
            *self.vista.borrow_mut() = Some(v);
            Ok(())
        }
    }

    fn poner_vista(&self, padre: Manija) -> Result<(), String> {
        let v = self.vista.borrow().clone().ok_or("Sin vista")?;
        if unsafe { v.attached(padre as *mut c_void, VENTANA) } != kResultOk {
            return Err("El plugin no pudo abrir su ventana".into());
        }
        Ok(())
    }

    fn medida(&self) -> Option<(i32, i32, bool)> {
        #[cfg(test)]
        if super::pruebas::NIEGA.get() > 0 {
            super::pruebas::NIEGA.set(super::pruebas::NIEGA.get() - 1);
            return None;
        }
        let v = self.vista.borrow().clone()?;
        let mut r = ViewRect { left: 0, top: 0, right: 0, bottom: 0 };
        let bien = unsafe { v.getSize(&mut r) } == kResultOk;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        (bien && w > 0 && h > 0).then(|| (w, h, unsafe { v.canResize() } == kResultOk))
    }

    fn estirar_vista(&self, ancho: i32, alto: i32) {
        let Some(v) = self.vista.borrow().clone() else { return };
        let mut r = ViewRect { left: 0, top: 0, right: ancho, bottom: alto };
        unsafe {
            v.checkSizeConstraint(&mut r);
            v.onSize(&mut r);
        }
    }

    fn quitar_vista(&self) {
        if let Some(v) = self.vista.borrow_mut().take() {
            unsafe {
                v.removed();
                v.setFrame(null_mut());
            }
        }
    }
}

impl Drop for V3 {
    fn drop(&mut self) {
        self.quitar_vista();
        self.apagar();
        unsafe {
            if let Some((a, b)) = self.enlace.take() {
                a.disconnect(b.as_ptr());
                b.disconnect(a.as_ptr());
            }
            if let Some(k) = self.ctrl.take() {
                k.setComponentHandler(null_mut());
                if self.aparte {
                    k.terminate();
                }
            }
            self.comp.terminate();
        }
    }
}
