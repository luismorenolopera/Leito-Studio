//! Encontrar los plugins instalados. Cada archivo se examina en un proceso aparte: si uno se
//! cuelga o se cae, el programa sigue.

use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Extensión de los VST2.
pub const BIBLIOTECA: &str = if cfg!(windows) { "dll" } else { "so" };

const MARCA: &str = "LEITO-FICHAS ";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Examinado {
    fecha: u64,
    pub fichas: Vec<Ficha>,
    pub error: Option<String>,
}

/// Lo que ya se examinó. Se guarda en disco para no repetirlo.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Catalogo {
    pub carpetas: Vec<PathBuf>,
    pub archivos: BTreeMap<String, Examinado>,
}

fn archivo_catalogo() -> Option<PathBuf> {
    Some(crate::ajustes::carpeta()?.join("plugins.json"))
}

impl Catalogo {
    pub fn leer() -> Self {
        archivo_catalogo().and_then(|r| std::fs::read_to_string(r).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn guardar(&self) {
        if let (Some(r), Ok(t)) = (archivo_catalogo(), serde_json::to_string(self)) {
            let _ = r.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(r, t);
        }
    }

    /// Todos, por nombre.
    pub fn fichas(&self) -> Vec<Ficha> {
        let mut v: Vec<Ficha> = self.archivos.values().flat_map(|e| e.fichas.iter().cloned()).collect();
        // Un AppImage cambia de carpeta cada vez que se abre: la que se guardó puede no existir ya.
        for propio in [ficha_lama(), ficha_robot(), ficha_funk(), ficha_talker()].into_iter().filter(|f| Path::new(&f.ruta).exists()) {
            v.retain(|f| f.clase != propio.clase);
            v.push(propio);
        }
        v.sort_by_key(|f| (f.nombre.to_lowercase(), f.formato == Formato::Vst2));
        v
    }

    pub fn fallidos(&self) -> impl Iterator<Item = (&String, &String)> {
        self.archivos.iter().filter_map(|(r, e)| Some((r, e.error.as_ref()?)))
    }
}

/// La carpeta con los plugins que vienen con el programa: junto a él, o en `lib` si está instalado en Linux.
pub fn carpeta_incluidos() -> Option<PathBuf> {
    let aqui = std::env::current_exe().ok()?.canonicalize().ok()?.parent()?.to_path_buf();
    // `canonicalize` agrega en Windows un prefijo que otros programas no entienden.
    let aqui = PathBuf::from(aqui.to_string_lossy().trim_start_matches(r"\\?\"));
    [aqui.join("plugins"), aqui.join("../lib/leito-studio/plugins")].into_iter().find(|c| c.is_dir())
}

/// Uno de los plugins que vienen con el programa.
pub fn incluido(archivo: &std::ffi::OsStr) -> Option<PathBuf> {
    Some(carpeta_incluidos()?.join(archivo)).filter(|r| r.exists())
}

pub const LAMA_CLASE: &str = "654C6C4574694C6F616D61566F7A3031";

pub const ROBOT_CLASE: &str = "7469654C526F626F6F74566F7A303031";

pub const FUNK_CLASE: &str = "7469654C466F6E756B37307356303031";

pub const TALKER_CLASE: &str = "7469654C546F6C616B65724450303031";

/// Los plugins que vienen con el programa se conocen de antemano, para que aparezcan sin tener que buscarlos.
fn propia(nombre: &str, clase: &str) -> Ficha {
    let archivo = format!("{nombre}.vst3");
    let ruta = incluido(archivo.as_ref()).unwrap_or_else(|| archivo.into());
    Ficha { nombre: nombre.into(), fabricante: "Leito Studio".into(), formato: Formato::Vst3, ruta: ruta.to_string_lossy().into(), clase: clase.into(), instrumento: true }
}

pub fn ficha_lama() -> Ficha {
    propia("El Leito Lama", LAMA_CLASE)
}

pub fn ficha_robot() -> Ficha {
    propia("Leito Robot", ROBOT_CLASE)
}

pub fn ficha_funk() -> Ficha {
    propia("Leito Funk", FUNK_CLASE)
}

pub fn ficha_talker() -> Ficha {
    propia("Leito Talker", TALKER_CLASE)
}

/// Rechaza lo que un programa de 64 bits no puede cargar, con la razón.
#[cfg(not(windows))]
pub fn arquitectura(ruta: &Path) -> Result<(), String> {
    let mut b = [0u8; 20];
    let leido = std::fs::File::open(ruta).and_then(|mut f| f.read_exact(&mut b));
    match (leido.is_ok() && b[..4] == *b"\x7fELF", b[4], u16::from_le_bytes([b[18], b[19]])) {
        (true, 2, 62) => Ok(()),
        (true, 1, _) => Err("Es de 32 bits; hace falta la versión de 64".into()),
        (true, _, 183) => Err("Es para procesadores ARM".into()),
        (true, ..) => Err("Es para otro procesador".into()),
        _ if b[..2] == *b"MZ" => Err("Es para Windows; hace falta la versión para Linux".into()),
        _ => Err("No es una biblioteca de Linux".into()),
    }
}

/// Rechaza lo que un programa de 64 bits no puede cargar, con la razón.
#[cfg(windows)]
pub fn arquitectura(ruta: &Path) -> Result<(), String> {
    use std::io::{Seek, SeekFrom};
    let leer = || -> std::io::Result<u16> {
        let mut f = std::fs::File::open(ruta)?;
        let (mut a, mut b) = ([0u8; 4], [0u8; 6]);
        f.seek(SeekFrom::Start(0x3c))?;
        f.read_exact(&mut a)?;
        f.seek(SeekFrom::Start(u32::from_le_bytes(a) as u64))?;
        f.read_exact(&mut b)?;
        Ok(if b[..2] == *b"PE" { u16::from_le_bytes([b[4], b[5]]) } else { 0 })
    };
    match leer() {
        Ok(0x8664) => Ok(()),
        Ok(0x14c) => Err("Es de 32 bits; hace falta la versión de 64".into()),
        Ok(0xaa64) => Err("Es para procesadores ARM".into()),
        _ => Err("No es una biblioteca de Windows".into()),
    }
}

#[cfg(not(windows))]
fn carpetas_comunes() -> Vec<(PathBuf, bool)> {
    let mut c = vec![];
    if let Some(p) = std::env::var_os("HOME").map(PathBuf::from) {
        c.extend([(p.join(".vst3"), false), (p.join(".vst"), true)]);
        c.extend(["Documentos", "Documents"].map(|d| (p.join(d).join("Plugins VST"), true)));
    }
    for raiz in ["/usr/lib", "/usr/lib64", "/usr/local/lib", "/usr/lib/x86_64-linux-gnu"].map(PathBuf::from) {
        c.extend([(raiz.join("vst3"), false), (raiz.join("vst"), true), (raiz.join("lxvst"), true)]);
    }
    c
}

#[cfg(windows)]
fn carpetas_comunes() -> Vec<(PathBuf, bool)> {
    let v = |n: &str| std::env::var_os(n).map(PathBuf::from);
    let mut c = vec![];
    if let Some(p) = v("CommonProgramFiles") {
        c.push((p.join("VST3"), false));
        c.push((p.join("VST2"), true));
        c.push((p.join("Steinberg").join("VST2"), true));
    }
    if let Some(p) = v("LOCALAPPDATA") {
        c.push((p.join("Programs").join("Common").join("VST3"), false));
    }
    if let Some(p) = v("USERPROFILE") {
        c.push((p.join("Documents").join("Plugins VST"), true));
    }
    if let Some(p) = v("ProgramFiles") {
        c.push((p.join("VstPlugins"), true));
        c.push((p.join("VSTPlugins"), true));
        c.push((p.join("Steinberg").join("VstPlugins"), true));
    }
    c.extend(carpeta_del_registro().map(|p| (p, true)));
    c
}

#[cfg(windows)]
/// Donde los instaladores de VST2 anotan la carpeta elegida.
fn carpeta_del_registro() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut b = [0u16; 1024];
    let mut n = 2048u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w("SOFTWARE\\VST").as_ptr(), w("VSTPluginsPath").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr() as *mut _, &mut n) };
    let t = String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1).min(1024)]);
    (r == 0 && !t.is_empty()).then(|| PathBuf::from(t))
}

