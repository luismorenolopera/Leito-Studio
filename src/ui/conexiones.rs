//! La pestaña Conexiones: el mapa del sistema, con cables que se arrastran de un puerto a otro.

use super::*;
use crate::conexiones::{Clase, Enlace, Mapa, Nodo, Puerto, Servicio, Simulado};
use crate::grabacion::PIPEWIRE;

const ANCHO: f32 = 196.0;
const CABEZA: f32 = 22.0;
const FILA: f32 = 18.0;
const LILA: Color32 = Color32::from_rgb(216, 115, 184);

enum Agarre {
    Nodo(String, Vec2),
    Cable(String),
}

pub struct Estado {
    servicio: Option<Servicio>,
    simulado: bool,
    mapa: Mapa,
    /// Esquina de cada caja, por su clave.
    lugares: HashMap<String, Pos2>,
    a_mano: std::collections::HashSet<String>,
    corrida: Vec2,
    zoom: f32,
    agarre: Option<Agarre>,
    elegido: Option<(String, String)>,
    todo: bool,
    mirando: bool,
    enviadas: Vec<(String, String)>,
    /// Dónde quedó cada puerto en pantalla; lo usa también el robot.
    pub puntos: HashMap<String, Pos2>,
}

impl Estado {
    pub fn nuevo(robot: bool) -> Self {
        Estado {
            servicio: if robot { None } else { Servicio::del_sistema() },
            simulado: false,
            mapa: Mapa::default(),
            lugares: HashMap::new(),
            a_mano: Default::default(),
            corrida: Vec2::ZERO,
            zoom: 1.0,
            agarre: None,
            elegido: None,
            todo: false,
            mirando: false,
            enviadas: vec![],
            puntos: HashMap::new(),
        }
    }

    pub fn simular(&mut self) {
        self.servicio = Some(Servicio::nuevo(Box::new(Simulado::nuevo())));
        self.simulado = true;
        self.mirando = false;
    }

    /// Para el robot en un Linux con PipeWire.
    pub fn usar_sistema(&mut self) {
        self.servicio = Servicio::del_sistema();
        self.simulado = false;
        self.mirando = false;
    }

    pub fn mapa(&self) -> &Mapa {
        &self.mapa
    }

    /// Las cajas solo se reacomodan si aparecen, se van o cambian de tamaño; no por cada cable.
    fn cambiar(&mut self, m: Mapa) {
        let mismas = m.nodos.len() == self.mapa.nodos.len() && m.nodos.iter().zip(&self.mapa.nodos).all(|(a, b)| a.clave == b.clave && a.puertos.len() == b.puertos.len());
        self.mapa = m;
        if !mismas {
            self.ordenar();
        }
    }

    fn color(c: Clase) -> Color32 {
        if c == Clase::Audio { VERDE } else { LILA }
    }

    /// Reparte las cajas: lo que entrega a la izquierda, este programa al medio y lo que recibe a la derecha.
    /// Las que movió la persona se quedan donde las dejó.
    fn ordenar(&mut self) {
        let m = &self.mapa;
        let visibles: Vec<&Nodo> = m.nodos.iter().filter(|n| self.todo || !n.secundario).collect();
        // Los que se unen sin pasar por este programa van arriba, y el centro empieza debajo: así sus cables no
        // parecen entrar aquí.
        let ajeno = |id: &str| m.puerto(id).filter(|(n, _)| !n.propio).map(|(n, _)| n.id.as_str());
        let directos: Vec<&str> = m.enlaces.iter().filter_map(|e| Some([ajeno(&e.de)?, ajeno(&e.a)?])).flatten().collect();
        let mut bajo = [14.0f32; 3];
        for ronda in 0..3 {
            if ronda == 1 {
                bajo[1] = if directos.is_empty() { 14.0 } else { bajo[0].max(bajo[2]) };
            }
            for n in &visibles {
                let suya = if n.propio { 1 } else if directos.contains(&n.id.as_str()) { 0 } else { 2 };
                if suya != ronda || self.a_mano.contains(&n.clave) {
                    continue;
                }
                let c = if n.propio { 1 } else if n.sale { 0 } else { 2 };
                self.lugares.insert(n.clave.clone(), pos2(14.0 + c as f32 * (ANCHO + 90.0), bajo[c]));
                bajo[c] += alto(n) + 14.0;
            }
        }
    }
}

