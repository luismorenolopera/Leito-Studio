//! El piano roll: las notas de un canal en el patrón elegido.

use super::*;

const TECLADO: f32 = 58.0;
const REGLA: f32 = 18.0;
const FUERZAS: f32 = 62.0;
const FILA: f32 = 13.0;
const NOMBRES: [&str; 12] = ["Do", "Do#", "Re", "Re#", "Mi", "Fa", "Fa#", "Sol", "Sol#", "La", "La#", "Si"];
const ESCALAS: [(&str, &[u8]); 9] = [
    ("Sin escala", &[]),
    ("Mayor", &[0, 2, 4, 5, 7, 9, 11]),
    ("Menor", &[0, 2, 3, 5, 7, 8, 10]),
    ("Menor armónica", &[0, 2, 3, 5, 7, 8, 11]),
    ("Dórica", &[0, 2, 3, 5, 7, 9, 10]),
    ("Mixolidia", &[0, 2, 4, 5, 7, 9, 10]),
    ("Pentatónica mayor", &[0, 2, 4, 7, 9]),
    ("Pentatónica menor", &[0, 3, 5, 7, 10]),
    ("Blues", &[0, 3, 5, 6, 7, 10]),
];
const ACORDES: [(&str, &[u8]); 9] = [
    ("Una nota", &[0]),
    ("Mayor", &[0, 4, 7]),
    ("Menor", &[0, 3, 7]),
    ("Séptima", &[0, 4, 7, 10]),
    ("Mayor 7", &[0, 4, 7, 11]),
    ("Menor 7", &[0, 3, 7, 10]),
    ("Suspendido 4", &[0, 5, 7]),
    ("Disminuido", &[0, 3, 6]),
    ("Quinta", &[0, 7, 12]),
];

enum Arrastre {
    Nada,
    Mover { originales: Vec<(usize, Nota)>, desde: (f32, i32), ultimo: i32 },
    Estirar { originales: Vec<(usize, Nota)>, desde: f32 },
    Caja(Pos2),
    Borrar,
    Fuerza,
}

pub struct Estado {
    arrastre: Arrastre,
    pub escala: usize,
    pub raiz: u8,
    pub acorde: usize,
    duracion: u32,
    /// Tono que suena mientras se tiene pulsado el ratón.
    escucha: Option<u8>,
}

impl Default for Estado {
    fn default() -> Self {
        Estado { arrastre: Arrastre::Nada, escala: 0, raiz: 0, acorde: 0, duracion: PASO, escucha: None }
    }
}

impl Estado {
    pub fn soltar(&mut self) {
        self.arrastre = Arrastre::Nada;
    }
}

fn negra(t: u8) -> bool {
    matches!(t % 12, 1 | 3 | 6 | 8 | 10)
}

impl App {
    pub(super) fn centrar_piano(&mut self) {
        let Some(notas) = self.proy.patrones[self.patron].notas.get(self.canal).filter(|n| !n.is_empty()) else { return };
        let (a, b) = notas.iter().fold((127, 0), |(a, b), n| (n.tono.min(a), n.tono.max(b)));
        self.v_piano.y = ((127.0 - (a as f32 + b as f32) / 2.0) * FILA - 130.0).max(0.0);
        self.v_piano.x = 0.0;
    }

    pub(super) fn barra_piano(&mut self, ui: &mut Ui) {
        let e = &mut self.pia;
        ComboBox::from_id_salt("raiz").width(48.0).selected_text(NOMBRES[e.raiz as usize]).show_ui(ui, |ui| {
            for (i, n) in NOMBRES.iter().enumerate() {
                ui.selectable_value(&mut e.raiz, i as u8, *n);
            }
        });
        ComboBox::from_id_salt("escala").width(112.0).selected_text(ESCALAS[e.escala].0).show_ui(ui, |ui| {
            for (i, n) in ESCALAS.iter().enumerate() {
                ui.selectable_value(&mut e.escala, i, n.0);
            }
        });
        ui.label(RichText::new("Acorde").size(10.5).color(TENUE));
        ComboBox::from_id_salt("acorde").width(96.0).selected_text(ACORDES[e.acorde].0).show_ui(ui, |ui| {
            for (i, n) in ACORDES.iter().enumerate() {
                ui.selectable_value(&mut e.acorde, i, n.0);
            }
        });
        ui.menu_button("Herramientas", |ui| {
            for (i, t) in ["Cuantizar al imán", "Humanizar", "Rasguear acordes", "Arpegiar acordes", "Unir con la siguiente (ligado)", "Subir una octava", "Bajar una octava", "Invertir en el tiempo", "Ajustar a la escala"].iter().enumerate() {
                if ui.button(*t).clicked() {
                    self.transformar(i);
                    ui.close();
                }
            }
        });
    }

