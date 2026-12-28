//! Interfaz visual de Leito Funk: panel disco-funk años 70 con selector de modo y perillas.

use crate::Controles;
use crate::dsp::MODOS;
use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::*;
use nice_plug_egui::{Frame, NiceEguiApp, baseview::HandlerError};
use std::f32::consts::PI;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

pub const ANCHO: f32 = 520.0;
pub const ALTO: f32 = 340.0;

const FONDO: Color32 = Color32::from_rgb(20, 18, 26);
const PANEL: Color32 = Color32::from_rgb(32, 28, 42);
const DORADO: Color32 = Color32::from_rgb(245, 184, 65);
const TURQUESA: Color32 = Color32::from_rgb(76, 214, 196);
const CLARO: Color32 = Color32::from_rgb(236, 232, 224);
const SUAVE: Color32 = Color32::from_rgb(154, 148, 168);

pub struct Ventana {
    c: Arc<Controles>,
    cuadro: u8,
}

#[derive(Clone)]
struct Abierta {
    gui: GuiContext,
}

impl Ventana {
    pub fn nueva(c: Arc<Controles>) -> Self {
        Ventana { c, cuadro: 0 }
    }

    fn perilla(&self, ui: &mut egui::Ui, s: &ParamSetter, p: &FloatParam, centro: Pos2, nombre: &str, color: Color32) {
        let r = Rect::from_center_size(centro, vec2(58.0, 58.0));
        let res = ui.interact(r, ui.scope_id().with(nombre), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        let mano = ui.scope_id().with(("mano", nombre));
        if res.drag_started() {
            ui.data_mut(|d| d.insert_temp(mano, p.unmodulated_normalized_value()));
            s.begin_set_parameter(p);
        }
        if res.dragged() {
            let paso = if ui.input(|i| i.modifiers.shift) { 0.001 } else { 0.006 };
            let m = res.drag_delta();
            let v = (ui.data(|d| d.get_temp::<f32>(mano)).unwrap_or(p.unmodulated_normalized_value()) + (m.x - m.y) * paso).clamp(0.0, 1.0);
            ui.data_mut(|d| d.insert_temp(mano, v));
            s.set_parameter_normalized(p, v);
        }
        if res.drag_stopped() {
            s.end_set_parameter(p);
        }
        if res.double_clicked() {
            s.begin_set_parameter(p);
            s.set_parameter_normalized(p, p.default_normalized_value());
            s.end_set_parameter(p);
        }
        let v = p.unmodulated_normalized_value();
        let paint = ui.painter();
        paint.circle_filled(centro, 22.0, Color32::from_rgb(44, 39, 58));
        paint.circle_stroke(centro, 22.0, Stroke::new(2.0, color.gamma_multiply(0.55)));
        let ang = PI * 0.75 + v * PI * 1.5;
        let punta = centro + vec2(ang.cos(), ang.sin()) * 16.0;
        paint.line_segment([centro, punta], Stroke::new(3.0, color));
        paint.text(centro + vec2(0.0, 32.0), Align2::CENTER_TOP, nombre, FontId::proportional(12.0), CLARO);
        paint.text(centro + vec2(0.0, 46.0), Align2::CENTER_TOP, p.to_string(), FontId::proportional(11.0), SUAVE);
    }

    fn dibujar(&mut self, ui: &mut egui::Ui) {
        let Some(Abierta { gui }) = ui.data(|d| d.get_temp(egui::Id::NULL)) else {
            return;
        };
        let s = gui.param_setter();
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(rect, CornerRadius::ZERO, FONDO);
        p.rect_filled(rect.shrink(10.0), CornerRadius::same(12), PANEL);
        p.text(pos2(rect.min.x + 26.0, rect.min.y + 24.0), Align2::LEFT_TOP, "LEITO FUNK 70s", FontId::proportional(20.0), DORADO);
        p.text(pos2(rect.min.x + 26.0, rect.min.y + 48.0), Align2::LEFT_TOP, "Teclas disco, clavinet wah, metales y talkbox", FontId::proportional(12.0), SUAVE);

        let nivel = (f32::from_bits(self.c.vivo.nivel.load(Relaxed)) * 1.8).clamp(0.0, 1.0);
        let wah = f32::from_bits(self.c.vivo.wah.load(Relaxed)).clamp(0.0, 1.0);
        let barra = Rect::from_min_size(pos2(rect.max.x - 165.0, rect.min.y + 28.0), vec2(138.0, 10.0));
        p.rect_filled(barra, CornerRadius::same(5), FONDO);
        p.rect_filled(Rect::from_min_size(barra.min, vec2(barra.width() * nivel, 10.0)), CornerRadius::same(5), DORADO);
        let barra2 = barra.translate(vec2(0.0, 16.0));
        p.rect_filled(barra2, CornerRadius::same(5), FONDO);
        p.rect_filled(Rect::from_min_size(barra2.min, vec2(barra2.width() * wah, 10.0)), CornerRadius::same(5), TURQUESA);

        let modo_actual = self.c.modo.value() as usize;
        let ancho_btn = (rect.width() - 68.0) / 4.0;
        for (i, titulo) in MODOS.iter().enumerate() {
            let r = Rect::from_min_size(pos2(rect.min.x + 22.0 + i as f32 * (ancho_btn + 8.0), rect.min.y + 78.0), vec2(ancho_btn, 36.0));
            let res = ui.interact(r, ui.scope_id().with(("modo", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            if res.clicked() {
                s.begin_set_parameter(&self.c.modo);
                s.set_parameter(&self.c.modo, i as i32);
                s.end_set_parameter(&self.c.modo);
            }
            let activo = modo_actual == i;
            p.rect_filled(r, CornerRadius::same(8), if activo { DORADO } else { FONDO });
            p.rect_stroke(r, CornerRadius::same(8), Stroke::new(1.5, if activo { DORADO } else { SUAVE }), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, *titulo, FontId::proportional(12.5), if activo { FONDO } else { CLARO });
        }

        let y1 = rect.min.y + 162.0;
        let y2 = rect.min.y + 260.0;
        let c = self.c.clone();
        self.perilla(ui, &s, &c.brillo, pos2(rect.min.x + 85.0, y1), "Brillo", DORADO);
        self.perilla(ui, &s, &c.wah, pos2(rect.min.x + 200.0, y1), "Wah / Vocal", TURQUESA);
        self.perilla(ui, &s, &c.mordida, pos2(rect.min.x + 315.0, y1), "Mordida", DORADO);
        self.perilla(ui, &s, &c.cuerpo, pos2(rect.min.x + 430.0, y1), "Cuerpo", DORADO);

        self.perilla(ui, &s, &c.tremolo, pos2(rect.min.x + 140.0, y2), "Trémolo", TURQUESA);
        self.perilla(ui, &s, &c.deslizar, pos2(rect.min.x + 260.0, y2), "Deslizar", TURQUESA);
        self.perilla(ui, &s, &c.volumen, pos2(rect.min.x + 380.0, y2), "Volumen", CLARO);
    }
}

impl NiceEguiApp for Ventana {
    fn build(&mut self, ctx: egui::Context, gui: GuiContext, _: &mut Frame) -> Result<(), HandlerError> {
        self.cuadro = 0;
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, Abierta { gui }));
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut Frame) {
        self.dibujar(ui);
        if self.cuadro < 3 {
            self.cuadro += 1;
            if ui.ctx().pixels_per_point() != 1.0 && self.cuadro > 1 {
                let sobra = (self.cuadro == 2) as u8 as f32;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(ANCHO, ALTO + sobra)));
            }
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}