/// Las bibliotecas que no son plugins ni se cargan: solo se mira si nombran la función de entrada.
fn parece_vst2(r: &Path) -> bool {
    let clave = b"VSTPluginMain";
    std::fs::read(r).is_ok_and(|d| d.windows(clave.len()).any(|v| v == clave))
}

/// Archivos por examinar en una carpeta.
pub(super) fn candidatos(carpeta: &Path, vst2: bool, v: &mut Vec<PathBuf>) {
    let mut faltan = vec![(carpeta.to_path_buf(), 0)];
    while let Some((c, nivel)) = faltan.pop() {
        for e in std::fs::read_dir(&c).into_iter().flatten().flatten() {
            let r = e.path();
            let ext = r.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ext == "vst3" {
                v.push(r);
            } else if e.file_type().is_ok_and(|t| t.is_dir()) {
                if nivel < 6 {
                    faltan.push((r, nivel + 1));
                }
            } else if vst2 && ext == BIBLIOTECA {
                v.push(r);
            }
        }
    }
}

fn fecha(r: &Path) -> u64 {
    let r = v3::binario(r).unwrap_or_else(|_| r.to_path_buf());
    std::fs::metadata(r).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

fn es_vst3(r: &Path) -> bool {
    r.extension().is_some_and(|x| x.eq_ignore_ascii_case("vst3"))
}

/// Examina en este mismo proceso.
pub fn examinar(ruta: &Path) -> Result<Vec<Ficha>, String> {
    let f = if es_vst3(ruta) { v3::examinar(ruta)? } else { v2::examinar(ruta)? };
    if f.is_empty() { Err("No trae ningún plugin de audio".into()) } else { Ok(f) }
}

/// Lo que corre el proceso aparte: `leito-studio --examinar ARCHIVO`.
pub fn proceso_aparte(ruta: &Path) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode};
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
    }
    iniciar_ole();
    println!("{MARCA}{}", serde_json::to_string(&examinar(ruta)).unwrap_or_default());
    // Sin despedidas: algunos plugins se caen al descargarse.
    std::process::exit(0);
}

