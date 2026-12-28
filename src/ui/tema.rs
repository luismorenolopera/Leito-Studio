//! Colores, estilo y controles propios: perilla, deslizador vertical y medidor.

use crate::parametros::DefParam;
use eframe::egui::{self, *};

pub const FONDO: Color32 = Color32::from_rgb(16, 23, 26);
pub const PANEL: Color32 = Color32::from_rgb(24, 33, 37);
pub const PANEL2: Color32 = Color32::from_rgb(33, 45, 50);
pub const RELIEVE: Color32 = Color32::from_rgb(46, 61, 67);
pub const LINEA: Color32 = Color32::from_rgb(40, 53, 58);
pub const LINEA2: Color32 = Color32::from_rgb(62, 81, 88);
pub const TEXTO: Color32 = Color32::from_rgb(228, 232, 222);
pub const TENUE: Color32 = Color32::from_rgb(142, 160, 160);
pub const MOSTAZA: Color32 = Color32::from_rgb(242, 179, 61);
pub const CORAL: Color32 = Color32::from_rgb(236, 104, 84);
pub const VERDE: Color32 = Color32::from_rgb(72, 187, 170);

pub fn color(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn mezcla(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

pub fn fuente(t: f32) -> FontId {
    FontId::proportional(t)
}

pub fn aplicar(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, LINEA2);
        v.extreme_bg_color = FONDO;
        v.faint_bg_color = PANEL2;
        v.override_text_color = Some(TEXTO);
        v.selection.bg_fill = mezcla(PANEL2, MOSTAZA, 0.45);
        v.selection.stroke = Stroke::new(1.0, MOSTAZA);
        for (w, f) in [(&mut v.widgets.inactive, PANEL2), (&mut v.widgets.hovered, RELIEVE), (&mut v.widgets.active, LINEA2), (&mut v.widgets.open, RELIEVE)] {
            w.bg_fill = f;
            w.weak_bg_fill = f;
            w.corner_radius = CornerRadius::same(4);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINEA);
        s.spacing.item_spacing = vec2(6.0, 5.0);
        s.spacing.button_padding = vec2(8.0, 3.0);
        for t in s.text_styles.values_mut() {
            t.size = (t.size * 0.98).max(11.0);
        }
    });
}

/// Lo que se le pidió a un control además de cambiar su valor.
#[derive(Default, Clone, Copy)]
pub struct Pedido {
    pub automatizar: bool,
}

/// Arrastrar cambia, doble clic restablece, rueda afina, clic derecho abre el menú.
fn interaccion(ui: &mut Ui, r: &Response, v: &mut f32, def: &DefParam, recorrido: f32, automatizable: bool) -> Pedido {
    let mut pedido = Pedido::default();
    let id = r.id.with("arrastre");
    if r.drag_started_by(PointerButton::Primary) {
        ui.data_mut(|d| d.insert_temp(id, def.a_normal(*v)));
    }
    if r.dragged_by(PointerButton::Primary) {
        let fino = if ui.input(|i| i.modifiers.shift) { 0.15 } else { 1.0 };
        // Se acumula aparte: si no, los parámetros enteros no se moverían con pasos cortos.
        let n = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(def.a_normal(*v)) - r.drag_delta().y / recorrido * fino;
        let n = n.clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(id, n));
        *v = def.de_normal(n);
    }
    if r.double_clicked() {
        *v = def.defecto;
    }
    r.context_menu(|ui| {
        ui.label(RichText::new(format!("{}: {}", def.nombre, def.texto(*v))).color(TENUE));
        if ui.button("Restablecer").clicked() {
            *v = def.defecto;
            ui.close();
        }
        if automatizable && ui.button("Automatizar en el arreglo").clicked() {
            pedido.automatizar = true;
            ui.close();
        }
    });
    pedido
}

