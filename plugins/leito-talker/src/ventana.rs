//! Interfaz visual de Leito Talker: pedal vocoder/talkbox estilo Daft Punk.

use crate::Controles;
use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::*;
use nice_plug_egui::{Frame, NiceEguiApp, baseview::HandlerError};
use std::f32::consts::PI;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

pub const ANCHO: f32 = 520.0;
pub const ALTO: f32 = 340.0;

const FONDO: Color32 = Color32::from_rgb(16, 18, 24);
const PANEL: Color32 = Color32::from_rgb(26, 30, 40);
const NEON: Color32 = Color32::from_rgb(255, 92, 58);
const CIAN: Color32 = Color32::from_rgb(84, 224, 232);
const CLARO: Color32 = Color32::from_rgb(232, 238, 245);
const SUAVE: Color32 = Color32::from_rgb(144, 156, 174);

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
        paint.circle_filled(centro, 22.0, Color32::from_rgb(38, 44, 58));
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
        p.text(pos2(rect.min.x + 26.0, rect.min.y + 24.0), Align2::LEFT_TOP, "LEITO TALKER", FontId::proportional(20.0), NEON);
        p.text(pos2(rect.min.x + 26.0, rect.min.y + 48.0), Align2::LEFT_TOP, "Talkbox / Vocoder monofónico de alta dicción", FontId::proportional(12.0), SUAVE);

        let nivel = (f32::from_bits(self.c.banco.nivel.load(Relaxed)) * 1.5).clamp(0.0, 1.0);
        let barra = Rect::from_min_size(pos2(rect.max.x - 170.0, rect.min.y + 34.0), vec2(142.0, 12.0));
        p.rect_filled(barra, CornerRadius::same(6), FONDO);
        p.rect_filled(Rect::from_min_size(barra.min, vec2(barra.width() * nivel, 12.0)), CornerRadius::same(6), NEON);

        let v = self.c.banco.voz.lock().unwrap().clone();
        let btn = Rect::from_min_size(pos2(rect.min.x + 26.0, rect.min.y + 78.0), vec2(138.0, 32.0));
        let res = ui.interact(btn, ui.scope_id().with("cargar_wav"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if res.clicked()
            && let Some(arch) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).pick_file()
        {
            let (_, corte) = self.c.banco.fuente.lock().unwrap().clone();
            self.c.banco.cargar((arch.to_string_lossy().into(), corte));
        }
        p.rect_filled(btn, CornerRadius::same(6), FONDO);
        p.rect_stroke(btn, CornerRadius::same(6), Stroke::new(1.5, CIAN), StrokeKind::Inside);
        p.text(btn.center(), Align2::CENTER_CENTER, "Cargar voz WAV...", FontId::proportional(12.0), CIAN);
        p.text(
            pos2(btn.max.x + 14.0, btn.center().y),
            Align2::LEFT_CENTER,
            format!("{} · {} sílabas", v.nombre, v.trozos.len()),
            FontId::proportional(12.5),
            CLARO,
        );

        let y1 = rect.min.y + 162.0;
        let y2 = rect.min.y + 260.0;
        let c = self.c.clone();
        self.perilla(ui, &s, &c.velocidad, pos2(rect.min.x + 85.0, y1), "Velocidad", NEON);
        self.perilla(ui, &s, &c.pecho, pos2(rect.min.x + 200.0, y1), "Pecho", NEON);
        self.perilla(ui, &s, &c.diccion, pos2(rect.min.x + 315.0, y1), "Dicción", CIAN);
        self.perilla(ui, &s, &c.formante, pos2(rect.min.x + 430.0, y1), "Formante", CIAN);

        self.perilla(ui, &s, &c.deslizar, pos2(rect.min.x + 140.0, y2), "Deslizar", CIAN);
        self.perilla(ui, &s, &c.brillo, pos2(rect.min.x + 260.0, y2), "Brillo 90s", NEON);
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