fn alto(n: &Nodo) -> f32 {
    CABEZA + n.puertos.len() as f32 * FILA + 5.0
}

/// Los puntos de un cable, con la curva de siempre.
fn cable(a: Pos2, b: Pos2) -> Vec<Pos2> {
    let d = ((b.x - a.x).abs() * 0.5).clamp(30.0, 160.0);
    let (c, e) = (a + vec2(d, 0.0), b - vec2(d, 0.0));
    (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            let u = 1.0 - t;
            (a.to_vec2() * u * u * u + c.to_vec2() * 3.0 * u * u * t + e.to_vec2() * 3.0 * u * t * t + b.to_vec2() * t * t * t).to_pos2()
        })
        .collect()
}

fn distancia(p: Pos2, linea: &[Pos2]) -> f32 {
    linea
        .windows(2)
        .map(|s| {
            let d = s[1] - s[0];
            let t = ((p - s[0]).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0);
            p.distance(s[0] + d * t)
        })
        .fold(f32::MAX, f32::min)
}

impl App {
    /// Una vez por cuadro.
    pub(super) fn atender_conexiones(&mut self) {
        let ver = self.arriba == Arriba::Conexiones;
        let Some(s) = &self.con.servicio else {
            if ver {
                let m = self.mapa_propio();
                self.con.cambiar(m);
            }
            return;
        };
        if self.con.mirando != ver {
            self.con.mirando = ver;
            s.vigilar(ver);
        }
        if self.con.enviadas != self.proy.conexiones {
            self.con.enviadas = self.proy.conexiones.clone();
            s.deseadas(self.proy.conexiones.clone());
        }
        let error = s.errores.try_iter().last();
        if ver {
            let m = s.mapa.lock().unwrap();
            if *m != self.con.mapa {
                let nuevo = m.clone();
                drop(m);
                self.con.cambiar(nuevo);
            }
        }
        if let Some(e) = error {
            self.avisar(e, true);
        }
    }

    /// Donde el sistema no tiene un mapa se muestran las conexiones de este programa, sin poder cambiarlas aquí.
    fn mapa_propio(&self) -> Mapa {
        let mut m = Mapa::default();
        let mut par = |a: (&str, &str, bool), b: (&str, &str, bool), clase: Clase, canales: &[(String, String)]| {
            let k = m.nodos.len();
            for (i, (clave, nombre, propio)) in [a, b].into_iter().enumerate() {
                let puertos = canales.iter().enumerate().map(|(j, c)| Puerto { id: format!("{}:{j}", k + i), clave: format!("{clave}:{j}"), nombre: if i == 0 { c.0.clone() } else { c.1.clone() } }).collect();
                m.nodos.push(Nodo { id: format!("n{}", k + i), clave: clave.into(), nombre: nombre.into(), clase, sale: i == 0, propio, secundario: false, puertos });
            }
            m.enlaces.extend((0..canales.len()).map(|j| Enlace { id: 0, de: format!("{k}:{j}"), a: format!("{}:{j}", k + 1) }));
        };
        if let Ok(a) = &self.audio {
            let c: Vec<_> = (0..a.canales.min(4)).map(|i| (format!("{} · {}", i + 1, if i < 2 { "mezcla" } else { "guitarra seca" }), format!("Canal {}", i + 1))).collect();
            par(("leito-sale", "Leito Studio · salida", true), ("equipo-sale", &a.equipo, false), Clase::Audio, &c);
        }
        if let Some((equipo, n)) = self.grab.equipo_entrada() {
            let c: Vec<_> = (0..n.min(6)).map(|i| (format!("Canal {}", i + 1), format!("{} · grabar", i + 1))).collect();
            par(("equipo-entra", &equipo, false), ("leito-entra", "Leito Studio · entrada", true), Clase::Audio, &c);
        }
        let midi = [("MIDI".to_string(), "Notas".to_string())];
        for (i, n) in self.nombres_midi.iter().enumerate() {
            par((&format!("teclado-{i}"), n, false), (&format!("leito-midi-{i}"), "Leito Studio · MIDI", true), Clase::Midi, &midi);
        }
        if let Some(p) = &self.grab.pedal {
            par(("leito-pedal", "Leito Studio · pedalera", true), ("pedal", &p.nombre, false), Clase::Midi, &[("Patches y controles".into(), "MIDI".into())]);
        }
        m
    }

