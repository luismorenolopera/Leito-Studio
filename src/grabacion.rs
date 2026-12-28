//! Grabar de una entrada de audio, alineado con la canción.
//!
//! La entrada y la salida son flujos distintos. De cada uno se anota en qué momento pasó su primera muestra
//! por el conector, y con eso se sabe qué parte de lo grabado corresponde al inicio de la canción.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Nanosegundos desde que arrancó el programa. Nunca es 0, que significa «todavía no».
pub fn reloj() -> u64 {
    static CERO: LazyLock<Instant> = LazyLock::new(|| Instant::now() - Duration::from_secs(1));
    CERO.elapsed().as_nanos() as u64
}

/// Cuánto espera el sistema por la tarjeta antes de revisar cómo está. Sin esto, en Linux un corte que no se avise
/// deja el audio detenido para siempre.
pub const LIMITE: Option<Duration> = if cfg!(target_os = "linux") { Some(Duration::from_millis(500)) } else { None };

/// Muestras por bloque en Linux. PipeWire puede trabajar con bloques más grandes que los de un programa, y entonces
/// el sonido se corta sin parar y la canción no avanza: por eso crece cuando hay cortes seguidos.
pub static BLOQUE_LINUX: AtomicU32 = AtomicU32::new(BLOQUE_MIN);
pub const BLOQUE_MIN: u32 = 512;
pub const BLOQUE_MAX: u32 = 8192;

/// El tamaño que se le pide al equipo, dentro de lo que admite. En los demás sistemas decide él.
pub fn bloque(c: &cpal::SupportedStreamConfig, minimo: u32) -> cpal::BufferSize {
    let quiere = BLOQUE_LINUX.load(Relaxed).max(minimo);
    match c.buffer_size() {
        _ if !cfg!(target_os = "linux") => cpal::BufferSize::Default,
        // Caben al menos dos bloques.
        cpal::SupportedBufferSize::Range { min, max } => cpal::BufferSize::Fixed(quiere.clamp(*min, (*max).max(*min))),
        cpal::SupportedBufferSize::Unknown => cpal::BufferSize::Default,
    }
}

/// Canales que se graban juntos, contando desde 0. Si son el mismo, la toma es mono.
pub type Par = (usize, usize);

/// Tope de una toma: más allá ocuparía demasiada memoria.
pub const MAX_SEGUNDOS: usize = 20 * 60;

struct Toma {
    pares: Vec<Par>,
    datos: Vec<Vec<[f32; 2]>>,
    /// Momento en que se capturó la primera muestra.
    cero: u64,
}

/// Lo que comparten el hilo de la entrada y la interfaz.
struct Receptor {
    canales: usize,
    fs: f32,
    picos: Vec<AtomicU32>,
    toma: Mutex<Option<Toma>>,
}

impl Receptor {
    /// `cuando`: el momento en que se capturó la primera muestra del bloque.
    fn bloque(&self, muestras: impl Iterator<Item = f32> + Clone, cuadros: usize, cuando: u64) {
        for (c, p) in self.picos.iter().enumerate() {
            let pico = muestras.clone().skip(c).step_by(self.canales).fold(0f32, |a, v| a.max(v.abs()));
            if pico > f32::from_bits(p.load(Relaxed)) {
                p.store(pico.to_bits(), Relaxed);
            }
        }
        let mut t = self.toma.lock().unwrap();
        let Some(t) = &mut *t else { return };
        let hay = t.datos[0].len();
        if hay + cuadros > MAX_SEGUNDOS * self.fs as usize {
            return;
        }
        // Los avisos del sistema llegan tarde, nunca temprano: vale el más adelantado de los primeros. Más allá
        // de dos segundos pesaría más la diferencia entre los relojes de los dos equipos.
        if hay < 2 * self.fs as usize {
            let cero = cuando.saturating_sub((hay as f64 / self.fs as f64 * 1e9) as u64).max(1);
            t.cero = if hay == 0 { cero } else { t.cero.min(cero) };
        }
        for (d, (a, b)) in t.datos.iter_mut().zip(&t.pares) {
            let uno = |c: usize| muestras.clone().skip(c).step_by(self.canales);
            d.extend(uno(*a).zip(uno(*b)).map(|(a, b)| [a, b]));
        }
    }
}