/// Solo el dibujo de la perilla, sin nombre. `radio` manda el tamaño.
pub fn perilla_sola(ui: &mut Ui, v: &mut f32, def: &DefParam, tinte: Color32, radio: f32, automatizable: bool) -> Pedido {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(radio * 2.0 + 4.0), Sense::click_and_drag());
    let pedido = interaccion(ui, &r, v, def, 160.0, automatizable);
    let p = ui.painter();
    let c = rect.center();
    let n = def.a_normal(*v);
    let punto = |t: f32, radio: f32| {
        let a = (135.0 + 270.0 * t).to_radians();
        c + vec2(a.cos(), a.sin()) * radio
    };
    let arco = |a: f32, b: f32| (0..=20).map(|i| punto(a + (b - a) * i as f32 / 20.0, radio)).collect::<Vec<_>>();
    p.circle_filled(c, radio - 3.0, if r.hovered() || r.dragged() { LINEA2 } else { RELIEVE });
    p.line(arco(0.0, 1.0), Stroke::new(2.0, FONDO));
    // Los controles con centro (paneo, afinación) se llenan desde el medio.
    let cero = if def.min < 0.0 && def.max > 0.0 && !def.logaritmico { def.a_normal(0.0) } else { 0.0 };
    if (n - cero).abs() > 0.004 {
        p.line(arco(cero.min(n), cero.max(n)), Stroke::new(2.5, tinte));
    }
    p.line_segment([punto(n, radio * 0.25), punto(n, radio - 4.0)], Stroke::new(2.0, TEXTO));
    if r.dragged() || r.hovered() {
        r.on_hover_text_at_pointer(format!("{}: {}", def.nombre, def.texto(*v)));
    }
    pedido
}

/// Un parámetro completo: perilla o lista, con nombre y valor.
pub fn parametro(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, v: &mut f32, def: &DefParam, tinte: Color32) -> Pedido {
    let mut pedido = Pedido::default();
    let ancho = if def.opciones.is_empty() { 62.0 } else { 96.0 };
    ui.allocate_ui_with_layout(vec2(ancho, 66.0), Layout::top_down(Align::Center), |ui| {
        ui.set_width(ancho);
        ui.spacing_mut().item_spacing.y = 1.0;
        if def.opciones.is_empty() {
            pedido = perilla_sola(ui, v, def, tinte, 15.0, true);
            ui.label(RichText::new(def.nombre).size(10.0).color(TENUE));
            ui.label(RichText::new(def.texto(*v)).size(10.0));
        } else {
            ui.add_space(9.0);
            let actual = *v as usize;
            ComboBox::from_id_salt(egui::IdSalt::new(id)).width(ancho - 8.0).selected_text(RichText::new(def.texto(*v)).size(11.0)).show_ui(ui, |ui| {
                for (i, o) in def.opciones.iter().enumerate() {
                    if ui.selectable_label(i == actual, *o).clicked() {
                        *v = i as f32;
                    }
                }
            });
            ui.label(RichText::new(def.nombre).size(10.0).color(TENUE));
        }
    });
    pedido
}

/// Control de volumen vertical con su medidor estéreo al lado.
pub fn deslizador(ui: &mut Ui, v: &mut f32, def: &DefParam, alto: f32, nivel: [f32; 2]) -> Pedido {
    let (rect, r) = ui.allocate_exact_size(vec2(44.0, alto), Sense::click_and_drag());
    let pedido = interaccion(ui, &r, v, def, alto - 22.0, true);
    let p = ui.painter();
    let carril = Rect::from_min_max(pos2(rect.left() + 11.0, rect.top() + 11.0), pos2(rect.left() + 14.0, rect.bottom() - 11.0));
    p.rect_filled(carril, 1, FONDO);
    let y_de = |n: f32| carril.bottom() - carril.height() * n;
    let cero = y_de(def.a_normal(0.8));
    p.line_segment([pos2(rect.left() + 3.0, cero), pos2(rect.left() + 22.0, cero)], Stroke::new(1.0, LINEA2));
    let boton = Rect::from_center_size(pos2(carril.center().x, y_de(def.a_normal(*v))), vec2(20.0, 12.0));
    p.rect_filled(boton, 3, if r.hovered() || r.dragged() { TEXTO } else { Color32::from_rgb(190, 200, 194) });
    p.line_segment([boton.left_center() + vec2(3.0, 0.0), boton.right_center() - vec2(3.0, 0.0)], Stroke::new(1.5, FONDO));
    for (i, n) in nivel.iter().enumerate() {
        medidor(p, Rect::from_min_size(pos2(rect.left() + 27.0 + i as f32 * 7.0, rect.top() + 4.0), vec2(6.0, alto - 8.0)), *n);
    }
    if r.dragged() || r.hovered() {
        let ganancia = 40.0 * (*v / 0.8).max(1e-4).log10();
        r.on_hover_text_at_pointer(if *v < 0.005 { "Sin volumen".into() } else { format!("{ganancia:+.1} dB") });
    }
    pedido
}

