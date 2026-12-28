//! VST2. Las definiciones están escritas aquí: son pocas y el formato ya no cambia.

use super::*;
use std::cell::UnsafeCell;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;

type Despacho = unsafe extern "C" fn(*mut AEffect, i32, i32, isize, *mut c_void, f32) -> isize;
type Proceso = unsafe extern "C" fn(*mut AEffect, *const *const f32, *mut *mut f32, i32);

#[repr(C)]
struct AEffect {
    magia: i32,
    despacho: Despacho,
    _acumular: usize,
    poner: unsafe extern "C" fn(*mut AEffect, i32, f32),
    leer: unsafe extern "C" fn(*mut AEffect, i32) -> f32,
    programas: i32,
    params: i32,
    entradas: i32,
    salidas: i32,
    banderas: i32,
    /// Reservado para el anfitrión: aquí va el puntero a `Contexto`.
    nuestro: isize,
    _res2: isize,
    latencia: i32,
    _viejos: [i32; 2],
    _razon: f32,
    _objeto: *mut c_void,
    _usuario: *mut c_void,
    id: i32,
    _version: i32,
    procesar: Option<Proceso>,
    _procesar64: usize,
    _futuro: [u8; 56],
}

const MAGIA: i32 = i32::from_be_bytes(*b"VstP");
const CON_VENTANA: i32 = 1;
const REEMPLAZA: i32 = 1 << 4;
const POR_BLOQUES: i32 = 1 << 5;
const ES_SINTE: i32 = 1 << 8;