    fn unir(&mut self, x: &str, y: &str) {
        let Some(s) = &self.con.servicio else { return };
        match self.con.mapa.pareja(x, y) {
            Some((de, a)) => s.unir(de, a),
            None => self.avisar("Se une una salida con una entrada, audio con audio y MIDI con MIDI", true),
        }
    }

    fn desunir(&mut self, de: &str, a: &str) {
        let e = self.con.mapa.enlaces.iter().find(|e| e.de == de && e.a == a).cloned();
        if let (Some(s), Some(e)) = (&self.con.servicio, e) {
            s.soltar(e);
        }
        self.con.elegido = None;
    }

    pub(super) fn soltar_elegido(&mut self) {
        if let Some((a, b)) = self.con.elegido.clone() {
            self.desunir(&a, &b);
        }
    }

    pub(super) fn cablear_gp150(&mut self) {
        // Primero que esté: si no, se cambiaría la salida para nada.
        let quiere = match self.con.mapa.para_gp150() {
            Ok(q) => q,
            Err(e) => return self.avisar(e, true),
        };
        if let Err(e) = self.usar_pipewire() {
            return self.avisar(e, true);
        }
        self.proy.conexiones = quiere;
        // Aunque ya fueran las mismas, se vuelven a poner.
        self.con.enviadas.clear();
        if let Some(s) = &self.con.servicio {
            s.deseadas(vec![]);
        }
        self.avisar("GP-150 cableada: suena y graba por ella. Queda guardado con el proyecto.", false);
    }

    pub(super) fn barra_conexiones(&mut self, ui: &mut Ui) {
        let hay = self.con.servicio.is_some();
        if ui.button("Ordenar").on_hover_text("Acomodar las cajas en columnas").clicked() {
            self.con.a_mano.clear();
            (self.con.corrida, self.con.zoom) = (Vec2::ZERO, 1.0);
            self.con.ordenar();
        }
        if !hay {
            return;
        }
        if ui.checkbox(&mut self.con.todo, "Ver todo").on_hover_text("También las escuchas y los puentes MIDI").changed() {
            self.con.ordenar();
        }
        ui.separator();
        let r = ui.button("Cablear la GP-150").on_hover_text("Conecta la mezcla, la guitarra seca y sus seis canales con Leito Studio");
        self.zonas.insert("cablear", r.rect);
        if r.clicked() {
            self.cablear_gp150();
        }
        let ahora = self.con.mapa.propias();
        if ui.add_enabled(!ahora.is_empty(), Button::new("Guardar en el proyecto")).on_hover_text("Las conexiones de audio de Leito Studio se rehacen solas al abrirlo").clicked() {
            self.proy.conexiones = ahora;
            self.avisar("Conexiones guardadas con el proyecto", false);
        }
        if !self.proy.conexiones.is_empty() && ui.button("Olvidar las guardadas").clicked() {
            self.proy.conexiones.clear();
        }
    }