    /// Las herramientas actúan sobre la selección o, si no hay, sobre todas las notas.
    pub(super) fn transformar(&mut self, cual: usize) {
        let iman = self.iman.max(1);
        let (escala, raiz) = (ESCALAS[self.pia.escala].1, self.pia.raiz);
        let largo = self.proy.patrones[self.patron].largo();
        let Some(notas) = self.proy.patrones[self.patron].notas.get_mut(self.canal) else { return };
        let sel = &self.sel_notas;
        let (mut mias, resto): (Vec<_>, Vec<_>) = notas.drain(..).enumerate().partition(|(i, _)| sel.is_empty() || sel.contains(i));
        mias.sort_by_key(|(_, n)| (n.inicio, n.tono));
        let mut mias: Vec<Nota> = mias.into_iter().map(|n| n.1).collect();
        match cual {
            0 => mias.iter_mut().for_each(|n| n.inicio = ((n.inicio + iman / 2) / iman * iman).min(largo - 1)),
            1 => {
                let mut azar = crate::motor::dsp::Azar(mias.len() as u32 * 7919 + mias.first().map_or(1, |n| n.duracion * 31 + (n.fuerza * 1000.0) as u32) + 1);
                for n in &mut mias {
                    n.inicio = (n.inicio as i32 + (azar.paso() * 3.0) as i32).clamp(0, largo as i32 - 1) as u32;
                    n.fuerza = (n.fuerza + azar.paso() * 0.12).clamp(0.05, 1.0);
                }
            }
            2 | 3 => {
                let mut i = 0;
                while i < mias.len() {
                    let ini = mias[i].inicio;
                    let n = mias[i..].iter().take_while(|x| x.inicio == ini).count();
                    if cual == 2 {
                        for (k, x) in mias[i..i + n].iter_mut().enumerate() {
                            let d = (k as u32 * 4).min(x.duracion - 1);
                            x.inicio += d;
                            x.duracion -= d;
                        }
                        i += n;
                    } else if n > 1 {
                        let acorde: Vec<Nota> = mias.drain(i..i + n).collect();
                        let dura = acorde.iter().map(|x| x.duracion).max().unwrap_or(PASO);
                        let veces = dura.div_ceil(iman).min(256);
                        for k in 0..veces {
                            let x = &acorde[k as usize % n];
                            mias.insert(i, Nota { inicio: ini + k * iman, duracion: iman, ..x.clone() });
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            4 => {
                for i in 0..mias.len() {
                    let ini = mias[i].inicio;
                    let sig = mias[i..].iter().map(|n| n.inicio).find(|t| *t > ini).unwrap_or(largo);
                    mias[i].duracion = sig.saturating_sub(ini).max(1);
                }
            }
            5 => mias.iter_mut().filter(|n| n.tono <= 115).for_each(|n| n.tono += 12),
            6 => mias.iter_mut().filter(|n| n.tono >= 12).for_each(|n| n.tono -= 12),
            7 => {
                let a = mias.iter().map(|n| n.inicio).min().unwrap_or(0);
                let b = mias.iter().map(|n| n.inicio + n.duracion).max().unwrap_or(0);
                mias.iter_mut().for_each(|n| n.inicio = a + b - n.inicio - n.duracion);
            }
            _ if !escala.is_empty() => {
                for n in &mut mias {
                    let dentro = |t: u8| escala.contains(&((t + 12 - raiz) % 12));
                    n.tono = (0..7).flat_map(|d| [n.tono.saturating_sub(d), (n.tono + d).min(127)]).find(|t| dentro(*t)).unwrap_or(n.tono);
                }
            }
            _ => self.aviso = Some(("Elige primero una escala".into(), false, 4.0)),
        }
        *notas = resto.into_iter().map(|n| n.1).collect();
        let n = notas.len();
        let todas = self.sel_notas.is_empty();
        notas.extend(mias);
        self.sel_notas = if todas { BTreeSet::new() } else { (n..notas.len()).collect() };
    }

    pub(super) fn piano(&mut self, ui: &mut Ui) {
        if self.proy.canales.is_empty() {
            ui.centered_and_justified(|ui| ui.label(RichText::new("Agrega un canal para escribir notas").color(TENUE)));
            return;
        }
        let todo = ui.available_rect_before_wrap();
        let area = Rect::from_min_max(todo.min + vec2(TECLADO, REGLA), todo.max - vec2(0.0, FUERZAS + 4.0));
        self.zonas.insert("piano", area);
        let r = ui.interact(area, ui.scope_id().with("piano"), Sense::click_and_drag());
        navegar(ui, &r, &mut self.v_piano, FILA * 128.0);
        let v = self.v_piano;
        let x_de = |t: f32| area.left() + (t - v.x) * v.zoom;
        let t_de = |x: f32| ((x - area.left()) / v.zoom + v.x).max(0.0);
        let y_de = |t: u8| area.top() + (127 - t) as f32 * FILA - v.y;
        let tono_de = |y: f32| (127 - ((y - area.top() + v.y) / FILA) as i32).clamp(0, 127) as u8;
        let largo = self.proy.patrones[self.patron].largo();
        let tinte = color(self.proy.canales[self.canal].color);
        let escala = ESCALAS[self.pia.escala].1;
        let raiz = self.pia.raiz;

        let p = ui.painter_at(area);
        let pt = ui.painter_at(Rect::from_min_max(pos2(todo.left(), area.top()), area.left_bottom()));
        for t in 0..128u8 {
            let y = y_de(t);
            if y > area.bottom() || y + FILA < area.top() {
                continue;
            }
            let mut c = if negra(t) { FONDO } else { mezcla(FONDO, PANEL, 0.75) };
            if !escala.is_empty() {
                let g = (t + 12 - raiz) % 12;
                c = if g == 0 { mezcla(FONDO, tinte, 0.2) } else if escala.contains(&g) { mezcla(FONDO, tinte, 0.09) } else { FONDO };
            }
            p.rect_filled(Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), FILA - 1.0)), 0, c);
            let tecla = Rect::from_min_size(pos2(todo.left(), y), vec2(if negra(t) { TECLADO * 0.66 } else { TECLADO - 1.0 }, FILA - 1.0));
            let suena = self.pulsadas.contains_key(&t) || self.pia.escucha == Some(t);
            pt.rect_filled(tecla, 2, if suena { tinte } else if negra(t) { Color32::from_rgb(38, 46, 50) } else { Color32::from_rgb(214, 220, 210) });
            if t % 12 == 0 {
                pt.text(tecla.right_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, format!("Do {}", t as i32 / 12 - 1), fuente(9.5), FONDO);
            }
        }
        rejilla(&p, area, &v, Some(largo));

        let rect_nota = |n: &Nota| Rect::from_min_size(pos2(x_de(n.inicio as f32), y_de(n.tono)), vec2((n.duracion as f32 * v.zoom - 1.0).max(3.0), FILA - 1.0));
        // Notas de los otros canales, apenas visibles, como guía.
        for (i, notas) in self.proy.patrones[self.patron].notas.iter().enumerate() {
            if i != self.canal {
                for n in notas {
                    p.rect_filled(rect_nota(n), 2, Color32::from_white_alpha(9));
                }
            }
        }
        for (i, n) in self.proy.patrones[self.patron].notas[self.canal].iter().enumerate() {
            let q = rect_nota(n);
            if !q.intersects(area) {
                continue;
            }
            let elegida = self.sel_notas.contains(&i);
            p.rect_filled(q, 3, mezcla(PANEL2, tinte, 0.45 + 0.55 * n.fuerza));
            if elegida {
                p.rect_stroke(q, 3, Stroke::new(1.8, TEXTO), StrokeKind::Inside);
            }
            if q.width() > 26.0 {
                texto_en(&p, q.intersect(area), NOMBRES[n.tono as usize % 12], 9.5, FONDO);
            }
        }

        // Regla y teclado.
        let regla = Rect::from_min_max(pos2(area.left(), todo.top()), area.right_top());
        let pr = ui.painter_at(regla);
        pr.rect_filled(regla, 0, PANEL2);
        for c in 0..=self.proy.patrones[self.patron].compases {
            for q in 0..4 {
                let t = c * COMPAS + q * PPN;
                if q == 0 || PPN as f32 * v.zoom > 34.0 {
                    let texto = if q == 0 { format!("{}", c + 1) } else { format!("{}.{}", c + 1, q + 1) };
                    pr.text(pos2(x_de(t as f32) + 3.0, regla.center().y), Align2::LEFT_CENTER, texto, fuente(10.0), if q == 0 { TEXTO } else { TENUE });
                }
            }
        }
        let rr = ui.interact(regla, ui.scope_id().with("regla piano"), Sense::click());
        if rr.clicked()
            && !self.cancion
            && let Some(q) = rr.interact_pointer_pos()
        {
            self.mandar(Orden::IrA((t_de(q.x) as u32 / PASO * PASO).min(largo - 1)));
        }
        let teclas = Rect::from_min_max(pos2(todo.left(), area.top()), area.left_bottom());
        let rt = ui.interact(teclas, ui.scope_id().with("teclas"), Sense::click_and_drag());
        let sobre = rt.interact_pointer_pos().filter(|q| rt.is_pointer_button_down_on() && teclas.contains(*q)).map(|q| (tono_de(q.y), 0.5 + 0.5 * ((q.x - teclas.left()) / TECLADO).clamp(0.0, 1.0)));
        if rt.is_pointer_button_down_on() {
            self.escuchar(sobre);
        }

        self.raton_piano(ui, &r, t_de, tono_de, rect_nota, largo);
        self.fuerzas(ui, Rect::from_min_max(pos2(area.left(), area.bottom() + 4.0), todo.max), x_de, tinte);
        ui.painter().text(pos2(todo.left() + 4.0, todo.bottom() - FUERZAS / 2.0), Align2::LEFT_CENTER, "Fuerza", fuente(10.5), TENUE);

        if let Arrastre::Caja(a) = self.pia.arrastre
            && let Some(b) = ui.input(|i| i.pointer.interact_pos())
        {
            let q = Rect::from_two_pos(a, b);
            p.rect(q, 0, MOSTAZA.gamma_multiply(0.12), Stroke::new(1.0, MOSTAZA), StrokeKind::Inside);
            self.sel_notas = self.proy.patrones[self.patron].notas[self.canal].iter().enumerate().filter(|(_, n)| rect_nota(n).intersects(q)).map(|(i, _)| i).collect();
        }
        // En modo canción el cursor solo tiene sentido si el patrón está sonando en ese momento.
        let pos = self.posicion();
        let local = if self.cancion {
            self.proy.clips.iter().find(|c| c.contenido == Contenido::Patron(self.patron) && (c.inicio as f32) <= pos && pos < (c.inicio + c.duracion) as f32).map(|c| (pos - c.inicio as f32 + c.desfase as f32) % largo as f32)
        } else {
            Some(pos)
        };
        if let Some(t) = local.filter(|_| self.tocando() || !self.cancion) {
            p.vline(x_de(t), area.y_range(), Stroke::new(1.5, MOSTAZA));
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.pia.soltar();
            self.escuchar(None);
        }
    }

    /// Cambia la nota de escucha: apaga la anterior y enciende la nueva.
    fn escuchar(&mut self, nueva: Option<(u8, f32)>) {
        let tono = nueva.map(|n| n.0);
        if self.pia.escucha == tono {
            return;
        }
        if let Some(t) = self.pia.escucha {
            self.mandar(Orden::NotaOff { canal: self.canal, tono: t });
        }
        if let Some((t, fuerza)) = nueva {
            self.mandar(Orden::NotaOn { canal: self.canal, tono: t, fuerza });
        }
        self.pia.escucha = tono;
    }

    fn raton_piano(&mut self, ui: &Ui, r: &Response, t_de: impl Fn(f32) -> f32, tono_de: impl Fn(f32) -> u8, rect_nota: impl Fn(&Nota) -> Rect, largo: u32) {
        let iman = self.iman.max(1);
        let (canal, patron) = (self.canal, self.patron);
        macro_rules! notas {
            () => {
                self.proy.patrones[patron].notas[canal]
            };
        }
        let borde = |n: &Nota, q: Pos2| {
            let k = rect_nota(n);
            q.x > k.right() - (k.width() * 0.3).min(7.0)
        };
        if let Some(q) = r.hover_pos()
            && let Some(n) = notas!().iter().rfind(|n| rect_nota(n).contains(q))
        {
            ui.set_cursor_icon(if borde(n, q) { CursorIcon::ResizeHorizontal } else { CursorIcon::Grab });
        }
        let (pulsado, izq, der, ctrl) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.primary_down(), i.pointer.secondary_down(), i.modifiers.command));
        let Some(q) = r.interact_pointer_pos() else { return };
        if pulsado && r.contains_pointer() {
            let tocada = notas!().iter().rposition(|n| rect_nota(n).contains(q));
            if der {
                self.pia.arrastre = Arrastre::Borrar;
            } else if izq && (ctrl || self.herramienta == Herramienta::Seleccionar) && tocada.is_none() {
                self.sel_notas.clear();
                self.pia.arrastre = Arrastre::Caja(q);
            } else if izq && let Some(i) = tocada {
                if self.herramienta == Herramienta::Cortar {
                    let n = &mut notas!()[i];
                    let t = (t_de(q.x) / iman as f32).round() as u32 * iman;
                    if t > n.inicio && t < n.inicio + n.duracion {
                        let mut b = n.clone();
                        n.duracion = t - n.inicio;
                        b.inicio = t;
                        b.duracion -= n.duracion;
                        notas!().push(b);
                    }
                    return;
                }
                if !self.sel_notas.contains(&i) {
                    self.sel_notas = [i].into();
                }
                let n = notas!()[i].clone();
                self.pia.duracion = n.duracion;
                self.escuchar(Some((n.tono, n.fuerza)));
                let originales = self.sel_notas.iter().filter_map(|k| notas!().get(*k).map(|n| (*k, n.clone()))).collect();
                self.pia.arrastre =
                    if borde(&n, q) { Arrastre::Estirar { originales, desde: t_de(q.x) } } else { Arrastre::Mover { originales, desde: (t_de(q.x), n.tono as i32), ultimo: n.tono as i32 } };
            } else if izq && self.herramienta == Herramienta::Dibujar && (t_de(q.x) as u32) < largo {
                let tono = tono_de(q.y);
                let inicio = t_de(q.x) as u32 / iman * iman;
                let base = notas!().len();
                for d in ACORDES[self.pia.acorde].1 {
                    if tono + d <= 127 {
                        notas!().push(Nota { inicio, duracion: self.pia.duracion, tono: tono + d, fuerza: 0.8 });
                    }
                }
                self.sel_notas = (base..notas!().len()).collect();
                let originales = self.sel_notas.iter().map(|k| (*k, notas!()[*k].clone())).collect();
                self.escuchar(Some((tono, 0.8)));
                self.pia.arrastre = Arrastre::Mover { originales, desde: (t_de(q.x), tono as i32), ultimo: tono as i32 };
            }
        }
        let mut suena = None;
        match &mut self.pia.arrastre {
            Arrastre::Mover { originales, desde, ultimo } => {
                let min_t = originales.iter().map(|o| o.1.inicio as i64).min().unwrap_or(0);
                let max_t = originales.iter().map(|o| o.1.inicio as i64).max().unwrap_or(0);
                let (min_n, max_n) = originales.iter().fold((127, 0), |(a, b), o| (o.1.tono.min(a), o.1.tono.max(b)));
                let dt = (((t_de(q.x) - desde.0) / iman as f32).round() * iman as f32) as i64;
                let dt = dt.clamp(-min_t, (largo as i64 - 1 - max_t).max(0));
                let dn = (tono_de(q.y) as i32 - desde.1).clamp(-(min_n as i32), 127 - max_n as i32);
                for (i, o) in originales.iter() {
                    if let Some(n) = notas!().get_mut(*i) {
                        n.inicio = (o.inicio as i64 + dt) as u32;
                        n.tono = (o.tono as i32 + dn) as u8;
                    }
                }
                if desde.1 + dn != *ultimo {
                    *ultimo = desde.1 + dn;
                    suena = Some((*ultimo as u8, 0.8));
                }
            }
            Arrastre::Estirar { originales, desde } => {
                let dt = (((t_de(q.x) - *desde) / iman as f32).round() * iman as f32) as i64;
                for (i, o) in originales.iter() {
                    if let Some(n) = notas!().get_mut(*i) {
                        n.duracion = (o.duracion as i64 + dt).max(iman.min(PASO).max(3) as i64) as u32;
                        self.pia.duracion = n.duracion;
                    }
                }
            }
            Arrastre::Borrar if der => {
                if let Some(i) = notas!().iter().rposition(|n| rect_nota(n).contains(q)) {
                    notas!().remove(i);
                    self.sel_notas.clear();
                }
            }
            _ => {}
        }
        if suena.is_some() {
            self.escuchar(suena);
        }
    }

    /// Barras de fuerza bajo las notas; se arrastran para cambiarlas.
    fn fuerzas(&mut self, ui: &mut Ui, area: Rect, x_de: impl Fn(f32) -> f32, tinte: Color32) {
        self.zonas.insert("fuerzas", area);
        let r = ui.interact(area, ui.scope_id().with("fuerzas"), Sense::click_and_drag());
        let p = ui.painter_at(area);
        p.rect_filled(area, 0, FONDO);
        let notas = &mut self.proy.patrones[self.patron].notas[self.canal];
        if let Some(q) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on()) {
            self.pia.arrastre = Arrastre::Fuerza;
            let f = ((area.bottom() - q.y) / (area.height() - 6.0)).clamp(0.02, 1.0);
            let hay = !self.sel_notas.is_empty();
            for (i, n) in notas.iter_mut().enumerate() {
                if (x_de(n.inicio as f32) + 3.0 - q.x).abs() < 7.0 && (!hay || self.sel_notas.contains(&i)) {
                    n.fuerza = f;
                }
            }
        }
        for (i, n) in notas.iter().enumerate() {
            let x = x_de(n.inicio as f32) + 3.0;
            let y = area.bottom() - n.fuerza * (area.height() - 6.0);
            let c = if self.sel_notas.contains(&i) { TEXTO } else { tinte };
            p.vline(x, Rangef::new(y, area.bottom()), Stroke::new(3.0, c.gamma_multiply(0.75)));
            p.circle_filled(pos2(x, y), 3.5, c);
        }
    }

    pub(super) fn editar_notas(&mut self, e: Edicion) {
        let pos = self.posicion() as u32;
        let largo = self.proy.patrones[self.patron].largo();
        let iman = self.iman.max(PASO);
        let Some(notas) = self.proy.patrones[self.patron].notas.get_mut(self.canal) else { return };
        if e.todo {
            self.sel_notas = (0..notas.len()).collect();
        }
        let elegidas: Vec<Nota> = self.sel_notas.iter().filter_map(|i| notas.get(*i).cloned()).collect();
        if e.copiar && !elegidas.is_empty() {
            self.copia_notas = elegidas.clone();
        }
        if e.borrar {
            let sel = std::mem::take(&mut self.sel_notas);
            let mut k = 0;
            notas.retain(|_| {
                k += 1;
                !sel.contains(&(k - 1))
            });
        }
        let nuevas = if e.duplicar { elegidas } else if e.pegar { self.copia_notas.clone() } else { return };
        let (Some(a), Some(b)) = (nuevas.iter().map(|n| n.inicio).min(), nuevas.iter().map(|n| n.inicio + n.duracion).max()) else { return };
        let destino = if e.duplicar { a + (b - a).div_ceil(PPN) * PPN } else if self.cancion { 0 } else { pos / iman * iman };
        let n = notas.len();
        notas.extend(nuevas.into_iter().map(|x| Nota { inicio: x.inicio - a + destino, ..x }).filter(|x| x.inicio < largo));
        if notas.len() == n {
            self.aviso = Some(("No cabe: agrega compases al patrón".into(), false, 4.0));
        }
        self.sel_notas = (n..notas.len()).collect();
    }
}