/// Órdenes del programa al plugin.
mod op {
    pub const ABRIR: i32 = 0;
    pub const CERRAR: i32 = 1;
    pub const PONER_PROGRAMA: i32 = 2;
    pub const PROGRAMA: i32 = 3;
    pub const UNIDAD: i32 = 6;
    pub const TEXTO: i32 = 7;
    pub const NOMBRE: i32 = 8;
    pub const FRECUENCIA: i32 = 10;
    pub const BLOQUE: i32 = 11;
    pub const ENCENDER: i32 = 12;
    pub const TAMANO: i32 = 13;
    pub const VER: i32 = 14;
    pub const OCULTAR: i32 = 15;
    pub const LATIDO: i32 = 19;
    pub const SACAR_ESTADO: i32 = 23;
    pub const METER_ESTADO: i32 = 24;
    pub const EVENTOS: i32 = 25;
    pub const CATEGORIA: i32 = 35;
    pub const NOMBRE_EFECTO: i32 = 45;
    pub const FABRICANTE: i32 = 47;
    pub const PRODUCTO: i32 = 48;
    pub const SIGUIENTE: i32 = 70;
    pub const EMPEZAR: i32 = 71;
    pub const TERMINAR: i32 = 72;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Tiempo {
    muestra: f64,
    fs: f64,
    nanos: f64,
    negras: f64,
    tempo: f64,
    compas: f64,
    ciclo: [f64; 2],
    metrica: [i32; 2],
    smpte: [i32; 2],
    reloj: i32,
    banderas: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Midi {
    tipo: i32,
    bytes: i32,
    espera: i32,
    banderas: i32,
    largo: i32,
    desfase: i32,
    datos: [u8; 4],
    detalle: [u8; 4],
}

const MAX_MIDI: usize = 1024;

#[repr(C)]
struct ListaMidi {
    n: i32,
    _res: isize,
    p: [*mut Midi; MAX_MIDI],
}

/// Lo que se consulta desde las llamadas del plugin.
struct Contexto {
    buzon: Arc<Buzon>,
    fs: f32,
    exporta: bool,
    tiempo: UnsafeCell<Tiempo>,
}

thread_local! {
    /// Mientras se crea un plugin todavía no hay dónde guardar su contexto.
    static CREANDO: std::cell::Cell<(*const Contexto, i32)> = const { std::cell::Cell::new((std::ptr::null(), 0)) };
}

unsafe extern "C" fn llamada(e: *mut AEffect, orden: i32, indice: i32, valor: isize, p: *mut c_void, opt: f32) -> isize {
    let (creando, clase) = CREANDO.get();
    let cx = unsafe { if !e.is_null() && (*e).nuestro != 0 { ((*e).nuestro as *const Contexto).as_ref() } else { creando.as_ref() } };
    let texto = |s: &CStr| unsafe {
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(s.as_ptr(), p as *mut c_char, s.count_bytes() + 1);
        }
        1
    };
    match orden {
        0 => {
            if let Some(c) = cx {
                c.buzon.editado(indice as u32, opt as f64, false);
            }
            0
        }
        1 => 2400,
        2 => clase as isize,
        7 => cx.map_or(0, |c| c.tiempo.get() as isize),
        13 => {
            if let Some(c) = cx {
                c.buzon.avisar(REVISAR_PARAMS | REACTIVAR);
            }
            1
        }
        15 => cx.map_or(0, |c| {
            ventana::medir(c.buzon.hwnd(), indice, valor as i32);
            1
        }),
        16 => cx.map_or(0, |c| c.fs as isize),
        17 => crate::motor::BLOQUE as isize,
        // Nivel del hilo: 1 interfaz, 2 audio, 4 exportando.
        23 => cx.map_or(0, |c| if c.exporta { 4 } else if std::thread::current().id() == c.buzon.hilo { 1 } else { 2 }),
        24 => 1,
        32 => texto(c"Leito"),
        33 => texto(c"Leito Studio"),
        34 => 100,
        37 if !p.is_null() => {
            let que = unsafe { CStr::from_ptr(p as *const c_char) }.to_bytes();
            [&b"sendVstEvents"[..], b"sendVstMidiEvent", b"sendVstTimeInfo", b"sizeWindow", b"startStopProcess", b"shellCategory"].contains(&que) as isize
        }
        38 => 1,
        42 => {
            if let Some(c) = cx {
                c.buzon.avisar(REVISAR_PARAMS);
            }
            1
        }
        6 | 43 | 44 => 1,
        _ => 0,
    }
}

fn abrir(ruta: &Path, clase: i32, cx: &Contexto) -> Result<*mut AEffect, String> {
    let h = cargar_dll(ruta)?;
    let f = funcion(h, c"VSTPluginMain").or_else(|| funcion(h, c"main")).ok_or("No es un plugin VST2")?;
    type Llamada = unsafe extern "C" fn(*mut AEffect, i32, i32, isize, *mut c_void, f32) -> isize;
    let f: unsafe extern "C" fn(Llamada) -> *mut AEffect = unsafe { std::mem::transmute(f) };
    CREANDO.set((cx, clase));
    let e = unsafe { f(llamada) };
    CREANDO.set((std::ptr::null(), 0));
    if e.is_null() || unsafe { (*e).magia } != MAGIA {
        return Err("El plugin no quiso iniciar".into());
    }
    unsafe {
        (*e).nuestro = cx as *const Contexto as isize;
        ((*e).despacho)(e, op::ABRIR, 0, 0, null_mut(), 0.0);
    }
    Ok(e)
}

unsafe fn pedir_texto(e: *mut AEffect, orden: i32, indice: i32) -> String {
    // El formato dice 8 o 64 letras, pero muchos escriben más.
    let mut b = [0u8; 1024];
    unsafe { ((*e).despacho)(e, orden, indice, 0, b.as_mut_ptr() as *mut c_void, 0.0) };
    b[1023] = 0;
    String::from_utf8_lossy(CStr::from_bytes_until_nul(&b).unwrap_or_default().to_bytes()).trim().to_string()
}

pub fn examinar(ruta: &Path) -> Result<Vec<Ficha>, String> {
    let nuevo = || Box::new(Contexto { buzon: Buzon::nuevo(), fs: 48_000.0, exporta: false, tiempo: Default::default() });
    let archivo = || ruta.file_stem().map_or(String::new(), |s| s.to_string_lossy().into());
    let ficha = |e: *mut AEffect, nombre: String| unsafe {
        let cat = ((*e).despacho)(e, op::CATEGORIA, 0, 0, null_mut(), 0.0);
        Ficha {
            nombre,
            fabricante: pedir_texto(e, op::FABRICANTE, 0),
            formato: Formato::Vst2,
            ruta: ruta.to_string_lossy().into(),
            clase: (*e).id.to_string(),
            instrumento: (*e).banderas & ES_SINTE != 0 || cat == 2,
        }
    };
    let cx = nuevo();
    let e = abrir(ruta, 0, &cx)?;
    let mut fichas = vec![];
    unsafe {
        let cerrar = |e: *mut AEffect| ((*e).despacho)(e, op::CERRAR, 0, 0, null_mut(), 0.0);
        if ((*e).despacho)(e, op::CATEGORIA, 0, 0, null_mut(), 0.0) == 10 {
            // Un contenedor: trae varios plugins y se abre pidiendo uno por su número.
            let mut trae = vec![];
            while trae.len() < 500 {
                let mut b = [0u8; 256];
                let id = ((*e).despacho)(e, op::SIGUIENTE, 0, 0, b.as_mut_ptr() as *mut c_void, 0.0) as i32;
                if id == 0 {
                    break;
                }
                b[255] = 0;
                trae.push((id, String::from_utf8_lossy(CStr::from_bytes_until_nul(&b).unwrap_or_default().to_bytes()).to_string()));
            }
            cerrar(e);
            for (id, nombre) in trae {
                let cx = nuevo();
                if let Ok(e) = abrir(ruta, id, &cx) {
                    fichas.push(Ficha { clase: id.to_string(), ..ficha(e, nombre) });
                    cerrar(e);
                }
            }
        } else {
            let nombre = [op::NOMBRE_EFECTO, op::PRODUCTO].into_iter().map(|o| pedir_texto(e, o, 0)).find(|s| !s.is_empty()).unwrap_or_else(archivo);
            fichas.push(ficha(e, nombre));
            cerrar(e);
        }
    }
    Ok(fichas)
}

struct AudioV2 {
    ent: Vec<Vec<f32>>,
    sal: Vec<Vec<f32>>,
    pe: Vec<*const f32>,
    ps: Vec<*mut f32>,
    midi: Vec<Midi>,
    lista: Box<ListaMidi>,
}

pub struct V2 {
    e: *mut AEffect,
    cx: Box<Contexto>,
    audio: UnsafeCell<AudioV2>,
}

impl V2 {
    pub fn nuevo(ficha: &Ficha, estado: &[u8], fs: f32, exporta: bool, buzon: Arc<Buzon>) -> Result<Self, String> {
        let cx = Box::new(Contexto { buzon, fs, exporta, tiempo: Default::default() });
        let e = abrir(Path::new(&ficha.ruta), ficha.clase.parse().unwrap_or(0), &cx)?;
        let v = V2 { e, cx, audio: UnsafeCell::new(AudioV2 { ent: vec![], sal: vec![], pe: vec![], ps: vec![], midi: vec![Midi::default(); MAX_MIDI], lista: Box::new(ListaMidi { n: 0, _res: 0, p: [null_mut(); MAX_MIDI] }) }) };
        let f = unsafe { &*e };
        if f.banderas & REEMPLAZA == 0 || f.procesar.is_none() {
            return Err("El plugin es demasiado viejo".into());
        }
        v.mandar(op::FRECUENCIA, 0, 0, null_mut(), fs);
        v.mandar(op::BLOQUE, 0, crate::motor::BLOQUE as isize, null_mut(), 0.0);
        if !estado.is_empty() {
            v.cargar(estado);
        }
        v.encender();
        Ok(v)
    }