/// Una entrada de audio abierta.
pub struct Entrada {
    _flujo: Option<cpal::Stream>,
    /// Solo en la simulada: para que su hilo termine.
    _vive: Arc<()>,
    pub equipo: String,
    /// Tiene los seis canales de la pedalera, directo o a través de PipeWire.
    pub seis: bool,
    r: Arc<Receptor>,
}

/// Un equipo de audio: su identificador y su nombre.
#[derive(Clone, Debug, PartialEq)]
pub struct Equipo {
    pub id: String,
    pub nombre: String,
}

fn describir(d: &cpal::Device) -> Option<Equipo> {
    Some(Equipo { id: d.id().ok()?.to_string(), nombre: d.description().ok()?.name().to_string() })
}

pub fn equipos(entradas: bool) -> Vec<Equipo> {
    let h = cpal::default_host();
    let lista: Vec<cpal::Device> = if entradas { h.input_devices().map(|d| d.collect()) } else { h.output_devices().map(|d| d.collect()) }.unwrap_or_default();
    lista.iter().filter_map(describir).filter(|e| cfg!(windows) || sirve_en_linux(&e.id)).collect()
}

/// ALSA muestra cada tarjeta muchas veces. Sirve la variante `plughw`, que convierte formatos: muchas interfaces USB
/// de 24 bits, como la GP-150, usan uno que no se puede abrir directamente.
fn sirve_en_linux(id: &str) -> bool {
    let pcm = id.split_once(':').map_or(id, |x| x.1);
    let numerada = |t: &str| t.starts_with(|c: char| c.is_ascii_digit());
    ["pipewire", "pulse", "jack"].contains(&pcm) || pcm.strip_prefix("plughw:CARD=").is_some_and(|t| !numerada(t))
}

/// Los errores más comunes, dichos de forma que se puedan resolver.
fn explicar(e: impl std::fmt::Display) -> String {
    let t = e.to_string();
    let bajo = t.to_lowercase();
    if bajo.contains("busy") || bajo.contains("in use") || bajo.contains("another") { "Otro programa está usando este equipo. Ciérralo, o desconéctalo de él, y pulsa Actualizar.".into() } else { t }
}

/// PipeWire recorta los canales de un programa a los del primer equipo donde lo conecta: con unos audífonos, los
/// cuatro que usa la pedalera quedarían en dos. Con esto los conserva. Solo se pide al abrirse por PipeWire, porque
/// en lo demás sí conviene que adapte los canales al equipo.
#[cfg(target_os = "linux")]
fn conservar_canales(si: bool) {
    use std::sync::atomic::AtomicBool;
    const VARIABLE: &str = "PIPEWIRE_PROPS";
    static PUESTA: AtomicBool = AtomicBool::new(false);
    // Lo que haya configurado la persona se respeta.
    if PUESTA.load(Relaxed) == si || (si && std::env::var_os(VARIABLE).is_some()) {
        return;
    }
    PUESTA.store(si, Relaxed);
    // Se cambia desde el hilo de la interfaz y justo antes de abrir el equipo, que es cuando PipeWire la lee.
    unsafe {
        if si { std::env::set_var(VARIABLE, "{ stream.dont-remix = true }") } else { std::env::remove_var(VARIABLE) }
    }
}

/// Busca un equipo por su identificador; sin él, el predeterminado del sistema.
pub fn buscar(entrada: bool, id: Option<&str>) -> Result<cpal::Device, String> {
    #[cfg(target_os = "linux")]
    conservar_canales(id == Some(PIPEWIRE));
    let h = cpal::default_host();
    match id {
        Some(id) => id.parse().ok().and_then(|id| h.device_by_id(&id)).ok_or_else(|| "El equipo de audio elegido no está conectado".into()),
        None if entrada => h.default_input_device().ok_or_else(|| "No hay entrada de audio".into()),
        None => h.default_output_device().ok_or_else(|| "No hay salida de audio".into()),
    }
}

/// El equipo de PipeWire en ALSA. Abierto por ahí, el programa aparece en el mapa con los canales que pida.
pub const PIPEWIRE: &str = "alsa:pipewire";