/// Barra de nivel de -54 a +3 dB.
pub fn medidor(p: &Painter, r: Rect, nivel: f32) {
    p.rect_filled(r, 1, FONDO);
    let n = |d: f32| ((d + 54.0) / 57.0).clamp(0.0, 1.0);
    let lleno = n(20.0 * nivel.max(1e-5).log10());
    for (a, b, c) in [(0.0, n(-12.0), VERDE), (n(-12.0), n(-1.0), MOSTAZA), (n(-1.0), 1.0, CORAL)] {
        let b = b.min(lleno);
        if b > a {
            p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - r.height() * b), pos2(r.right(), r.bottom() - r.height() * a)), 0, c);
        }
    }
}

/// Botón cuadrado pequeño con una letra, encendido o apagado.
pub fn letra(ui: &mut Ui, texto: &str, encendido: bool, tinte: Color32, ayuda: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(20.0, 18.0), Sense::click());
    let fondo = if encendido { tinte } else if r.hovered() { LINEA2 } else { RELIEVE };
    ui.painter().rect_filled(rect, 3, fondo);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, texto, fuente(11.0), if encendido { FONDO } else { TENUE });
    r.on_hover_text(ayuda)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icono {
    Tocar,
    Parar,
    Grabar,
    Metronomo,
    Deshacer,
    Rehacer,
    Lapiz,
    Marco,
    Tijera,
}

/// Botón con un icono dibujado, para no depender de que la fuente lo tenga.
pub fn icono(ui: &mut Ui, cual: Icono, activo: bool, tinte: Color32, ayuda: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(30.0, 26.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 5, if activo { mezcla(PANEL2, tinte, 0.35) } else if r.hovered() { RELIEVE } else { PANEL2 });
    let c = rect.center();
    let col = if activo { tinte } else { TEXTO };
    let t = Stroke::new(1.8, col);
    match cual {
        Icono::Tocar => {
            p.add(Shape::convex_polygon(vec![c + vec2(-5.0, -7.0), c + vec2(7.0, 0.0), c + vec2(-5.0, 7.0)], col, Stroke::NONE));
        }
        Icono::Parar => {
            p.rect_filled(Rect::from_center_size(c, Vec2::splat(11.0)), 1, col);
        }
        Icono::Grabar => {
            p.circle_filled(c, 6.0, if activo { tinte } else { CORAL });
        }
        Icono::Metronomo => {
            p.add(Shape::closed_line(vec![c + vec2(-3.0, -7.0), c + vec2(3.0, -7.0), c + vec2(6.5, 7.0), c + vec2(-6.5, 7.0)], t));
            p.line_segment([c + vec2(0.0, 4.0), c + vec2(5.0, -6.0)], t);
        }
        Icono::Deshacer | Icono::Rehacer => {
            let s = if cual == Icono::Deshacer { 1.0 } else { -1.0 };
            let arco: Vec<_> = (0..=10)
                .map(|i| {
                    let a = (180.0 + 200.0 * i as f32 / 10.0_f32).to_radians();
                    c + vec2(a.cos() * 6.0 * s, a.sin() * 5.5 + 2.0)
                })
                .collect();
            let q = arco[0];
            p.line(arco, t);
            p.line(vec![q + vec2(-3.5 * s, -3.5), q, q + vec2(4.0 * s, -2.5)], t);
        }
        Icono::Lapiz => {
            p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], Stroke::new(3.5, col));
            p.line_segment([c + vec2(-7.0, 7.0), c + vec2(-4.0, 4.0)], Stroke::new(1.5, col));
        }
        Icono::Marco => {
            p.extend(Shape::dashed_line(
                &[c + vec2(-7.0, -6.0), c + vec2(7.0, -6.0), c + vec2(7.0, 6.0), c + vec2(-7.0, 6.0), c + vec2(-7.0, -6.0)],
                t,
                3.0,
                2.0,
            ));
        }
        Icono::Tijera => {
            p.line_segment([c + vec2(-3.0, 3.0), c + vec2(5.0, -7.0)], t);
            p.line_segment([c + vec2(3.0, 3.0), c + vec2(-5.0, -7.0)], t);
            p.circle_stroke(c + vec2(-4.0, 5.0), 2.4, t);
            p.circle_stroke(c + vec2(4.0, 5.0), 2.4, t);
        }
    }
    r.on_hover_text(ayuda)
}

/// Texto recortado al ancho disponible.
pub fn texto_en(p: &Painter, r: Rect, texto: &str, t: f32, c: Color32) {
    p.with_clip_rect(r).text(r.left_center() + vec2(3.0, 0.0), Align2::LEFT_CENTER, texto, fuente(t), c);
}

pub fn titulo(ui: &mut Ui, texto: &str) {
    ui.add_space(3.0);
    ui.label(RichText::new(texto).size(11.0).strong().color(MOSTAZA));
}
