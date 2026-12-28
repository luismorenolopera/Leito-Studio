//! La ventana: las capas dibujadas, con la boca, los ojos y los controles encima.

use crate::{Controles, Vivo};
use egui::{Align2, Color32, ColorImage, FontId, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, Vec2, pos2, vec2};
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::*;
use nice_plug_egui::{Frame, NiceEguiApp, baseview::HandlerError};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub const ANCHO: f32 = 420.0;
pub const ALTO: f32 = 640.0;

/// El panel va dos octavas, desde esta nota.
const GRAVE: f32 = 43.0;
const TABLA: Rect = Rect { min: pos2(72.0, 450.0), max: pos2(348.0, 536.0) };
const CREMA: Color32 = Color32::from_rgb(255, 226, 168);
const ORO: Color32 = Color32::from_rgb(255, 209, 102);
const AGUA: Color32 = Color32::from_rgb(95, 208, 192);

pub struct Ventana {
    c: Arc<Controles>,
    vivo: Arc<Vivo>,
    /// Boca que se ve: qué tan abierta y con qué vocal, ya suavizadas.
    boca: (f32, f32),
    /// Cuadros desde que se abrió, hasta 3.
    cuadro: u8,
}

fn imagen(b: &[u8]) -> ColorImage {
    let mut l = png::Decoder::new(std::io::Cursor::new(b)).read_info().unwrap();
    let mut d = vec![0; l.output_buffer_size().unwrap()];
    let i = l.next_frame(&mut d).unwrap();
    let t = [i.width as usize, i.height as usize];
    if i.color_type == png::ColorType::Rgb { ColorImage::from_rgb(t, &d[..i.buffer_size()]) } else { ColorImage::from_rgba_unmultiplied(t, &d[..i.buffer_size()]) }
}

/// Lo que dura lo que la ventana. Va en la memoria de egui para que se libere al cerrarla.
#[derive(Clone)]
struct Abierta {
    gui: GuiContext,
    capas: Arc<[TextureHandle; 4]>,
}

/// Medio ancho y medio alto de la boca para cada vocal, de «u» a «i».
pub fn forma(vocal: f32) -> Vec2 {
    const F: [Vec2; 5] = [vec2(5.0, 6.0), vec2(8.0, 9.5), vec2(12.5, 13.5), vec2(15.0, 8.5), vec2(17.0, 5.0)];
    let p = vocal.clamp(0.0, 1.0) * 4.0;
    let i = (p as usize).min(3);
    F[i] + (F[i + 1] - F[i]) * (p - i as f32)
}

fn ovalo(c: Pos2, r: Vec2, color: Color32) -> Shape {
    Shape::ellipse_filled(c, r, color)
}

impl Ventana {
    pub fn nueva(c: Arc<Controles>, vivo: Arc<Vivo>) -> Self {
        Ventana { c, vivo, boca: (0.0, 0.5), cuadro: 0 }
    }

    fn cara(&self, p: &egui::Painter, o: Pos2, t: f32) {
        let (abre, vocal) = self.boca;
        let en = |x: f32, y: f32| o + vec2(x, y);
        // Los ojos se cierran un momento cada cuatro segundos, y se entrecierran al cantar fuerte.
        let parpadeo = 1.0 - ((t % 4.1) - 0.08).abs().min(0.08) / 0.08;
        let cierra = parpadeo.max((abre - 0.55).max(0.0) * 0.7);
        if cierra > 0.02 {
            for x in [177.4, 242.6] {
                let r = Rect::from_min_max(en(x - 18.0, 124.0), en(x + 18.0, 126.0 + 34.0 * cierra));
                p.with_clip_rect(r.intersect(p.clip_rect())).add(ovalo(en(x, 142.7), vec2(16.0, 17.0), Color32::from_rgb(240, 140, 44)));
                if cierra > 0.9 {
                    let arco = (0..=10).map(|i| i as f32 / 10.0).map(|k| en(x - 13.0 + 26.0 * k, 143.0 + (k * PI).sin() * 7.0)).collect();
                    p.add(Shape::line(arco, Stroke::new(3.0, Color32::from_rgb(122, 52, 16))));
                }
            }
        }
        let cafe = Color32::from_rgb(122, 52, 16);
        if abre < 0.04 {
            for s in [-1.0, 1.0] {
                let arco = (0..=10).map(|i| i as f32 / 10.0).map(|k| en(210.0 + s * 24.0 * k, 190.5 + (k * PI).sin() * 8.0)).collect();
                p.add(Shape::line(arco, Stroke::new(3.4, cafe)));
            }
            return;
        }
        let f = forma(vocal);
        let r = vec2(f.x * (0.55 + 0.45 * abre), (f.y * abre.sqrt()).max(2.0));
        let c = en(210.0, 191.0 + r.y);
        p.add(ovalo(c, r + vec2(2.4, 2.4), cafe));
        p.add(ovalo(c, r, Color32::from_rgb(78, 16, 28)));
        // La lengua es la parte de abajo de la misma boca.
        let lengua = (0..=20).map(|i| PI * (0.12 + 0.76 * i as f32 / 20.0)).map(|a| c + vec2(a.cos() * r.x * 0.86, a.sin() * r.y * 0.9)).collect();
        p.add(Shape::convex_polygon(lengua, Color32::from_rgb(236, 112, 120), Stroke::NONE));
        // Los colmillos, solo si caben.
        if r.y > 6.0 && r.x > 7.5 {
            for s in [-1.0, 1.0] {
                let (x, y) = (c.x + s * r.x * 0.5, c.y - r.y * 0.82);
                p.add(Shape::convex_polygon(vec![pos2(x - 2.2, y), pos2(x + 2.2, y), pos2(x, y + 5.5)], Color32::WHITE, Stroke::NONE));
            }
        }
    }

