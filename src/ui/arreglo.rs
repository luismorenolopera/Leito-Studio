//! El arreglo: la línea de tiempo donde se arma la canción con clips.

use super::canales::dibujar_notas;
use super::*;

const FILA: f32 = 40.0;
const CABEZA: f32 = 74.0;
const REGLA: f32 = 20.0;

#[derive(Default)]
enum Arrastre {
    #[default]
    Nada,
    /// Clips que se mueven: posición original de cada uno y dónde empezó el cursor.
    Mover { originales: Vec<(usize, Clip)>, desde: (f32, usize) },
    Estirar { originales: Vec<(usize, Clip)>, desde: f32 },
    Caja(Pos2),
    Borrar,
    Region(u32),
}

#[derive(Default)]
pub struct Estado {
    arrastre: Arrastre,
}

impl App {
    fn color_clip(&self, c: Contenido) -> Color32 {
        match c {
            Contenido::Patron(i) => self.proy.patrones.get(i).map_or(TENUE, |p| color(p.color)),
            Contenido::Audio(i) => self.proy.canales.get(i).map_or(TENUE, |c| color(c.color)),
            Contenido::Automatizacion(_) => Color32::from_rgb(170, 184, 180),
        }
    }

    pub fn nombre_clip(&self, c: Contenido) -> String {
        match c {
            Contenido::Patron(i) => self.proy.patrones.get(i).map(|p| p.nombre.clone()),
            Contenido::Audio(i) => self.proy.canales.get(i).map(|c| c.nombre.clone()),
            Contenido::Automatizacion(i) => self.proy.automatizaciones.get(i).map(|a| a.nombre.clone()),
        }
        .unwrap_or_default()
    }

    /// Largo natural de un clip nuevo.
    pub fn largo_natural(&mut self, c: Contenido) -> u32 {
        match c {
            Contenido::Patron(i) => self.proy.patrones[i].largo(),
            Contenido::Audio(i) => {
                let ruta = self.proy.canales[i].ruta_muestra.clone();
                let seg = self.banco.pedir(&ruta).map_or(1.0, |m| m.segundos());
                ((seg * self.proy.tempo / 60.0 * PPN as f32).ceil() as u32).max(PASO)
            }
            Contenido::Automatizacion(i) => self.proy.automatizaciones[i].puntos.last().map_or(COMPAS, |p| p.0.max(COMPAS)),
        }
    }

    pub(super) fn barra_arreglo(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Poner").size(10.5).color(TENUE));
        let mut opciones: Vec<Contenido> = (0..self.proy.patrones.len()).map(Contenido::Patron).collect();
        opciones.extend(self.proy.canales.iter().enumerate().filter(|(_, c)| !c.ruta_muestra.is_empty()).map(|(i, _)| Contenido::Audio(i)));
        opciones.extend((0..self.proy.automatizaciones.len()).map(Contenido::Automatizacion));
        let actual = self.nombre_clip(self.pincel);
        ComboBox::from_id_salt("pincel").width(170.0).selected_text(actual).show_ui(ui, |ui| {
            for o in opciones {
                let t = RichText::new(self.nombre_clip(o)).color(mezcla(self.color_clip(o), TEXTO, 0.3));
                if ui.selectable_label(self.pincel == o, t).clicked() {
                    match o {
                        Contenido::Patron(i) => self.elegir_patron(i),
                        o => self.pincel = o,
                    }
                }
            }
        });
        if self.proy.bucle.is_some() && ui.button("Quitar repetición").clicked() {
            self.proy.bucle = None;
        }
    }