    fn mandar(&self, orden: i32, indice: i32, valor: isize, p: *mut c_void, opt: f32) -> isize {
        unsafe { ((*self.e).despacho)(self.e, orden, indice, valor, p, opt) }
    }

    fn encender(&self) {
        let a = unsafe { &mut *self.audio.get() };
        let (ne, ns) = unsafe { ((*self.e).entradas.clamp(0, 256) as usize, (*self.e).salidas.clamp(0, 256) as usize) };
        a.ent = vec![vec![0.0; crate::motor::BLOQUE]; ne];
        a.sal = vec![vec![0.0; crate::motor::BLOQUE]; ns];
        a.pe = a.ent.iter().map(|x| x.as_ptr()).collect();
        a.ps = a.sal.iter_mut().map(|x| x.as_mut_ptr()).collect();
        self.mandar(op::ENCENDER, 0, 1, null_mut(), 0.0);
        self.mandar(op::EMPEZAR, 0, 0, null_mut(), 0.0);
    }

    fn apagar(&self) {
        self.mandar(op::TERMINAR, 0, 0, null_mut(), 0.0);
        self.mandar(op::ENCENDER, 0, 0, null_mut(), 0.0);
    }

    fn n_params(&self) -> i32 {
        unsafe { (*self.e).params.max(0) }
    }