/// En Windows los plugins esperan COM listo. Con ventana ya lo hace la propia ventana.
pub fn iniciar_ole() {
    #[cfg(windows)]
    unsafe { windows_sys::Win32::System::Ole::OleInitialize(std::ptr::null()) };
}

/// Examina un archivo en otro proceso, con límite de tiempo.
pub fn examinar_aparte(ruta: &Path) -> Examinado {
    let hacer = || -> Result<Vec<Ficha>, String> {
        arquitectura(&if es_vst3(ruta) { v3::binario(ruta)? } else { ruta.to_path_buf() })?;
        use std::process::{Command, Stdio};
        let yo = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut orden = Command::new(yo);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const SIN_CONSOLA: u32 = 0x0800_0000;
            orden.creation_flags(SIN_CONSOLA);
        }
        let mut hijo = orden
            .arg("--examinar")
            .arg(ruta)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut sale = hijo.stdout.take().ok_or("Sin salida")?;
        let lector = std::thread::spawn(move || {
            let mut b = vec![];
            let _ = sale.read_to_end(&mut b);
            String::from_utf8_lossy(&b).into_owned()
        });
        let limite = Instant::now() + Duration::from_secs(45);
        while hijo.try_wait().map_err(|e| e.to_string())?.is_none() {
            if Instant::now() > limite {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return Err("No respondió en 45 segundos".into());
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        let texto = lector.join().unwrap_or_default();
        let linea = texto.lines().rev().find_map(|l| Some(l.split_once(MARCA)?.1)).ok_or("Se cayó al examinarlo")?;
        serde_json::from_str::<Result<Vec<Ficha>, String>>(linea).map_err(|e| e.to_string())?
    };
    let (fichas, error) = match hacer() {
        Ok(f) => (f, None),
        Err(e) => (vec![], Some(e)),
    };
    Examinado { fecha: fecha(ruta), fichas, error }
}

pub enum Avance {
    Archivo(usize, usize, String),
    Fin(Catalogo),
}

/// Busca en las carpetas comunes y en las del catálogo, en otro hilo. Con `todo` repite lo ya visto.
pub fn buscar(mut cat: Catalogo, todo: bool, comunes: bool) -> mpsc::Receiver<Avance> {
    let (envia, recibe) = mpsc::channel();
    std::thread::spawn(move || {
        let mut v = vec![];
        for (c, vst2) in if comunes { carpetas_comunes() } else { vec![] }.iter().map(|c| (&c.0, c.1)).chain(cat.carpetas.iter().map(|c| (c, true))) {
            candidatos(c, vst2, &mut v);
        }
        v.sort();
        // En Windows «VstPlugins» y «VSTPlugins» son la misma carpeta.
        v.dedup_by_key(|r| r.to_string_lossy().to_lowercase());
        let antes = std::mem::take(&mut cat.archivos);
        let n = v.len();
        for (i, r) in v.into_iter().enumerate() {
            let clave = r.to_string_lossy().to_string();
            if envia.send(Avance::Archivo(i, n, clave.clone())).is_err() {
                return;
            }
            let e = match antes.get(&clave) {
                Some(e) if !todo && e.fecha == fecha(&r) => e.clone(),
                _ if !es_vst3(&r) && !parece_vst2(&r) => continue,
                _ => examinar_aparte(&r),
            };
            cat.archivos.insert(clave, e);
        }
        let _ = envia.send(Avance::Fin(cat));
    });
    recibe
}