    pub(super) fn arreglo(&mut self, ui: &mut Ui) {
        let todo = ui.available_rect_before_wrap();
        let area = Rect::from_min_max(todo.min + vec2(CABEZA, REGLA), todo.max);
        self.zonas.insert("arreglo", area);
        let r = ui.interact(area, ui.scope_id().with("arreglo"), Sense::click_and_drag());
        navegar(ui, &r, &mut self.v_arreglo, FILA * PISTAS_ARREGLO as f32);
        let v = self.v_arreglo;
        let x_de = |t: f32| area.left() + (t - v.x) * v.zoom;
        let t_de = |x: f32| ((x - area.left()) / v.zoom + v.x).max(0.0);
        let y_de = |f: usize| area.top() + f as f32 * FILA - v.y;
        let f_de = |y: f32| (((y - area.top() + v.y) / FILA).max(0.0) as usize).min(PISTAS_ARREGLO - 1);

        let p = ui.painter_at(area);
        for f in 0..PISTAS_ARREGLO {
            let q = Rect::from_min_size(pos2(area.left(), y_de(f)), vec2(area.width(), FILA));
            p.rect_filled(q, 0, if f % 2 == 0 { FONDO } else { mezcla(FONDO, PANEL, 0.55) });
        }
        rejilla(&p, area, &v, (!self.proy.clips.is_empty()).then(|| self.proy.largo_cancion()));

        let rect_clip = |c: &Clip| Rect::from_min_max(pos2(x_de(c.inicio as f32), y_de(c.pista) + 1.0), pos2(x_de((c.inicio + c.duracion) as f32) - 1.0, y_de(c.pista) + FILA - 1.0));
        for (i, c) in self.proy.clips.iter().enumerate() {
            let q = rect_clip(c);
            if !q.intersects(area) {
                continue;
            }
            let mut tinte = self.color_clip(c.contenido);
            if self.proy.pistas_calladas[c.pista] {
                tinte = mezcla(tinte, FONDO, 0.65);
            }
            p.rect_filled(q, 4, mezcla(FONDO, tinte, 0.34));
            let cab = Rect::from_min_size(q.min, vec2(q.width(), 13.0));
            p.rect_filled(cab, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, mezcla(FONDO, tinte, 0.85));
            let visible = cab.intersect(area);
            texto_en(&p, visible, &self.nombre_clip(c.contenido), 10.0, FONDO);
            let dentro = Rect::from_min_max(pos2(q.left(), q.top() + 14.0), q.max - vec2(0.0, 1.0));
            self.interior_clip(&p, dentro, c, tinte);
            if self.sel_clips.contains(&i) {
                p.rect_stroke(q, 4, Stroke::new(2.0, TEXTO), StrokeKind::Inside);
            }
        }

        // Regla.
        let regla = Rect::from_min_max(pos2(area.left(), todo.top()), pos2(area.right(), area.top()));
        let rr = ui.interact(regla, ui.scope_id().with("regla"), Sense::click_and_drag());
        let pr = ui.painter_at(regla);
        pr.rect_filled(regla, 0, PANEL2);
        if let Some((a, b)) = self.proy.bucle {
            pr.rect_filled(Rect::from_min_max(pos2(x_de(a as f32), regla.top()), pos2(x_de(b as f32), regla.bottom())), 2, mezcla(PANEL2, VERDE, 0.55));
        }
        let cada = [1, 2, 4, 8, 16, 32].into_iter().find(|n| (n * COMPAS) as f32 * v.zoom > 30.0).unwrap_or(64);
        let mut n = v.x as u32 / COMPAS / cada * cada;
        while x_de((n * COMPAS) as f32) < area.right() {
            pr.text(pos2(x_de((n * COMPAS) as f32) + 3.0, regla.center().y), Align2::LEFT_CENTER, n + 1, fuente(10.5), TENUE);
            n += cada;
        }
        if let Some(q) = rr.interact_pointer_pos() {
            let compas = (t_de(q.x) / COMPAS as f32) as u32 * COMPAS;
            if rr.drag_started() && ui.input(|i| i.modifiers.shift) {
                self.arr.arrastre = Arrastre::Region(compas);
            }
            if let Arrastre::Region(a) = self.arr.arrastre {
                self.proy.bucle = Some((a.min(compas), a.max(compas) + COMPAS));
            } else if self.cancion || !self.tocando() {
                if !self.cancion {
                    self.poner_modo(true);
                }
                // El motor recibe la orden solo cuando cambia de lugar, no en cada cuadro.
                let t = t_de(q.x) as u32 / PASO * PASO;
                if self.posicion() as u32 / PASO * PASO != t && (rr.dragged() && !self.tocando() || rr.clicked()) {
                    self.mandar(Orden::IrA(t));
                }
            }
        }

        // Encabezados de pista.
        let cab = ui.painter_at(Rect::from_min_max(pos2(todo.left(), area.top()), pos2(area.left(), area.bottom())));
        for f in 0..PISTAS_ARREGLO {
            let q = Rect::from_min_size(pos2(todo.left(), y_de(f)), vec2(CABEZA - 2.0, FILA - 1.0));
            if q.bottom() < area.top() || q.top() > area.bottom() {
                continue;
            }
            let visible = q.intersect(Rect::from_min_max(pos2(todo.left(), area.top()), area.max));
            let resp = ui.interact(visible, ui.scope_id().with(("pista", f)), Sense::click()).on_hover_text("Clic para silenciar esta pista");
            if resp.clicked() {
                self.proy.pistas_calladas[f] = !self.proy.pistas_calladas[f];
            }
            let callada = self.proy.pistas_calladas[f];
            cab.rect_filled(q, 3, if resp.hovered() { RELIEVE } else { PANEL2 });
            cab.circle_filled(q.left_center() + vec2(10.0, 0.0), 4.0, if callada { LINEA2 } else { VERDE });
            cab.text(q.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, format!("Pista {}", f + 1), fuente(10.5), if callada { LINEA2 } else { TENUE });
        }

        self.raton_arreglo(ui, &r, t_de, f_de, rect_clip);

        if let Arrastre::Caja(a) = self.arr.arrastre
            && let Some(b) = ui.input(|i| i.pointer.interact_pos())
        {
            let q = Rect::from_two_pos(a, b);
            p.rect(q, 0, MOSTAZA.gamma_multiply(0.12), Stroke::new(1.0, MOSTAZA), StrokeKind::Inside);
            self.sel_clips = self.proy.clips.iter().enumerate().filter(|(_, c)| rect_clip(c).intersects(q)).map(|(i, _)| i).collect();
        }
        if self.cancion {
            let x = x_de(self.posicion());
            if area.x_range().contains(x) {
                p.vline(x, area.y_range(), Stroke::new(1.5, MOSTAZA));
                pr.add(Shape::convex_polygon(vec![pos2(x - 5.0, regla.bottom() - 8.0), pos2(x + 5.0, regla.bottom() - 8.0), pos2(x, regla.bottom())], MOSTAZA, Stroke::NONE));
            } else if self.tocando() && !ui.input(|i| i.pointer.any_down()) {
                // La vista sigue a la reproducción por páginas.
                self.v_arreglo.x = self.posicion();
            }
        }
        if self.proy.clips.is_empty() {
            p.text(area.center(), Align2::CENTER_CENTER, "Haz clic aquí para poner el patrón elegido", fuente(14.0), TENUE);
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.arr.arrastre = Arrastre::Nada;
        }
    }