    fn banderas(&self) -> i32 {
        unsafe { (*self.e).banderas }
    }

    fn rect(&self) -> Option<(i32, i32)> {
        let mut r: *const [i16; 4] = std::ptr::null();
        self.mandar(op::TAMANO, 0, 0, &mut r as *mut _ as *mut c_void, 0.0);
        let [arriba, izq, abajo, der] = *unsafe { r.as_ref() }?;
        Some(((der - izq) as i32, (abajo - arriba) as i32))
    }
}

impl Motorcito for V2 {
    fn params(&self) -> Vec<ParamPlugin> {
        (0..self.n_params())
            .map(|i| unsafe { ParamPlugin { id: i as u32, nombre: pedir_texto(self.e, op::NOMBRE, i), unidad: pedir_texto(self.e, op::UNIDAD, i), pasos: 0, defecto: 0.5 } })
            .collect()
    }

    fn valor(&self, id: u32) -> f64 {
        if (id as i32) < self.n_params() { unsafe { ((*self.e).leer)(self.e, id as i32) as f64 } } else { 0.0 }
    }

    fn texto(&self, id: u32, _: f64) -> String {
        // VST2 solo sabe mostrar el valor actual.
        unsafe { pedir_texto(self.e, op::TEXTO, id as i32) }
    }

    fn mostrar(&self, _: u32, _: f64) {
        // No hay copia aparte para la ventana: el valor cambia cuando lo recibe el audio.
    }

    fn estado(&self) -> Vec<u8> {
        if self.banderas() & POR_BLOQUES != 0 {
            let mut p: *mut c_void = null_mut();
            let n = self.mandar(op::SACAR_ESTADO, 0, 0, &mut p as *mut _ as *mut c_void, 0.0);
            if n > 0 && !p.is_null() {
                let mut v = vec![1];
                v.extend(unsafe { std::slice::from_raw_parts(p as *const u8, n as usize) });
                return v;
            }
        }
        let mut v = vec![0];
        v.extend((self.mandar(op::PROGRAMA, 0, 0, null_mut(), 0.0) as i32).to_le_bytes());
        (0..self.n_params()).for_each(|i| v.extend((self.valor(i as u32) as f32).to_le_bytes()));
        v
    }

    fn cargar(&self, d: &[u8]) -> bool {
        match d.split_first() {
            Some((1, bloque)) if self.banderas() & POR_BLOQUES != 0 => {
                let mut copia = bloque.to_vec();
                self.mandar(op::METER_ESTADO, 0, copia.len() as isize, copia.as_mut_ptr() as *mut c_void, 0.0);
                true
            }
            Some((0, resto)) if resto.len() >= 4 => {
                let mut v = resto.as_chunks::<4>().0.iter();
                self.mandar(op::PONER_PROGRAMA, 0, v.next().map_or(0, |b| i32::from_le_bytes(*b)) as isize, null_mut(), 0.0);
                for (i, b) in v.enumerate().take(self.n_params() as usize) {
                    unsafe { ((*self.e).poner)(self.e, i as i32, f32::from_le_bytes(*b)) };
                }
                true
            }
            _ => false,
        }
    }

    fn latencia(&self) -> u32 {
        unsafe { (*self.e).latencia.max(0) as u32 }
    }

    fn reactivar(&self) {
        self.apagar();
        self.encender();
    }

    fn reiniciar(&self) {
        self.reactivar();
    }