/// La configuración del sistema, salvo en la pedalera: ahí se pide la que tenga más canales, porque la seca y la
/// reamplificación van en los que un programa corriente no usa.
pub fn configurar(d: &cpal::Device, entrada: bool) -> Result<cpal::SupportedStreamConfig, String> {
    let normal = if entrada { d.default_input_config() } else { d.default_output_config() }.map_err(explicar)?;
    if !describir(d).is_some_and(|e| e.id == PIPEWIRE || crate::pedalera::es_gp150(&e.nombre)) {
        return Ok(normal);
    }
    let todas: Vec<cpal::SupportedStreamConfigRange> = if entrada { d.supported_input_configs().map(|c| c.collect()) } else { d.supported_output_configs().map(|c| c.collect()) }.unwrap_or_default();
    // `plughw` acepta cualquier cantidad; más de los que hay los mezclaría.
    let hay = if entrada { 6 } else { 4 };
    let formatos = [SampleFormat::F32, SampleFormat::I32, SampleFormat::I24, SampleFormat::I16];
    let mejor = todas
        .into_iter()
        .filter(|c| c.channels() > normal.channels() && c.channels() <= hay)
        .filter_map(|c| Some((formatos.iter().position(|f| *f == c.sample_format())?, c.try_with_sample_rate(48_000)?)))
        .min_by_key(|(f, c)| (std::cmp::Reverse(c.channels()), *f));
    Ok(mejor.map_or(normal, |m| m.1))
}

impl Entrada {
    pub fn abrir(id: Option<&str>) -> Result<Self, String> {
        let d = buscar(true, id)?;
        let config = configurar(&d, true)?;
        let r = Arc::new(Receptor::nuevo(config.channels() as usize, config.sample_rate() as f32));
        let formato = config.sample_format();
        // Al grabar el atraso se descuenta: conviene un bloque holgado, para no perder sonido.
        let tamano = bloque(&config, 2048);
        let config = cpal::StreamConfig { buffer_size: tamano, ..config.into() };
        let flujo = match formato {
            SampleFormat::F32 => crear::<f32>(&d, config, r.clone()),
            SampleFormat::I16 => crear::<i16>(&d, config, r.clone()),
            SampleFormat::I24 => crear::<cpal::I24>(&d, config, r.clone()),
            SampleFormat::I32 => crear::<i32>(&d, config, r.clone()),
            SampleFormat::U16 => crear::<u16>(&d, config, r.clone()),
            f => Err(format!("Formato de audio no admitido: {f}")),
        }?;
        flujo.play().map_err(|e| e.to_string())?;
        let e = describir(&d).unwrap_or(Equipo { id: String::new(), nombre: "Entrada predeterminada".into() });
        let seis = r.canales >= 6 && (e.id == PIPEWIRE || crate::pedalera::es_gp150(&e.nombre));
        Ok(Entrada { _flujo: Some(flujo), _vive: Arc::new(()), equipo: e.nombre, seis, r })
    }

    /// Una GP-150 de mentira para el robot: 1-2 la guitarra seca, 3-4 con efectos y 5-6 el computador.
    pub fn simulada() -> Self {
        let r = Arc::new(Receptor::nuevo(6, 48_000.0));
        let vive = Arc::new(());
        let (debil, rec) = (Arc::downgrade(&vive), r.clone());
        std::thread::spawn(move || {
            let mut n = 0usize;
            let inicio = reloj();
            while debil.strong_count() > 0 {
                let cuando = inicio + (n as f64 / 48_000.0 * 1e9) as u64;
                let b: Vec<f32> = (n..n + 480)
                    .flat_map(|i| {
                        let t = i as f32 / 48_000.0;
                        let seca = (t * 220.0 * std::f32::consts::TAU).sin() * 0.4 * (-(t % 0.5) * 6.0).exp();
                        let con = (seca * 8.0).tanh() * 0.5;
                        [seca, seca, con, con, 0.0, 0.0]
                    })
                    .collect();
                rec.bloque(b.iter().copied(), 480, cuando);
                n += 480;
                let toca = inicio + (n as f64 / 48_000.0 * 1e9) as u64;
                std::thread::sleep(Duration::from_nanos(toca.saturating_sub(reloj())));
            }
        });
        Entrada { _flujo: None, _vive: vive, equipo: "Valeton GP-150 (simulada)".into(), seis: true, r }
    }

    pub fn canales(&self) -> usize {
        self.r.canales
    }

    pub fn fs(&self) -> f32 {
        self.r.fs
    }