    fn interior_clip(&self, p: &Painter, r: Rect, c: &Clip, tinte: Color32) {
        match c.contenido {
            Contenido::Patron(i) => {
                let pat = &self.proy.patrones[i];
                let largo = pat.largo() as f32;
                let escala = r.width() / c.duracion as f32;
                // Cada vuelta del patrón dentro del clip.
                let mut ini = -((c.desfase % pat.largo()) as f32);
                while ini < c.duracion as f32 {
                    let q = Rect::from_min_max(pos2(r.left() + ini * escala, r.top()), pos2(r.left() + (ini + largo) * escala, r.bottom()));
                    if q.intersects(p.clip_rect()) {
                        let pp = p.with_clip_rect(r.intersect(p.clip_rect()));
                        if ini > 0.0 {
                            pp.vline(q.left(), q.y_range(), Stroke::new(1.0, mezcla(FONDO, tinte, 0.6)));
                        }
                        self.miniatura(&pp, q, pat, mezcla(tinte, TEXTO, 0.35));
                    }
                    ini += largo;
                }
            }
            Contenido::Audio(i) => {
                let Some(Some(m)) = self.muestra_leida(i) else { return };
                let seg_pulso = 60.0 / self.proy.tempo / PPN as f32;
                for x in 0..r.width() as usize {
                    let t = (c.desfase as f32 + x as f32 / r.width() * c.duracion as f32) * seg_pulso / m.segundos();
                    let Some((a, b)) = m.resumen.get((t * m.resumen.len() as f32) as usize) else { break };
                    let xx = r.left() + x as f32;
                    p.vline(xx, Rangef::new(r.center().y - b * r.height() * 0.5, r.center().y - a * r.height() * 0.5 + 0.5), Stroke::new(1.0, tinte));
                }
            }
            Contenido::Automatizacion(i) => {
                let a = &self.proy.automatizaciones[i];
                let n = (r.width() / 3.0).clamp(2.0, 400.0) as usize;
                let pts: Vec<_> = (0..=n)
                    .map(|k| {
                        let t = k as f32 / n as f32;
                        pos2(r.left() + r.width() * t, r.bottom() - 2.0 - (r.height() - 4.0) * a.valor((c.desfase as f32 + t * c.duracion as f32) as f64))
                    })
                    .collect();
                p.line(pts, Stroke::new(1.5, tinte));
            }
        }
    }