    fn procesar(&self, b: &mut [[f32; 2]], ev: &[Evento], par: &[(u32, f64)], t: &Transporte, callar: bool, _: &mut Vec<(u32, f64)>) -> bool {
        // `cruce` garantiza que solo un hilo llega aquí.
        let a = unsafe { &mut *self.audio.get() };
        let n = b.len();
        // Reproduciendo, y son válidos posición, tempo, compás y métrica.
        let banderas = (1 << 9) | (1 << 10) | (1 << 11) | (1 << 13) | if t.tocando { 2 } else { 0 };
        unsafe {
            *self.cx.tiempo.get() = Tiempo {
                muestra: t.muestra,
                fs: self.cx.fs as f64,
                negras: t.negras,
                tempo: t.tempo,
                compas: (t.negras / 4.0).floor() * 4.0,
                metrica: [4, 4],
                banderas,
                ..Default::default()
            }
        };
        for (id, v) in par.iter().filter(|p| (p.0 as i32) < self.n_params()) {
            unsafe { ((*self.e).poner)(self.e, *id as i32, *v as f32) };
        }
        let mut k = 0;
        let mut poner = |espera: u32, datos: [u8; 3]| {
            if k < MAX_MIDI {
                a.midi[k] = Midi { tipo: 1, bytes: 32, espera: espera as i32, datos: [datos[0], datos[1], datos[2], 0], ..Default::default() };
                a.lista.p[k] = &mut a.midi[k];
                k += 1;
            }
        };
        if callar {
            poner(0, [0xB0, 120, 0]);
            poner(0, [0xB0, 123, 0]);
        }
        for e in ev {
            poner(e.espera, if e.enciende { [0x90, e.tono, (e.fuerza * 127.0).round().clamp(1.0, 127.0) as u8] } else { [0x80, e.tono, 0] });
        }
        if k > 0 {
            a.lista.n = k as i32;
            self.mandar(op::EVENTOS, 0, 0, &mut *a.lista as *mut _ as *mut c_void, 0.0);
        }
        a.ent.iter_mut().for_each(|x| x[..n].fill(0.0));
        a.sal.iter_mut().for_each(|x| x[..n].fill(0.0));
        match a.ent.len() {
            0 => {}
            1 => b.iter().zip(&mut a.ent[0]).for_each(|(s, x)| *x = (s[0] + s[1]) * 0.5),
            _ => (0..2).for_each(|c| b.iter().zip(&mut a.ent[c]).for_each(|(s, x)| *x = s[c])),
        }
        let Some(f) = (unsafe { (*self.e).procesar }) else { return false };
        unsafe { f(self.e, a.pe.as_ptr(), a.ps.as_mut_ptr(), n as i32) };
        if a.sal.is_empty() {
            return false;
        }
        let der = (a.sal.len() > 1) as usize;
        for (i, s) in b.iter_mut().enumerate() {
            *s = [a.sal[0][i], a.sal[der][i]];
        }
        true
    }

    fn tiene_ventana(&self) -> bool {
        self.banderas() & CON_VENTANA != 0
    }

    fn preparar_vista(&self, _: f32) -> Result<(i32, i32, bool), String> {
        if !self.tiene_ventana() {
            return Err("Este plugin no tiene ventana".into());
        }
        // Algunos solo saben su tamaño después de abrir.
        let (w, h) = self.rect().filter(|r| r.0 > 0 && r.1 > 0).unwrap_or((640, 400));
        Ok((w, h, false))
    }

    fn poner_vista(&self, padre: Manija) -> Result<(i32, i32), String> {
        self.mandar(op::VER, 0, 0, padre, 0.0);
        self.rect().filter(|r| r.0 > 0 && r.1 > 0).ok_or_else(|| "El plugin no pudo abrir su ventana".into())
    }

    fn estirar_vista(&self, _: i32, _: i32) {}

    fn quitar_vista(&self) {
        self.mandar(op::OCULTAR, 0, 0, null_mut(), 0.0);
    }

    fn latido(&self) {
        if !self.cx.buzon.hwnd().is_null() {
            self.mandar(op::LATIDO, 0, 0, null_mut(), 0.0);
        }
    }
}

impl Drop for V2 {
    fn drop(&mut self) {
        self.apagar();
        // Al cerrarse, el plugin libera su propia estructura.
        self.mandar(op::CERRAR, 0, 0, null_mut(), 0.0);
    }
}
