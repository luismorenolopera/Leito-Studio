//! El mapa de conexiones del sistema: qué equipos y programas hay, y qué sale de uno y entra en otro.
//!
//! En Linux el audio se lee con `pw-dump` y se cambia con `pw-link`, que vienen con PipeWire; el MIDI, con el
//! secuenciador de ALSA. Windows no tiene un mapa así.

use crate::pedalera::es_gp150;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clase {
    Audio,
    Midi,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Puerto {
    /// Único mientras exista.
    pub id: String,
    /// El mismo la próxima vez que aparezca.
    pub clave: String,
    pub nombre: String,
}

/// Un equipo o programa, solo con lo que saca o solo con lo que recibe.
#[derive(Clone, Debug, PartialEq)]
pub struct Nodo {
    pub id: String,
    pub clave: String,
    pub nombre: String,
    pub clase: Clase,
    pub sale: bool,
    /// Es de este programa.
    pub propio: bool,
    /// Copias y escuchas que casi nunca interesan.
    pub secundario: bool,
    pub puertos: Vec<Puerto>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Enlace {
    pub id: u32,
    pub de: String,
    pub a: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mapa {
    pub nodos: Vec<Nodo>,
    pub enlaces: Vec<Enlace>,
    /// Por qué falta una parte.
    pub falta: Option<String>,
}

impl Mapa {
    pub fn puerto(&self, id: &str) -> Option<(&Nodo, &Puerto)> {
        self.nodos.iter().find_map(|n| Some((n, n.puertos.iter().find(|p| p.id == id)?)))
    }

    fn por_clave(&self, clave: &str) -> Option<&str> {
        self.nodos.iter().flat_map(|n| &n.puertos).find(|p| p.clave == clave).map(|p| p.id.as_str())
    }

    /// Ordena los dos extremos como salida y entrada, si se pueden unir.
    pub fn pareja(&self, x: &str, y: &str) -> Option<(String, String)> {
        let (a, b) = (self.puerto(x)?.0, self.puerto(y)?.0);
        if a.clase != b.clase || a.sale == b.sale {
            return None;
        }
        Some(if a.sale { (x.into(), y.into()) } else { (y.into(), x.into()) })
    }

    /// Las conexiones de audio de este programa, para guardarlas en el proyecto.
    pub fn propias(&self) -> Vec<(String, String)> {
        self.enlaces
            .iter()
            .filter_map(|e| {
                let ((n, p), (m, q)) = (self.puerto(&e.de)?, self.puerto(&e.a)?);
                (n.clase == Clase::Audio && (n.propio || m.propio)).then(|| (p.clave.clone(), q.clave.clone()))
            })
            .collect()
    }

    /// Cómo cablear la pedalera entera: la mezcla y la guitarra seca hacia ella, y sus seis canales hacia acá.
    pub fn para_gp150(&self) -> Result<Vec<(String, String)>, String> {
        let lado = |sale: bool| self.nodos.iter().find(|n| n.clase == Clase::Audio && n.sale == sale && !n.secundario && !n.propio && es_gp150(&n.nombre));
        let (Some(entrega), Some(recibe)) = (lado(true), lado(false)) else { return Err("No encuentro la GP-150. Revisa que esté conectada y prendida.".into()) };
        if entrega.puertos.len() < 6 || recibe.puertos.len() < 4 {
            return Err("La GP-150 no muestra todos sus canales. Ponla en USB Mode: Normal y, en la configuración de sonido de Linux, elige su perfil «Pro Audio».".into());
        }
        let v = recibe.puertos[..4].iter().enumerate().map(|(i, p)| (propio(true, i), p.clave.clone()));
        Ok(v.chain(entrega.puertos[..6].iter().enumerate().map(|(i, p)| (p.clave.clone(), propio(false, i)))).collect())
    }
}

/// La clave de un canal de este programa.
fn propio(sale: bool, i: usize) -> String {
    format!("leito|{}|{i}", if sale { "sale" } else { "entra" })
}

/// Los canales de la pedalera, por lo que llevan según su manual.
fn nombre_gp150(sale: bool, i: usize) -> Option<String> {
    let que = match (sale, i / 2) {
        (true, 0) => "según REC Mode",
        (true, 1) => "con efectos",
        (true, 2) => "computador",
        (false, 0) => "mezcla",
        (false, 1) => "reamplificar",
        _ => return None,
    };
    Some(format!("{} · {que}", i + 1))
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
/// Entiende lo que imprime `pw-dump`. `pid` es el de este programa.
pub fn leer_pipewire(texto: &str, pid: u32) -> Result<Mapa, String> {
    let v: Vec<Value> = serde_json::from_str(texto).map_err(|e| format!("No se entendió a PipeWire: {e}"))?;
    let num = |v: &Value| v.as_u64().or_else(|| v.as_str()?.parse().ok()).map(|n| n as u32);
    let de_tipo = |t: &'static str| v.iter().filter(move |o| o["type"].as_str().is_some_and(|x| x.ends_with(t)));
    let nuestros: Vec<u32> = de_tipo(":Client")
        .filter(|c| ["application.process.id", "pipewire.sec.pid"].iter().any(|k| num(&c["info"]["props"][*k]) == Some(pid)))
        .filter_map(|c| num(&c["id"]))
        .collect();
    let mut puertos: HashMap<u32, Vec<(u32, u32, &Value)>> = HashMap::new();
    for p in de_tipo(":Port") {
        let q = &p["info"]["props"];
        if let (Some(n), Some(id)) = (num(&q["node.id"]), num(&p["id"])) {
            puertos.entry(n).or_default().push((num(&q["port.id"]).unwrap_or(id), id, p));
        }
    }
    let mut m = Mapa::default();
    let mut repetidos: HashMap<String, u32> = HashMap::new();
    for n in de_tipo(":Node") {
        let q = &n["info"]["props"];
        let Some(id) = num(&n["id"]) else { continue };
        let interno = q["node.name"].as_str().unwrap_or("?");
        let nombre = ["node.description", "application.name", "node.nick", "node.name"].iter().find_map(|k| q[*k].as_str()).unwrap_or("?");
        let propio_ = num(&q["client.id"]).is_some_and(|c| nuestros.contains(&c)) || num(&q["application.process.id"]) == Some(pid);
        let es_fuente = q["media.class"].as_str().is_some_and(|c| c.contains("Source"));
        let mut suyos = puertos.remove(&id).unwrap_or_default();
        suyos.sort_by_key(|p| p.0);
        // Un equipo de salida trae también copias de lo que suena, para grabarlas.
        for (sale, escucha) in [(true, false), (true, true), (false, false)] {
            let mut lista = vec![];
            let mut clase = Clase::Audio;
            for (_, pid, p) in &suyos {
                let q = &p["info"]["props"];
                let tecnico = q["port.name"].as_str().unwrap_or("?");
                // Los micrófonos virtuales también traen la marca de escucha en lo que entregan; el nombre los distingue.
                let marcado = q["port.monitor"].as_bool().or_else(|| q["port.monitor"].as_str().map(|s| s == "true")).unwrap_or(false);
                let es_escucha = marcado && tecnico.starts_with("monitor");
                if (p["info"]["direction"].as_str() == Some("output")) != sale || es_escucha != escucha {
                    continue;
                }
                let formato = q["format.dsp"].as_str().unwrap_or("");
                if formato.contains("midi") || formato.contains("UMP") {
                    clase = Clase::Midi;
                } else if !formato.contains("audio") {
                    continue;
                }
                let i = lista.len();
                let (clave, nombre) = if propio_ {
                    let que = match (sale, i / 2) {
                        (true, 0) => "mezcla",
                        (true, _) => "guitarra seca",
                        (false, _) => "grabar",
                    };
                    (propio(sale, i), format!("{} · {que}", i + 1))
                } else {
                    let corto = tecnico.rsplit_once('_').map_or(tecnico, |x| x.1);
                    let corto = match corto {
                        "FL" => "Izquierda",
                        "FR" => "Derecha",
                        "MONO" => "Mono",
                        _ => tecnico,
                    };
                    let g = if es_gp150(nombre) && !escucha { nombre_gp150(sale, i) } else { None };
                    (format!("pw|{interno}|{tecnico}"), g.unwrap_or(corto.into()))
                };
                lista.push(Puerto { id: format!("pw:{pid}"), clave, nombre });
            }
            // La escucha de lo que este programa graba no es una salida suya.
            if lista.is_empty() || (propio_ && escucha) {
                continue;
            }
            let lado = if escucha { "escucha" } else if sale { "sale" } else { "entra" };
            let base = format!("pw|{interno}|{lado}");
            let vez = repetidos.entry(base.clone()).or_default();
            *vez += 1;
            let nombre = match (propio_, sale) {
                (true, true) => "Leito Studio · salida".into(),
                (true, false) => "Leito Studio · entrada".into(),
                _ if escucha => format!("{nombre} (escucha)"),
                _ => nombre.to_string(),
            };
            m.nodos.push(Nodo { id: format!("pw:{id}/{lado}"), clave: format!("{base}|{vez}"), nombre, clase, sale, propio: propio_, secundario: escucha || clase == Clase::Midi || (es_fuente && !sale), puertos: lista });
        }
    }
    for l in de_tipo(":Link") {
        let (i, q) = (&l["info"], &l["info"]["props"]);
        let uno = |a: &str, b: &str| num(&i[a]).or_else(|| num(&q[b]));
        if let (Some(id), Some(de), Some(a)) = (num(&l["id"]), uno("output-port-id", "link.output.port"), uno("input-port-id", "link.input.port")) {
            let e = Enlace { id, de: format!("pw:{de}"), a: format!("pw:{a}") };
            // Los de video y los de puertos que no se muestran sobran.
            if m.puerto(&e.de).is_some() && m.puerto(&e.a).is_some() {
                m.enlaces.push(e);
            }
        }
    }
    Ok(m)
}

/// Lo que hay que hacer para que las conexiones guardadas queden puestas.
#[derive(Default)]
pub struct Vigia {
    pub deseadas: Vec<(String, String)>,
    /// Cuándo se empezó a arreglar cada nodo nuestro.
    vistos: HashMap<String, Instant>,
}

/// El sistema conecta por su cuenta cada programa que aparece, y puede hacerlo después que nosotros. Se insiste
/// este rato; luego manda lo que haga la persona.
const INSISTIR: Duration = Duration::from_secs(4);

impl Vigia {
    pub fn poner(&mut self, d: Vec<(String, String)>) {
        if self.deseadas != d {
            self.deseadas = d;
            self.vistos.clear();
        }
    }

    /// (uniones que faltan, enlaces que sobran)
    pub fn arreglar(&mut self, m: &Mapa) -> (Vec<(String, String)>, Vec<Enlace>) {
        self.vistos.retain(|id, _| m.nodos.iter().any(|n| n.id == *id));
        let quiere: Vec<(String, String)> = self.deseadas.iter().filter_map(|(a, b)| Some((m.por_clave(a)?.to_string(), m.por_clave(b)?.to_string()))).collect();
        let (mut unir, mut soltar) = (vec![], vec![]);
        for n in m.nodos.iter().filter(|n| n.propio && n.clase == Clase::Audio) {
            let toca = |a: &str, b: &str| n.puertos.iter().any(|p| p.id == a || p.id == b);
            let suyas: Vec<_> = quiere.iter().filter(|(a, b)| toca(a, b)).collect();
            // Si lo guardado no está conectado hoy, se deja lo que puso el sistema.
            if suyas.is_empty() || self.vistos.entry(n.id.clone()).or_insert_with(Instant::now).elapsed() > INSISTIR {
                continue;
            }
            unir.extend(suyas.iter().filter(|(a, b)| !m.enlaces.iter().any(|e| e.de == *a && e.a == *b)).map(|x| (*x).clone()));
            soltar.extend(m.enlaces.iter().filter(|e| toca(&e.de, &e.a) && !quiere.iter().any(|(a, b)| e.de == *a && e.a == *b)).cloned());
        }
        (unir, soltar)
    }
}

pub trait Sistema: Send {
    fn leer(&mut self) -> Mapa;
    fn unir(&mut self, de: &str, a: &str) -> Result<(), String>;
    fn soltar(&mut self, e: &Enlace) -> Result<(), String>;
}

enum Pedido {
    Unir(String, String),
    Soltar(Enlace),
    Vigilar(bool),
    Deseadas(Vec<(String, String)>),
}

/// Lee y cambia el mapa en su propio hilo: preguntarle a PipeWire toma varias centésimas.
pub struct Servicio {
    pide: mpsc::Sender<Pedido>,
    pub mapa: Arc<Mutex<Mapa>>,
    pub errores: mpsc::Receiver<String>,
}

impl Servicio {
    pub fn nuevo(mut s: Box<dyn Sistema>) -> Self {
        let (pide, recibe) = mpsc::channel();
        let (avisa, errores) = mpsc::channel();
        let mapa = Arc::new(Mutex::new(Mapa::default()));
        let sale = mapa.clone();
        std::thread::spawn(move || {
            let mut v = Vigia::default();
            let mut mirando = false;
            loop {
                let espera = if mirando { Duration::from_millis(800) } else if v.deseadas.is_empty() { Duration::from_secs(3600) } else { Duration::from_millis(1500) };
                let r = match recibe.recv_timeout(espera) {
                    Ok(Pedido::Unir(a, b)) => s.unir(&a, &b),
                    Ok(Pedido::Soltar(e)) => s.soltar(&e),
                    Ok(Pedido::Vigilar(m)) => {
                        mirando = m;
                        Ok(())
                    }
                    Ok(Pedido::Deseadas(d)) => {
                        v.poner(d);
                        Ok(())
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => Ok(()),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                };
                if let Err(e) = r {
                    let _ = avisa.send(e);
                }
                if !mirando && v.deseadas.is_empty() {
                    continue;
                }
                let mut m = s.leer();
                let (unir, soltar) = v.arreglar(&m);
                if !unir.is_empty() || !soltar.is_empty() {
                    // Si falla, se vuelve a intentar en la próxima vuelta.
                    unir.iter().for_each(|(a, b)| drop(s.unir(a, b)));
                    soltar.iter().for_each(|e| drop(s.soltar(e)));
                    m = s.leer();
                }
                *sale.lock().unwrap() = m;
            }
        });
        Servicio { pide, mapa, errores }
    }

    /// El del sistema, si lo hay.
    pub fn del_sistema() -> Option<Self> {
        #[cfg(target_os = "linux")]
        return Some(Self::nuevo(Box::new(linux::Linux::default())));
        #[cfg(not(target_os = "linux"))]
        None
    }

    pub fn unir(&self, de: String, a: String) {
        let _ = self.pide.send(Pedido::Unir(de, a));
    }
    pub fn soltar(&self, e: Enlace) {
        let _ = self.pide.send(Pedido::Soltar(e));
    }
    pub fn vigilar(&self, si: bool) {
        let _ = self.pide.send(Pedido::Vigilar(si));
    }
    pub fn deseadas(&self, d: Vec<(String, String)>) {
        let _ = self.pide.send(Pedido::Deseadas(d));
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use alsa::seq::{Addr, ClientIter, PortCap, PortIter, PortSubscribe, PortSubscribeIter, QuerySubsType, Seq};
    use std::process::{Command, Stdio};

    #[derive(Default)]
    pub struct Linux {
        seq: Option<Seq>,
        /// ALSA escribe un error en la terminal cada vez que se intenta: con una basta.
        intentado: bool,
    }

    // Solo lo usa el hilo del servicio.
    unsafe impl Send for Linux {}

    fn correr(programa: &str, args: &[&str]) -> Result<String, String> {
        // En español los mensajes de error cambian de texto; así siempre son iguales.
        let r = Command::new(programa).args(args).env("LC_ALL", "C").stdin(Stdio::null()).output().map_err(|_| format!("Falta {programa}. Instala las herramientas de PipeWire: en Debian y Ubuntu, el paquete pipewire-bin."))?;
        if r.status.success() { Ok(String::from_utf8_lossy(&r.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&r.stderr).trim().to_string()) }
    }

    fn direccion(id: &str) -> Option<Addr> {
        let (c, p) = id.strip_prefix("midi:")?.trim_end_matches(['s', 'e']).split_once(':')?;
        Some(Addr { client: c.parse().ok()?, port: p.parse().ok()? })
    }

    impl Linux {
        fn midi(&mut self, m: &mut Mapa) -> Option<()> {
            if self.seq.is_none() && !self.intentado {
                self.intentado = true;
                self.seq = Seq::open(None, None, true).ok();
            }
            let seq = self.seq.as_ref()?;
            let yo = seq.client_id().ok()?;
            let mut repetidos: HashMap<String, u32> = HashMap::new();
            for c in ClientIter::new(seq).filter(|c| c.get_client() != 0 && c.get_client() != yo) {
                let nombre = c.get_name().unwrap_or("?").to_string();
                // PipeWire repite aquí los puertos de los demás.
                if nombre.starts_with("PipeWire") {
                    continue;
                }
                let nuestro = nombre == "Leito Studio";
                for (sale, permiso, letra) in [(true, PortCap::READ | PortCap::SUBS_READ, 's'), (false, PortCap::WRITE | PortCap::SUBS_WRITE, 'e')] {
                    let puertos: Vec<Puerto> = PortIter::new(seq, c.get_client())
                        .filter(|p| p.get_capability().contains(permiso) && !p.get_capability().contains(PortCap::NO_EXPORT))
                        .map(|p| {
                            let n = p.get_name().unwrap_or("?").to_string();
                            Puerto { id: format!("midi:{}:{}{letra}", c.get_client(), p.get_port()), clave: format!("midi|{nombre}|{n}"), nombre: n }
                        })
                        .collect();
                    if puertos.is_empty() {
                        continue;
                    }
                    if sale {
                        for p in PortIter::new(seq, c.get_client()) {
                            for s in PortSubscribeIter::new(seq, p.addr(), QuerySubsType::READ) {
                                let (a, b) = (s.get_sender(), s.get_dest());
                                m.enlaces.push(Enlace { id: 0, de: format!("midi:{}:{}s", a.client, a.port), a: format!("midi:{}:{}e", b.client, b.port) });
                            }
                        }
                    }
                    let base = format!("midi|{nombre}|{sale}");
                    let vez = repetidos.entry(base.clone()).or_default();
                    *vez += 1;
                    m.nodos.push(Nodo {
                        id: format!("midi:{}{letra}", c.get_client()),
                        clave: format!("{base}|{vez}"),
                        secundario: nombre == "Midi Through",
                        nombre: if nuestro { "Leito Studio · MIDI".into() } else { nombre.clone() },
                        clase: Clase::Midi,
                        sale,
                        propio: nuestro,
                        puertos,
                    });
                }
            }
            Some(())
        }
    }

    impl Sistema for Linux {
        fn leer(&mut self) -> Mapa {
            let mut m = correr("pw-dump", &[]).and_then(|t| leer_pipewire(&t, std::process::id())).unwrap_or_else(|e| Mapa { falta: Some(if e.is_empty() { "PipeWire no responde".into() } else { e }), ..Default::default() });
            self.midi(&mut m);
            m
        }

        fn unir(&mut self, de: &str, a: &str) -> Result<(), String> {
            if let (Some(x), Some(y)) = (de.strip_prefix("pw:"), a.strip_prefix("pw:")) {
                return match correr("pw-link", &[x, y]) {
                    Err(e) if e.contains("File exists") => Ok(()),
                    r => r.map(drop).map_err(|e| format!("No se pudo conectar: {e}")),
                };
            }
            let (Some(x), Some(y), Some(seq)) = (direccion(de), direccion(a), &self.seq) else { return Err("Esos puertos no se pueden conectar".into()) };
            let s = PortSubscribe::empty().map_err(|e| e.to_string())?;
            s.set_sender(x);
            s.set_dest(y);
            seq.subscribe_port(&s).map_err(|e| format!("No se pudo conectar: {e}"))
        }

        fn soltar(&mut self, e: &Enlace) -> Result<(), String> {
            if e.id != 0 {
                return correr("pw-link", &["-d", &e.id.to_string()]).map(drop).map_err(|e| format!("No se pudo desconectar: {e}"));
            }
            let (Some(x), Some(y), Some(seq)) = (direccion(&e.de), direccion(&e.a), &self.seq) else { return Ok(()) };
            seq.unsubscribe_port(x, y).map_err(|e| format!("No se pudo desconectar: {e}"))
        }
    }

    /// Necesita PipeWire andando y algo que se llame GP-150: `cargo test --release pipewire_de_verdad -- --ignored`.
    #[test]
    #[ignore = "necesita PipeWire con una GP-150, de verdad o simulada"]
    fn pipewire_de_verdad() {
        let mut l = Linux::default();
        let m = l.leer();
        assert_eq!(m.falta, None);
        for n in &m.nodos {
            println!("{} [{}] {:?} sale {}: {:?}", n.nombre, n.clave, n.clase, n.sale, n.puertos.iter().map(|p| &p.nombre).collect::<Vec<_>>());
        }
        assert_eq!(m.para_gp150().unwrap().len(), 10);
        let lado = |s: bool| m.nodos.iter().find(|n| n.sale == s && !n.secundario && es_gp150(&n.nombre)).unwrap().puertos[2].id.clone();
        let (de, a) = (lado(true), lado(false));
        let hay = |m: Mapa| m.enlaces.into_iter().find(|e| e.de == de && e.a == a);
        assert!(hay(l.leer()).is_none());
        l.unir(&de, &a).unwrap();
        l.unir(&de, &a).expect("unir lo ya unido no es un error");
        let e = hay(l.leer()).expect("no quedó conectado");
        l.soltar(&e).unwrap();
        assert!(hay(l.leer()).is_none(), "no se soltó");
        assert!(l.unir("pw:999999", &a).is_err());
    }
}

/// Un mapa de mentira, parecido al de un estudio casero con la GP-150. Lo usan el robot y las pruebas.
pub struct Simulado(pub Mapa);

impl Simulado {
    pub fn nuevo() -> Self {
        let mut m = Mapa::default();
        let mut n = 0;
        let mut poner = |clave: &str, nombre: &str, clase: Clase, sale: bool, propio_: bool, puertos: &[&str]| {
            n += 1;
            let g = es_gp150(nombre) && clase == Clase::Audio;
            let puertos = puertos
                .iter()
                .enumerate()
                .map(|(i, p)| Puerto {
                    id: format!("{}:{n}{i:02}", if clase == Clase::Audio { "pw" } else { "midi" }),
                    clave: if propio_ && clase == Clase::Audio { propio(sale, i) } else { format!("{clave}|{p}") },
                    nombre: if g { nombre_gp150(sale, i).unwrap() } else { p.to_string() },
                })
                .collect();
            m.nodos.push(Nodo { id: format!("n{n}"), clave: clave.into(), nombre: nombre.into(), clase, sale, propio: propio_, secundario: clave.contains("escucha"), puertos });
        };
        use Clase::*;
        let lr = ["Izquierda", "Derecha"];
        poner("navegador", "Navegador", Audio, true, false, &lr);
        poner("gp-entrega", "GP-150 Pro", Audio, true, false, &["AUX0", "AUX1", "AUX2", "AUX3", "AUX4", "AUX5"]);
        poner("gp-midi", "GP-150", Midi, true, false, &["GP-150 MIDI 1"]);
        poner("leito-sale", "Leito Studio · salida", Audio, true, true, &["1 · mezcla", "2 · mezcla", "3 · guitarra seca", "4 · guitarra seca"]);
        poner("leito-entra", "Leito Studio · entrada", Audio, false, true, &["1 · grabar", "2 · grabar", "3 · grabar", "4 · grabar", "5 · grabar", "6 · grabar"]);
        poner("leito-midi", "Leito Studio · MIDI", Midi, false, true, &["entrada"]);
        poner("audifonos", "Corsair HS65 Surround Estéreo", Audio, false, false, &lr);
        poner("gp-recibe", "GP-150 Pro", Audio, false, false, &["AUX0", "AUX1", "AUX2", "AUX3"]);
        poner("gp-midi-e", "GP-150", Midi, false, false, &["GP-150 MIDI 1"]);
        poner("escucha", "Corsair HS65 Surround Estéreo (escucha)", Audio, true, false, &lr);
        let mut s = Simulado(m);
        for (a, b) in [("navegador|Izquierda", "audifonos|Izquierda"), ("navegador|Derecha", "audifonos|Derecha"), ("leito|sale|0", "audifonos|Izquierda"), ("leito|sale|1", "audifonos|Derecha"), ("gp-midi|GP-150 MIDI 1", "leito-midi|entrada")] {
            let (a, b) = (s.0.por_clave(a).unwrap().to_string(), s.0.por_clave(b).unwrap().to_string());
            s.unir(&a, &b).unwrap();
        }
        s
    }
}

impl Sistema for Simulado {
    fn leer(&mut self) -> Mapa {
        self.0.clone()
    }
    fn unir(&mut self, de: &str, a: &str) -> Result<(), String> {
        let id = self.0.enlaces.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        if !self.0.enlaces.iter().any(|e| e.de == de && e.a == a) {
            self.0.enlaces.push(Enlace { id, de: de.into(), a: a.into() });
        }
        Ok(())
    }
    fn soltar(&mut self, e: &Enlace) -> Result<(), String> {
        self.0.enlaces.retain(|x| x.id != e.id);
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Recortado de un `pw-dump` como el de un Linux con la GP-150 en perfil Pro Audio.
    fn volcado() -> String {
        let puerto = |id: u32, nodo: u32, k: u32, nombre: &str, sale: bool, formato: &str, escucha: bool| {
            format!(r#"{{"id":{id},"type":"PipeWire:Interface:Port","info":{{"direction":"{}","props":{{"port.id":{k},"port.name":"{nombre}","node.id":{nodo},"format.dsp":"{formato}"{}}}}}}}"#, if sale { "output" } else { "input" }, if escucha { r#","port.monitor":true"# } else { "" })
        };
        const A: &str = "32 bit float mono audio";
        let mut v = vec![
            r#"{"id":0,"type":"PipeWire:Interface:Core","info":{"props":{}}}"#.to_string(),
            r#"{"id":31,"type":"PipeWire:Interface:Client","info":{"props":{"application.process.id":4321,"pipewire.sec.pid":4321}}}"#.into(),
            r#"{"id":32,"type":"PipeWire:Interface:Client","info":{"props":{"application.process.id":"99"}}}"#.into(),
            r#"{"id":50,"type":"PipeWire:Interface:Node","info":{"props":{"node.name":"alsa_input.usb-Valeton_GP-150-00.pro-input-0","node.description":"GP-150 Pro"}}}"#.into(),
            r#"{"id":51,"type":"PipeWire:Interface:Node","info":{"props":{"node.name":"alsa_output.usb-Valeton_GP-150-00.pro-output-0","node.description":"GP-150 Pro"}}}"#.into(),
            r#"{"id":60,"type":"PipeWire:Interface:Node","info":{"props":{"node.name":"alsa_playback.leito-studio","application.name":"PipeWire ALSA [leito-studio]","client.id":31}}}"#.into(),
            r#"{"id":62,"type":"PipeWire:Interface:Node","info":{"props":{"node.name":"alsa_capture.leito-studio","client.id":31}}}"#.into(),
            puerto(620, 62, 0, "input_FL", false, A, false),
            puerto(621, 62, 1, "monitor_FL", true, A, true),
            r#"{"id":61,"type":"PipeWire:Interface:Node","info":{"props":{"node.name":"Camara","client.id":32}}}"#.into(),
            r#"{"id":55,"type":"PipeWire:Interface:Node","info":{"props":{"node.name":"virtual","node.description":"GP-150 virtual","media.class":"Audio/Source/Virtual"}}}"#.into(),
            puerto(550, 55, 0, "input_MONO", false, A, false),
            puerto(551, 55, 1, "capture_MONO", true, A, true),
            r#"{"id":70,"type":"PipeWire:Interface:Node","info":null}"#.into(),
            puerto(700, 61, 0, "out_0", true, "32 bit float RGBA video", false),
        ];
        // En desorden: manda `port.id`.
        v.extend([5, 0, 1, 2, 3, 4].map(|i| puerto(100 + i, 50, i, &format!("capture_AUX{i}"), true, A, false)));
        v.extend((0..4).map(|i| puerto(200 + i, 51, i, &format!("playback_AUX{i}"), false, A, false)));
        v.extend((0..4).map(|i| puerto(210 + i, 51, i, &format!("monitor_AUX{i}"), true, A, true)));
        v.extend(["FL", "FR"].iter().zip(0..).map(|(c, i)| puerto(300 + i, 60, i, &format!("output_{c}"), true, A, false)));
        v.push(r#"{"id":400,"type":"PipeWire:Interface:Link","info":{"output-node-id":60,"output-port-id":300,"input-node-id":51,"input-port-id":200,"props":{}}}"#.into());
        v.push(r#"{"id":401,"type":"PipeWire:Interface:Link","info":{"output-port-id":700,"input-port-id":999}}"#.into());
        format!("[{}]", v.join(","))
    }

    #[test]
    fn se_entiende_a_pipewire() {
        let m = leer_pipewire(&volcado(), 4321).unwrap();
        let n = |id: &str| m.nodos.iter().find(|n| n.id == id).unwrap();
        assert_eq!(m.nodos.len(), 7, "el video no cuenta");
        assert!(!n("pw:55/sale").secundario && n("pw:55/entra").secundario, "un micrófono virtual no es una escucha");
        let g = n("pw:50/sale");
        assert_eq!(g.puertos.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["pw:100", "pw:101", "pw:102", "pw:103", "pw:104", "pw:105"]);
        assert_eq!((g.puertos[0].nombre.as_str(), g.puertos[2].nombre.as_str(), g.puertos[5].nombre.as_str()), ("1 · según REC Mode", "3 · con efectos", "6 · computador"));
        assert_eq!(n("pw:51/entra").puertos[3].nombre, "4 · reamplificar");
        assert!(n("pw:51/escucha").secundario && !g.secundario && !g.propio);
        let yo = n("pw:60/sale");
        assert!(yo.propio && yo.nombre == "Leito Studio · salida" && yo.puertos[1].clave == "leito|sale|1");
        assert_eq!(n("pw:62/entra").puertos[0].clave, "leito|entra|0");
        assert!(!m.nodos.iter().any(|n| n.id == "pw:62/escucha"), "lo que grabamos no es una salida nuestra");
        assert_eq!(m.enlaces, [Enlace { id: 400, de: "pw:300".into(), a: "pw:200".into() }]);
        assert_eq!(m.propias(), [("leito|sale|0".into(), "pw|alsa_output.usb-Valeton_GP-150-00.pro-output-0|playback_AUX0".into())]);
        assert!(leer_pipewire("no", 1).is_err());
    }

    #[test]
    fn solo_se_une_lo_que_corresponde() {
        let m = Simulado::nuevo().0;
        let id = |c: &str| m.por_clave(c).unwrap();
        let (nav, aud, midi) = (id("navegador|Izquierda"), id("audifonos|Izquierda"), id("gp-midi|GP-150 MIDI 1"));
        assert_eq!(m.pareja(aud, nav), Some((nav.into(), aud.into())), "da igual por dónde se empiece");
        assert_eq!(m.pareja(nav, id("navegador|Derecha")), None);
        assert_eq!(m.pareja(midi, aud), None);
    }

    #[test]
    fn la_gp150_queda_cableada_y_nada_mas() {
        let mut s = Simulado::nuevo();
        let quiero = s.0.para_gp150().unwrap();
        assert_eq!((quiero.len(), &quiero[2], &quiero[6]), (10, &("leito|sale|2".into(), "gp-recibe|AUX2".into()), &("gp-entrega|AUX2".into(), "leito|entra|2".into())));
        let mut v = Vigia::default();
        v.poner(quiero.clone());
        let aplicar = |v: &mut Vigia, s: &mut Simulado| {
            let (unir, soltar) = v.arreglar(&s.0);
            unir.iter().for_each(|(a, b)| s.unir(a, b).unwrap());
            soltar.iter().for_each(|e| s.soltar(e).unwrap());
            (unir.len(), soltar.len())
        };
        assert_eq!(aplicar(&mut v, &mut s), (10, 2), "suelta los audífonos, que puso el sistema");
        let mut hay = s.0.propias();
        hay.sort();
        let mut q = quiero;
        q.sort();
        assert_eq!(hay, q);
        assert!(s.0.enlaces.iter().any(|e| e.de == s.0.por_clave("navegador|Izquierda").unwrap()), "lo de otros programas no se toca");
        assert_eq!(aplicar(&mut v, &mut s), (0, 0));
        // El sistema vuelve a conectar por su cuenta: se corrige.
        let (a, b) = (s.0.por_clave("leito|sale|0").unwrap().to_string(), s.0.por_clave("audifonos|Izquierda").unwrap().to_string());
        s.unir(&a, &b).unwrap();
        assert_eq!(aplicar(&mut v, &mut s), (0, 1));
        // Pasado el rato, lo que haga la persona se respeta.
        v.vistos.values_mut().for_each(|t| *t = Instant::now().checked_sub(INSISTIR * 2).unwrap());
        s.unir(&a, &b).unwrap();
        assert_eq!(aplicar(&mut v, &mut s), (0, 0));
    }

    #[test]
    fn sin_la_pedalera_se_deja_como_estaba() {
        let mut s = Simulado::nuevo();
        let mut v = Vigia::default();
        v.poner(s.0.para_gp150().unwrap());
        s.0.nodos.retain(|n| !es_gp150(&n.nombre));
        assert_eq!(v.arreglar(&s.0), (vec![], vec![]));
        assert!(s.0.para_gp150().unwrap_err().contains("No encuentro"));
        let mut corta = Simulado::nuevo().0;
        corta.nodos.iter_mut().for_each(|n| n.puertos.truncate(2));
        assert!(corta.para_gp150().unwrap_err().contains("Pro Audio"));
    }

    #[test]
    fn el_servicio_conecta_y_actualiza() {
        let s = Servicio::nuevo(Box::new(Simulado::nuevo()));
        s.vigilar(true);
        let esperar = |f: &dyn Fn(&Mapa) -> bool| (0..100).any(|_| f(&s.mapa.lock().unwrap()) || (std::thread::sleep(Duration::from_millis(20)), false).1);
        assert!(esperar(&|m| m.enlaces.len() == 5));
        let m = s.mapa.lock().unwrap().clone();
        s.unir(m.por_clave("gp-entrega|AUX2").unwrap().into(), m.por_clave("leito|entra|0").unwrap().into());
        assert!(esperar(&|m| m.enlaces.len() == 6));
        s.soltar(m.enlaces[0].clone());
        assert!(esperar(&|m| m.enlaces.len() == 5));
    }
}