    /// Notas de todos los canales de un patrón, cada canal en su franja.
    fn miniatura(&self, p: &Painter, r: Rect, pat: &Patron, c: Color32) {
        let usados: Vec<_> = pat.notas.iter().filter(|n| !n.is_empty()).collect();
        let alto = r.height() / usados.len().max(1) as f32;
        for (k, notas) in usados.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left(), r.top() + k as f32 * alto), vec2(r.width(), alto));
            dibujar_notas(p, q, notas, 0.0, pat.largo() as f32, c);
        }
    }

    pub(super) fn muestra_leida(&self, canal: usize) -> Option<Option<Arc<crate::muestras::Muestra>>> {
        self.proy.canales.get(canal).map(|c| self.banco.ya_leida(&c.ruta_muestra))
    }

    fn raton_arreglo(&mut self, ui: &Ui, r: &Response, t_de: impl Fn(f32) -> f32, f_de: impl Fn(f32) -> usize, rect_clip: impl Fn(&Clip) -> Rect) {
        let iman = self.iman.max(1);
        // Al poner clips lo natural es caer en un compás; el imán fino queda para moverlos.
        let iman_clip = if iman == PASO { COMPAS } else { iman };
        let ajustar = |t: f32, m: u32| (t / m as f32) as u32 * m;
        let bajo = |app: &App, q: Pos2| app.proy.clips.iter().rposition(|c| rect_clip(c).contains(q));
        let borde = |app: &App, i: usize, q: Pos2| {
            let k = rect_clip(&app.proy.clips[i]);
            k.width() > 14.0 && q.x > k.right() - 7.0
        };
        if let Some(q) = r.hover_pos()
            && let Some(i) = bajo(self, q)
        {
            ui.set_cursor_icon(if borde(self, i, q) { CursorIcon::ResizeHorizontal } else { CursorIcon::Grab });
            if r.double_clicked() {
                match self.proy.clips[i].contenido {
                    Contenido::Patron(p) => {
                        self.elegir_patron(p);
                        self.abajo = Abajo::Canales;
                        // Si el patrón tiene un solo canal, se va directo a sus notas.
                        let usados: Vec<_> = self.proy.patrones[p].notas.iter().enumerate().filter(|n| !n.1.is_empty()).map(|n| n.0).collect();
                        if let [c] = usados[..] {
                            self.elegir_canal(c);
                        }
                    }
                    Contenido::Audio(c) => self.elegir_canal(c),
                    Contenido::Automatizacion(a) => self.editando_auto = Some(a),
                }
                return;
            }
        }
        let (pulsado, izq, der, ctrl) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.primary_down(), i.pointer.secondary_down(), i.modifiers.command));
        let Some(q) = r.interact_pointer_pos() else { return };
        if pulsado && r.contains_pointer() {
            let tocado = bajo(self, q);
            if der {
                self.arr.arrastre = Arrastre::Borrar;
            } else if izq && (ctrl || self.herramienta == Herramienta::Seleccionar) && tocado.is_none() {
                self.arr.arrastre = Arrastre::Caja(q);
                self.sel_clips.clear();
            } else if izq && let Some(i) = tocado {
                if self.herramienta == Herramienta::Cortar {
                    let c = &mut self.proy.clips[i];
                    let t = ajustar(t_de(q.x), iman);
                    if t > c.inicio && t < c.inicio + c.duracion {
                        let mut b = c.clone();
                        c.duracion = t - c.inicio;
                        b.inicio = t;
                        b.duracion -= c.duracion;
                        b.desfase += c.duracion;
                        self.proy.clips.push(b);
                    }
                    return;
                }
                if !self.sel_clips.contains(&i) {
                    self.sel_clips.clear();
                    self.sel_clips.insert(i);
                }
                match self.proy.clips[i].contenido {
                    Contenido::Patron(p) => {
                        self.pincel = Contenido::Patron(p);
                        self.patron = p;
                        self.mandar(Orden::Patron(p));
                    }
                    o => self.pincel = o,
                }
                let originales = self.sel_clips.iter().map(|k| (*k, self.proy.clips[*k].clone())).collect();
                self.arr.arrastre = if borde(self, i, q) { Arrastre::Estirar { originales, desde: t_de(q.x) } } else { Arrastre::Mover { originales, desde: (t_de(q.x), f_de(q.y)) } };
            } else if izq && self.herramienta == Herramienta::Dibujar {
                let duracion = self.largo_natural(self.pincel);
                let c = Clip { pista: f_de(q.y), inicio: ajustar(t_de(q.x), iman_clip), duracion, desfase: 0, contenido: self.pincel };
                self.proy.clips.push(c.clone());
                let i = self.proy.clips.len() - 1;
                self.sel_clips = [i].into();
                self.arr.arrastre = Arrastre::Mover { originales: vec![(i, c)], desde: (t_de(q.x), f_de(q.y)) };
            }
        }
        match &self.arr.arrastre {
            Arrastre::Mover { originales, desde } => {
                let min_t = originales.iter().map(|o| o.1.inicio as i64).min().unwrap_or(0);
                let (min_f, max_f) = originales.iter().fold((PISTAS_ARREGLO, 0), |(a, b), o| (a.min(o.1.pista), b.max(o.1.pista)));
                let paso = iman_clip.min(PPN) as f32;
                let dt = (((t_de(q.x) - desde.0) / paso).round() * paso) as i64;
                let dt = dt.max(-min_t);
                let df = (f_de(q.y) as i64 - desde.1 as i64).clamp(-(min_f as i64), (PISTAS_ARREGLO - 1 - max_f) as i64);
                for (i, o) in originales {
                    let c = &mut self.proy.clips[*i];
                    c.inicio = (o.inicio as i64 + dt) as u32;
                    c.pista = (o.pista as i64 + df) as usize;
                }
            }
            Arrastre::Estirar { originales, desde } => {
                let m = iman.min(PPN) as f32;
                let dt = (((t_de(q.x) - desde) / m).round() * m) as i64;
                for (i, o) in originales {
                    self.proy.clips[*i].duracion = (o.duracion as i64 + dt).max(iman.min(PPN).max(6) as i64) as u32;
                }
            }
            Arrastre::Borrar if der => {
                if let Some(i) = bajo(self, q) {
                    self.proy.clips.remove(i);
                    self.sel_clips.clear();
                }
            }
            _ => {}
        }
    }

    pub(super) fn editar_clips(&mut self, e: Edicion) {
        let elegidos: Vec<Clip> = self.sel_clips.iter().filter_map(|i| self.proy.clips.get(*i).cloned()).collect();
        if e.todo {
            self.sel_clips = (0..self.proy.clips.len()).collect();
        }
        if e.copiar && !elegidos.is_empty() {
            self.copia_clips = elegidos.clone();
        }
        if e.borrar {
            let sel = std::mem::take(&mut self.sel_clips);
            let mut k = 0;
            self.proy.clips.retain(|_| {
                k += 1;
                !sel.contains(&(k - 1))
            });
        }
        let nuevos = if e.duplicar { elegidos } else if e.pegar { self.copia_clips.clone() } else { return };
        let (Some(a), Some(b)) = (nuevos.iter().map(|c| c.inicio).min(), nuevos.iter().map(|c| c.inicio + c.duracion).max()) else { return };
        // Duplicar va justo después; pegar, en el compás del cursor de reproducción.
        let destino = if e.duplicar { b } else { self.posicion() as u32 / COMPAS * COMPAS };
        let n = self.proy.clips.len();
        self.proy.clips.extend(nuevos.into_iter().map(|c| Clip { inicio: c.inicio - a + destino, ..c }));
        // Lo copiado pudo venir de patrones que ya no existen.
        let antes = self.proy.clips.len();
        self.proy.normalizar();
        self.sel_clips = if self.proy.clips.len() == antes { (n..antes).collect() } else { BTreeSet::new() };
    }

    /// Ventana para dibujar una curva de automatización.
    pub(super) fn editor_auto(&mut self, ui: &mut Ui, i: usize) {
        let Some(def) = self.proy.automatizaciones[i].destino.definicion(&self.proy) else {
            ui.label("El control que movía esta automatización ya no existe.");
            return;
        };
        let destino = self.proy.automatizaciones[i].destino.nombre(&self.proy);
        let iman = self.iman.max(1);
        let a = &mut self.proy.automatizaciones[i];
        let mut fin = a.puntos.last().map_or(COMPAS, |p| p.0).div_ceil(COMPAS).max(1);
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut a.nombre).desired_width(180.0));
            ui.label(RichText::new(format!("Mueve: {destino}")).color(TENUE));
            ui.label("Compases");
            if ui.add(DragValue::new(&mut fin).range(1..=64)).changed() {
                let v = a.puntos.last().map_or(0.5, |p| p.1);
                a.puntos.retain(|p| p.0 < fin * COMPAS);
                a.puntos.push((fin * COMPAS, v));
            }
        });
        let largo = (fin * COMPAS) as f32;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_height().max(170.0)), Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect_filled(r, 4, FONDO);
        let q = r.shrink(8.0);
        let v = Vista { x: 0.0, y: 0.0, zoom: q.width() / largo };
        rejilla(&p, q, &v, None);
        let a_pos = |t: u32, n: f32| pos2(q.left() + t as f32 / largo * q.width(), q.bottom() - n * q.height());
        let de_pos = |c: Pos2| ((((c.x - q.left()) / q.width() * largo).clamp(0.0, largo) / iman as f32).round() as u32 * iman, ((q.bottom() - c.y) / q.height()).clamp(0.0, 1.0));
        let id = resp.id.with("punto");
        if let Some(c) = resp.interact_pointer_pos() {
            let cerca = a.puntos.iter().position(|k| a_pos(k.0, k.1).distance(c) < 9.0);
            let (pulsado, der) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.secondary_down()));
            if der {
                if let Some(k) = cerca.filter(|_| a.puntos.len() > 1) {
                    a.puntos.remove(k);
                }
            } else {
                if pulsado {
                    let k = cerca.unwrap_or_else(|| {
                        let n = de_pos(c);
                        let k = a.puntos.partition_point(|x| x.0 <= n.0);
                        a.puntos.insert(k, n);
                        k
                    });
                    ui.data_mut(|d| d.insert_temp(id, k));
                }
                if let Some(k) = ui.data(|d| d.get_temp::<usize>(id)).filter(|k| *k < a.puntos.len() && resp.is_pointer_button_down_on()) {
                    // Un punto no puede pasar por encima de sus vecinos.
                    let min = if k > 0 { a.puntos[k - 1].0 } else { 0 };
                    let max = a.puntos.get(k + 1).map_or(largo as u32, |x| x.0);
                    let n = de_pos(c);
                    a.puntos[k] = (n.0.clamp(min, max), n.1);
                    p.text(q.right_top(), Align2::RIGHT_TOP, def.texto(def.de_normal(n.1)), fuente(12.0), MOSTAZA);
                }
            }
        }
        let mut linea: Vec<Pos2> = a.puntos.iter().map(|k| a_pos(k.0, k.1)).collect();
        if let (Some(x), Some(y)) = (linea.first().copied(), linea.last().copied()) {
            linea.insert(0, pos2(q.left(), x.y));
            linea.push(pos2(q.right(), y.y));
        }
        p.line(linea, Stroke::new(2.0, MOSTAZA));
        for k in &a.puntos {
            p.circle(a_pos(k.0, k.1), 5.0, PANEL2, Stroke::new(2.0, MOSTAZA));
        }
        resp.on_hover_text("Clic agrega, arrastrar mueve, clic derecho borra");
    }
}