    /// El pico de un canal desde la última vez que se preguntó.
    pub fn pico(&self, c: usize) -> f32 {
        self.r.picos.get(c).map_or(0.0, |p| f32::from_bits(p.swap(0, Relaxed)))
    }

    pub fn empezar(&self, pares: &[Par]) {
        let n = self.r.canales;
        let pares: Vec<Par> = pares.iter().map(|p| (p.0.min(n - 1), p.1.min(n - 1))).collect();
        *self.r.toma.lock().unwrap() = Some(Toma { datos: vec![Vec::with_capacity(self.r.fs as usize * 30); pares.len()], pares, cero: 0 });
    }

    pub fn segundos(&self) -> f32 {
        self.r.toma.lock().unwrap().as_ref().map_or(0.0, |t| t.datos[0].len() as f32 / self.r.fs)
    }

    /// Termina la toma. Lo que devuelve empieza justo cuando sonó la canción: `inicio` es ese momento, y
    /// `ajuste` son los milisegundos que la persona quiere adelantarla.
    pub fn terminar(&self, inicio: u64, ajuste: f32) -> Option<Vec<Vec<[f32; 2]>>> {
        let t = self.r.toma.lock().unwrap().take()?;
        if t.cero == 0 || inicio == 0 {
            return None;
        }
        let sobra = ((inicio as f64 - t.cero as f64) / 1e9 + ajuste as f64 / 1000.0) * self.r.fs as f64;
        Some(t.datos.into_iter().map(|d| alinear(d, sobra.round() as i64)).collect())
    }
}

impl Receptor {
    fn nuevo(canales: usize, fs: f32) -> Self {
        Receptor { canales, fs, picos: (0..canales).map(|_| AtomicU32::new(0)).collect(), toma: Mutex::new(None) }
    }
}

/// Quita `sobra` muestras del principio, o agrega silencio si es negativo.
pub fn alinear(mut d: Vec<[f32; 2]>, sobra: i64) -> Vec<[f32; 2]> {
    if sobra >= 0 {
        d.drain(..(sobra as usize).min(d.len()));
    } else {
        d.splice(0..0, std::iter::repeat_n([0.0; 2], sobra.unsigned_abs() as usize));
    }
    d
}

fn crear<T: SizedSample + Send + 'static>(d: &cpal::Device, config: cpal::StreamConfig, r: Arc<Receptor>) -> Result<cpal::Stream, String>
where
    f32: FromSample<T>,
{
    d.build_input_stream(
        config,
        move |datos: &[T], info: &cpal::InputCallbackInfo| {
            let t = info.timestamp();
            let atraso = t.callback.saturating_duration_since(t.capture).min(Duration::from_secs(1));
            let cuando = reloj().saturating_sub(atraso.as_nanos() as u64);
            let limpio = |v: f32| if v.is_finite() { v } else { 0.0 };
            r.bloque(datos.iter().map(|v| limpio(f32::from_sample(*v))), datos.len() / r.canales, cuando);
        },
        |e| eprintln!("Entrada de audio: {e}"),
        LIMITE,
    )
    .map_err(explicar)
}