    fn tabla(&self, ui: &mut egui::Ui, o: Vec2, set: &ParamSetter) {
        let r = TABLA.translate(o);
        let toque = ui.interact(r, ui.scope_id().with("tabla"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let apretado = toque.is_pointer_button_down_on();
        if apretado && self.vivo.mano().is_none() {
            set.begin_set_parameter(&self.c.vocal);
        }
        if apretado && let Some(q) = toque.interact_pointer_pos() {
            let k = ((q - r.min) / r.size()).clamp(Vec2::ZERO, Vec2::splat(1.0));
            self.vivo.tocar(Some(GRAVE + (k.x * 24.0).round()));
            set.set_parameter(&self.c.vocal, 1.0 - k.y);
        } else if !apretado && self.vivo.mano().is_some() {
            self.vivo.tocar(None);
            set.end_set_parameter(&self.c.vocal);
        }
        let p = ui.painter().with_clip_rect(r.expand(1.0));
        for (i, v) in ["i", "e", "a", "o", "u"].iter().enumerate() {
            p.text(r.min + vec2(9.0, 9.0 + (r.height() - 18.0) * i as f32 / 4.0), Align2::CENTER_CENTER, v, FontId::proportional(12.0), AGUA);
        }
        let mano = self.vivo.mano();
        let y = r.max.y - r.height() * if mano.is_some() { self.c.vocal.value() } else { self.boca.1 };
        let raya = Stroke::new(1.5, ORO.gamma_multiply(0.35 + 0.5 * self.boca.0));
        p.line_segment([pos2(r.min.x + 18.0, y), pos2(r.max.x, y)], raya);
        let Some(n) = mano else {
            if self.boca.0 < 0.04 {
                p.text(r.center(), Align2::CENTER_CENTER, "Arrastra aquí para que cante", FontId::proportional(14.0), CREMA);
            }
            return;
        };
        let x = r.min.x + r.width() * (n - GRAVE) / 24.0;
        p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], raya);
        // Una huella donde está el dedo.
        let c = pos2(x, y);
        p.add(ovalo(c + vec2(0.0, 3.0), vec2(7.5, 6.0), ORO));
        for (dx, dy) in [(-8.0, -3.0), (-3.0, -7.5), (3.0, -7.5), (8.0, -3.0)] {
            p.add(ovalo(c + vec2(dx, dy), vec2(2.6, 3.3), ORO));
        }
    }