    pub(super) fn conexiones(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        self.zonas.insert("conexiones", area);
        let r = ui.interact(area, ui.scope_id().with("conexiones"), Sense::click_and_drag());
        let p = ui.painter_at(area);
        p.rect_filled(area, 0, FONDO);
        if r.hovered() {
            let (rueda, z) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta()));
            if z != 1.0
                && let Some(q) = r.hover_pos()
            {
                let punto = (q - area.min - self.con.corrida) / self.con.zoom;
                self.con.zoom = (self.con.zoom * z).clamp(0.5, 1.8);
                self.con.corrida = q - area.min - punto * self.con.zoom;
            }
            self.con.corrida += rueda;
        }
        let c = &mut self.con;
        let z = c.zoom;
        // Puntos de fondo, para notar que se mueve.
        let paso = 28.0 * z;
        let (x0, y0) = (c.corrida.x.rem_euclid(paso), c.corrida.y.rem_euclid(paso));
        for i in 0..(area.width() / paso) as usize + 1 {
            for j in 0..(area.height() / paso) as usize + 1 {
                p.circle_filled(area.min + vec2(x0 + i as f32 * paso, y0 + j as f32 * paso), 1.0, LINEA);
            }
        }
        let origen = area.min + c.corrida;
        let cajas: Vec<(usize, Rect)> = c
            .mapa
            .nodos
            .iter()
            .enumerate()
            .filter(|(_, n)| c.todo || !n.secundario)
            .filter_map(|(i, n)| Some((i, Rect::from_min_size(origen + c.lugares.get(&n.clave)?.to_vec2() * z, vec2(ANCHO, alto(n)) * z))))
            .collect();
        c.puntos.clear();
        for (i, q) in &cajas {
            let n = &c.mapa.nodos[*i];
            for (k, x) in n.puertos.iter().enumerate() {
                c.puntos.insert(x.id.clone(), pos2(if n.sale { q.right() } else { q.left() }, q.top() + (CABEZA + (k as f32 + 0.5) * FILA) * z));
            }
        }
        let raton = r.hover_pos().or_else(|| r.interact_pointer_pos());
        // El punto se puede agarrar también por su nombre.
        let puerto_en = |q: Pos2| {
            cajas.iter().rev().find(|(_, b)| b.expand(7.0 * z).contains(q)).and_then(|(i, b)| {
                let k = ((q.y - b.top()) / z - CABEZA) / FILA;
                (k >= 0.0).then(|| c.mapa.nodos[*i].puertos.get(k as usize).map(|p| p.id.clone())).flatten()
            })
        };
        let caja_en = |q: Pos2| cajas.iter().rev().find(|(_, b)| b.contains(q)).map(|(i, b)| (c.mapa.nodos[*i].clave.clone(), q - b.min));

        // Cables, detrás de las cajas.
        let mut cerca: Option<(f32, (String, String))> = None;
        let mut lineas = vec![];
        for e in &c.mapa.enlaces {
            let (Some(a), Some(b)) = (c.puntos.get(&e.de), c.puntos.get(&e.a)) else { continue };
            let l = cable(*a, *b);
            if let Some(q) = raton
                && !cajas.iter().any(|(_, b)| b.contains(q))
            {
                let d = distancia(q, &l);
                if d < 7.0 && cerca.as_ref().is_none_or(|x| d < x.0) {
                    cerca = Some((d, (e.de.clone(), e.a.clone())));
                }
            }
            lineas.push((e, l));
        }
        for (e, l) in lineas {
            let tinte = c.mapa.puerto(&e.de).map_or(VERDE, |x| Estado::color(x.0.clase));
            let par = (e.de.clone(), e.a.clone());
            let (g, col) = if c.elegido.as_ref() == Some(&par) { (3.5, MOSTAZA) } else if cerca.as_ref().is_some_and(|x| x.1 == par) { (3.5, mezcla(tinte, TEXTO, 0.4)) } else { (2.0, tinte) };
            p.line(l, Stroke::new(g * z.max(0.8), col));
        }
        let unidos: std::collections::HashSet<&String> = c.mapa.enlaces.iter().flat_map(|e| [&e.de, &e.a]).collect();
        let sobre = raton.and_then(puerto_en);
        for (i, q) in &cajas {
            let n = &c.mapa.nodos[*i];
            let tinte = Estado::color(n.clase);
            p.rect(*q, 5.0 * z, PANEL2, Stroke::new(1.0, if n.propio { MOSTAZA } else { LINEA2 }), StrokeKind::Inside);
            let cab = Rect::from_min_size(q.min, vec2(q.width(), CABEZA * z));
            p.rect_filled(cab.shrink(1.0), CornerRadius::same((4.0 * z) as u8), if n.propio { mezcla(PANEL2, MOSTAZA, 0.35) } else { RELIEVE });
            texto_en(&p, cab.shrink2(vec2(4.0, 0.0)).intersect(area), &n.nombre, 11.5 * z, TEXTO);
            for (k, x) in n.puertos.iter().enumerate() {
                let fila = Rect::from_min_size(q.min + vec2(0.0, (CABEZA + k as f32 * FILA) * z), vec2(q.width(), FILA * z));
                if sobre.as_ref() == Some(&x.id) {
                    p.rect_filled(fila.shrink2(vec2(3.0, 1.0)), 3, LINEA2);
                }
                let (donde, al) = if n.sale { (fila.right_center() - vec2(11.0 * z, 0.0), Align2::RIGHT_CENTER) } else { (fila.left_center() + vec2(11.0 * z, 0.0), Align2::LEFT_CENTER) };
                p.with_clip_rect(fila.intersect(area)).text(donde, al, &x.nombre, fuente(10.5 * z), TEXTO);
                let punto = c.puntos[&x.id];
                p.circle(punto, 5.0 * z, if unidos.contains(&x.id) { tinte } else { PANEL }, Stroke::new(1.5, tinte));
            }
        }

        // Ratón.
        let apretado = ui.input(|i| i.pointer.press_origin());
        if r.drag_started_by(PointerButton::Primary)
            && let Some(q) = apretado
        {
            c.agarre = puerto_en(q).map(Agarre::Cable).or_else(|| caja_en(q).map(|(k, d)| Agarre::Nodo(k, d)));
        }
        let (mut unir, mut soltar) = (None, None);
        if let Some(q) = r.interact_pointer_pos() {
            match &c.agarre {
                Some(Agarre::Nodo(k, d)) => {
                    let lugar = ((q - *d - origen) / z).to_pos2();
                    c.lugares.insert(k.clone(), lugar);
                    c.a_mano.insert(k.clone());
                }
                Some(Agarre::Cable(de)) => {
                    if let (Some(a), Some((n, _))) = (c.puntos.get(de), c.mapa.puerto(de)) {
                        let l = if n.sale { cable(*a, q) } else { cable(q, *a) };
                        let sirve = sobre.as_ref().is_some_and(|b| c.mapa.pareja(de, b).is_some());
                        p.line(l, Stroke::new(2.5, if sirve { MOSTAZA } else { mezcla(Estado::color(n.clase), FONDO, 0.3) }));
                    }
                    if r.drag_stopped()
                        && let Some(b) = &sobre
                        && b != de
                    {
                        unir = Some((de.clone(), b.clone()));
                    }
                }
                None if r.dragged() => c.corrida += r.drag_delta(),
                None => {}
            }
        }
        if r.drag_stopped() {
            c.agarre = None;
        }
        if r.clicked() {
            c.elegido = cerca.as_ref().map(|x| x.1.clone());
        }
        if r.secondary_clicked() {
            soltar = cerca.map(|x| x.1);
        }
        let texto = match (&c.mapa.falta, c.servicio.is_some(), c.mapa.nodos.is_empty()) {
            (Some(f), ..) => f.clone(),
            (_, true, true) => "Leyendo las conexiones…".into(),
            (_, true, _) => "Arrastra de un puerto a otro para conectar. Clic derecho en un cable, o clic y Supr, lo quita.".into(),
            (_, false, _) => "Estas son las conexiones de Leito Studio. Se cambian en Audio: Windows no permite conectar unos programas con otros.".into(),
        };
        let g = p.layout(texto, fuente(11.0), if c.mapa.falta.is_some() { CORAL } else { TENUE }, area.width() - 20.0);
        let caja = Rect::from_min_size(pos2(area.left(), area.bottom() - g.size().y - 10.0), vec2(area.width(), g.size().y + 10.0));
        p.rect_filled(caja, 0, FONDO.gamma_multiply(0.9));
        p.galley(caja.min + vec2(10.0, 5.0), g, TENUE);
        if let Some((a, b)) = unir {
            self.unir(&a, &b);
        }
        if let Some((a, b)) = soltar {
            self.desunir(&a, &b);
        }
    }

    /// Pasa la salida y la entrada a PipeWire, donde Leito Studio tiene todos los canales que usa la pedalera.
    fn usar_pipewire(&mut self) -> Result<(), String> {
        if self.con.simulado {
            return Ok(());
        }
        if !crate::grabacion::equipos(false).iter().any(|e| e.id == PIPEWIRE) {
            return Err("Falta la conexión de ALSA con PipeWire. En Debian y Ubuntu instala el paquete pipewire-alsa.".into());
        }
        self.poner_equipos(PIPEWIRE)
    }
}