/// Lo que se puede grabar de un equipo, con el nombre de cada opción.
pub fn fuentes(seis: bool, canales: usize) -> Vec<(Par, String)> {
    if seis {
        return vec![
            ((2, 3), "Guitarra con efectos (3-4)".into()),
            ((0, 1), "Guitarra según REC Mode (1-2)".into()),
            ((4, 5), "Lo que suena en el computador (5-6)".into()),
        ];
    }
    let pares = (0..canales / 2).map(|i| ((i * 2, i * 2 + 1), if canales == 2 { "Estéreo".into() } else { format!("Canales {}-{}", i * 2 + 1, i * 2 + 2) }));
    let solos = (0..canales).map(|i| ((i, i), if canales == 1 { "Mono".into() } else { format!("Solo el canal {}", i + 1) }));
    pares.chain(solos).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_toma_empieza_con_la_cancion() {
        let r = Arc::new(Receptor::nuevo(6, 48_000.0));
        let e = Entrada { _flujo: None, _vive: Arc::new(()), equipo: "GP-150".into(), seis: true, r: r.clone() };
        e.empezar(&[(2, 3), (0, 1)]);
        // Cada muestra lleva escrito su canal y su número; los avisos llegan con hasta 4 ms de retraso.
        let cero = 5_000_000_000u64;
        for b in 0..200usize {
            let datos: Vec<f32> = (b * 480..(b + 1) * 480).flat_map(|i| (0..6).map(move |c| c as f32 * 1e6 + i as f32)).collect();
            let tarde = if b == 3 { 0 } else { 1_000_000 + (b as u64 % 4) * 1_000_000 };
            r.bloque(datos.iter().copied(), 480, cero + b as u64 * 10_000_000 + tarde);
        }
        assert!(e.pico(3) > 3e6 && e.pico(3) == 0.0);
        assert!((e.segundos() - 2.0).abs() < 1e-6);
        // La canción sonó 0,5 s después de la primera muestra.
        let t = e.terminar(cero + 500_000_000, 0.0).unwrap();
        assert_eq!((t[0].len(), t[0][0], t[1][0]), (72_000, [2_024_000.0, 3_024_000.0], [24_000.0, 1_024_000.0]));
        assert!(e.terminar(1, 0.0).is_none(), "ya no hay toma");
    }

    #[test]
    fn el_ajuste_a_mano_adelanta_o_atrasa() {
        let d: Vec<[f32; 2]> = (0..10).map(|i| [i as f32; 2]).collect();
        assert_eq!(alinear(d.clone(), 3)[0], [3.0; 2]);
        let a = alinear(d.clone(), -2);
        assert_eq!((a.len(), a[1], a[2], a[3]), (12, [0.0; 2], [0.0; 2], [1.0; 2]));
        assert!(alinear(d, 50).is_empty());
    }

    #[test]
    fn se_ofrecen_las_senales_de_cada_equipo() {
        let f = fuentes(true, 6);
        assert_eq!(f.iter().map(|x| x.0).collect::<Vec<_>>(), [(2, 3), (0, 1), (4, 5)]);
        // En modo Legacy la pedalera solo muestra dos canales.
        assert_eq!(fuentes(false, 2)[0], ((0, 1), "Estéreo".into()));
        assert_eq!(fuentes(false, 1), [((0, 0), "Mono".into())]);
        assert_eq!(fuentes(false, 4).len(), 6);
    }

    /// Solo mira qué hay conectado, sin abrir nada: `cargo test --release conectados -- --ignored --nocapture`.
    #[test]
    #[ignore = "muestra los equipos de este computador"]
    fn equipos_conectados() {
        for entrada in [false, true] {
            for e in equipos(entrada) {
                let d = buscar(entrada, Some(&e.id)).unwrap();
                let c = configurar(&d, entrada).map(|c| format!("{} canales, {} Hz, {}", c.channels(), c.sample_rate(), c.sample_format()));
                println!("{} {}: {c:?}", if entrada { "entrada" } else { "salida " }, e.nombre);
            }
        }
        println!("MIDI: {:?}", crate::pedalera::puertos());
    }

    #[test]
    fn en_linux_cada_tarjeta_sale_una_vez() {
        let todas = [
            "alsa:default", "alsa:pipewire", "alsa:sysdefault:CARD=GP150", "alsa:front:CARD=GP150,DEV=0", "alsa:dsnoop:CARD=GP150,DEV=0", "alsa:hw:CARD=GP150,DEV=0", "alsa:plughw:CARD=GP150,DEV=0",
            "alsa:hw:CARD=2,DEV=0", "alsa:plughw:CARD=2,DEV=0",
        ];
        assert_eq!(todas.into_iter().filter(|t| sirve_en_linux(t)).collect::<Vec<_>>(), ["alsa:pipewire", "alsa:plughw:CARD=GP150,DEV=0"]);
        assert!(explicar("Device or resource BUSY").contains("Otro programa"));
    }

    #[test]
    fn la_simulada_entrega_seis_canales() {
        let e = Entrada::simulada();
        e.empezar(&[(2, 3)]);
        let inicio = reloj() + 100_000_000;
        std::thread::sleep(Duration::from_millis(400));
        let t = e.terminar(inicio, 0.0).unwrap();
        assert!((9_000..=16_000).contains(&t[0].len()), "{}", t[0].len());
        assert!(t[0].iter().any(|s| s[0].abs() > 0.05));
    }
}