    fn perilla(&self, ui: &mut egui::Ui, c: Pos2, q: &FloatParam, set: &ParamSetter) {
        let toque = ui.interact(Rect::from_center_size(c + vec2(0.0, 6.0), vec2(52.0, 62.0)), ui.scope_id().with(q.name()), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
        if toque.drag_started() {
            set.begin_set_parameter(q);
        }
        if toque.dragged() {
            let paso = if ui.input(|i| i.modifiers.shift) { 0.001 } else { 0.006 };
            let m = toque.drag_delta();
            set.set_parameter_normalized(q, (q.unmodulated_normalized_value() + (m.x - m.y) * paso).clamp(0.0, 1.0));
        }
        if toque.drag_stopped() {
            set.end_set_parameter(q);
        }
        if toque.double_clicked() {
            set.begin_set_parameter(q);
            set.set_parameter_normalized(q, q.default_normalized_value());
            set.end_set_parameter(q);
        }
        let v = q.unmodulated_normalized_value();
        let p = ui.painter();
        let ang = |k: f32| PI * 0.75 + k * PI * 1.5;
        let arco = |a: f32, b: f32, r: f32| (0..=24).map(|i| ang(a + (b - a) * i as f32 / 24.0)).map(|g| c + Vec2::angled(g) * r).collect::<Vec<_>>();
        p.circle_filled(c + vec2(0.0, 2.0), 19.0, Color32::from_black_alpha(90));
        p.circle_filled(c, 18.0, Color32::from_rgb(125, 74, 18));
        p.circle_filled(c, 16.5, Color32::from_rgb(43, 24, 20));
        p.add(Shape::line(arco(0.0, 1.0, 14.5), Stroke::new(2.5, Color32::from_rgb(92, 56, 40))));
        p.add(Shape::line(arco(0.0, v.max(0.001), 14.5), Stroke::new(2.5, AGUA)));
        p.circle_filled(c, 11.0, if toque.hovered() || toque.dragged() { Color32::from_rgb(255, 222, 140) } else { Color32::from_rgb(222, 164, 66) });
        let d = Vec2::angled(ang(v));
        p.line_segment([c + d * 3.5, c + d * 10.0], Stroke::new(2.6, Color32::from_rgb(77, 20, 32)));
        let texto = if toque.hovered() || toque.dragged() { q.to_string() } else { q.name().to_string() };
        p.text(c + vec2(0.0, 29.0), Align2::CENTER_CENTER, texto, FontId::proportional(12.0), CREMA);
    }

    fn dibujar(&mut self, ui: &mut egui::Ui) {
        let Some(Abierta { gui, capas }) = ui.data(|d| d.get_temp(egui::Id::NULL)) else { return };
        let o = ui.max_rect().min.to_vec2();
        let (t, dt) = ui.input(|i| (i.time as f32, i.stable_dt.min(0.1)));
        let (vol, vocal) = self.vivo.boca();
        let k = 1.0 - (-dt / 0.035).exp();
        self.boca.0 += (vol - self.boca.0) * k;
        self.boca.1 += (vocal - self.boca.1) * k;

        // Al cantar, la cabeza se mece un poco.
        let mece = vec2((t * 1.9).sin() * 3.0, (t * 3.8).cos() * 1.6) * self.boca.0.min(1.0);
        let todo = Rect::from_min_size(o.to_pos2(), vec2(ANCHO, ALTO));
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let p = ui.painter().clone();
        for (capa, corre) in capas.iter().zip([Vec2::ZERO, Vec2::ZERO, mece, Vec2::ZERO]) {
            p.image(capa.id(), todo.translate(corre), uv, Color32::WHITE);
            if capa.id() == capas[2].id() {
                self.cara(&p, (o + mece).to_pos2(), t);
                self.ondas(&p, (o + mece).to_pos2(), t);
            }
        }
        let set = gui.param_setter();
        self.tabla(ui, o, &set);
        let c = self.c.clone();
        for (i, q) in [&c.garganta, &c.silabas, &c.deslizar, &c.cabeza, &c.vibrato, &c.eco, &c.volumen].into_iter().enumerate() {
            self.perilla(ui, pos2(48.0 + 54.0 * i as f32, 570.0) + o, q, &set);
        }
    }

    /// Aros que salen de los audífonos cuando canta.
    fn ondas(&self, p: &egui::Painter, o: Pos2, t: f32) {
        for n in 0..3 {
            let k = (t * 0.7 + n as f32 / 3.0).fract();
            let raya = Stroke::new(2.5, AGUA.gamma_multiply((1.0 - k) * self.boca.0.min(1.0) * 0.8));
            for (x, lado) in [(114.0, PI), (306.0, 0.0)] {
                let arco = (0..=12).map(|i| lado + (i as f32 / 12.0 - 0.5) * TAU * 0.2).map(|a| o + vec2(x, 150.0) + Vec2::angled(a) * (10.0 + 34.0 * k)).collect();
                p.add(Shape::line(arco, raya));
            }
        }
    }
}

impl NiceEguiApp for Ventana {
    fn build(&mut self, ctx: egui::Context, gui: GuiContext, _: &mut Frame) -> Result<(), HandlerError> {
        self.vivo.tocar(None);
        self.cuadro = 0;
        let capas: [(&str, &[u8]); 4] = [
            ("fondo", include_bytes!("../arte/fondo.png")),
            ("cuerpo", include_bytes!("../arte/cuerpo.png")),
            ("cabeza", include_bytes!("../arte/cabeza.png")),
            ("panel", include_bytes!("../arte/panel.png")),
        ];
        let capas = Arc::new(capas.map(|(n, b)| ctx.load_texture(n, imagen(b), egui::TextureOptions::LINEAR)));
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, Abierta { gui, capas }));
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut Frame) {
        self.dibujar(ui);
        // Al abrirse, el programa cree que la ventana está al 100 %, y el aviso de que no lo está se pierde porque sale
        // antes de tiempo. Cambiar un punto y volver lo manda otra vez.
        if self.cuadro < 3 {
            self.cuadro += 1;
            if ui.ctx().pixels_per_point() != 1.0 && self.cuadro > 1 {
                let sobra = (self.cuadro == 2) as u8 as f32;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(ANCHO, ALTO + sobra)));
            }
        }
        // El dibujo ocupa el mismo hilo que la ventana del programa: a 30 por segundo le deja tiempo.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}
