//! La ventana: un gato de lata con luces en la cara, su voz partida en trozos y las perillas.

use crate::habla::{BANDAS, Habla};
use crate::Controles;
use egui::{Align2, Color32, ColorImage, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, Vec2, pos2, vec2};
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::*;
use nice_plug_egui::{Frame, NiceEguiApp, baseview::HandlerError};
use std::f32::consts::PI;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

pub const ANCHO: f32 = 520.0;
pub const ALTO: f32 = 600.0;

const CINTA: Rect = Rect { min: pos2(30.0, 372.0), max: pos2(490.0, 446.0) };
const TINTA: Color32 = Color32::from_rgb(20, 27, 38);
const CLARO: Color32 = Color32::from_rgb(214, 226, 238);
const NARANJA: Color32 = Color32::from_rgb(255, 150, 60);
const APAGADA: Color32 = Color32::from_rgb(34, 46, 62);

pub struct Ventana {
    c: Arc<Controles>,
    niveles: [f32; BANDAS],
    /// Cuadros desde que se abrió, hasta 3.
    cuadro: u8,
}

/// Lo que dura lo que la ventana. Va en la memoria de egui para que se libere al cerrarla.
#[derive(Clone)]
struct Abierta {
    gui: GuiContext,
    fondo: TextureHandle,
}

fn imagen(b: &[u8]) -> ColorImage {
    let mut l = png::Decoder::new(std::io::Cursor::new(b)).read_info().unwrap();
    let mut d = vec![0; l.output_buffer_size().unwrap()];
    let i = l.next_frame(&mut d).unwrap();
    ColorImage::from_rgb([i.width as usize, i.height as usize], &d[..i.buffer_size()])
}

fn escribir(p: &egui::Painter, en: Pos2, como: Align2, t: &str, letra: f32, color: Color32) {
    p.text(en, como, t, FontId::proportional(letra), color);
}

impl Ventana {
    pub fn nueva(c: Arc<Controles>) -> Self {
        Ventana { c, niveles: [0.0; BANDAS], cuadro: 0 }
    }

    /// Los ojos y la boca, hechos de luces en el visor.
    fn cara(&mut self, p: &egui::Painter, o: Vec2, t: f32, dt: f32) {
        let k = 1.0 - (-dt / 0.045).exp();
        for (v, a) in self.niveles.iter_mut().zip(&self.c.voz.niveles) {
            let meta = (f32::from_bits(a.load(Relaxed)) * 14.0).sqrt().min(1.0);
            *v += (meta - *v) * if meta > *v { 1.0 } else { k };
        }
        let canta = self.niveles.iter().fold(0f32, |a, b| a.max(*b));
        let luz = |c: Pos2, r: f32, v: f32, color: Color32| {
            if v > 0.3 {
                p.circle_filled(c + o, r * 1.9, color.gamma_multiply(0.16 * v));
            }
            p.circle_filled(c + o, r, APAGADA.lerp_to_gamma(color, v));
        };
        // Ojos: rendijas de gato que se abren al cantar, y parpadean.
        let parpadeo = (t % 3.7) < 0.12;
        for x in [198.0, 322.0] {
            for i in -2..=2i32 {
                for j in -2..=2i32 {
                    let forma = (i.abs() + j.abs()) <= 3;
                    let pupila = i == 0 && j.abs() <= 1;
                    let v = if !forma { 0.0 } else if parpadeo { (j == 0) as u8 as f32 } else if pupila { 0.12 } else { 1.0 };
                    if forma {
                        luz(pos2(x + i as f32 * 9.5, 183.0 + j as f32 * 9.5), 3.5, v, Color32::from_rgb(120, 240, 200));
                    }
                }
            }
        }
        // Boca: cada columna es una banda de la voz, de grave a aguda desde el centro hacia los lados.
        for col in 0..BANDAS {
            let lejos = (col as f32 - 11.5).abs();
            let b = ((lejos - 0.5) * 2.0) as usize;
            let v = self.niveles[b.min(BANDAS - 1)].max(self.niveles[(b + 1).min(BANDAS - 1)]);
            // Callado, sonríe.
            let sonrisa = if canta < 0.05 { ((lejos / 11.5).powi(2) * -12.0 + 5.0, lejos < 9.0) } else { (0.0, true) };
            for f in -2..=2i32 {
                let prende = if canta < 0.05 { (f == 0 && sonrisa.1) as u8 as f32 } else { (v * 3.0 - f.abs() as f32 + 0.25).clamp(0.0, 1.0) };
                let y = 247.0 + f as f32 * 8.0 + if f == 0 { sonrisa.0 } else { 0.0 };
                luz(pos2(260.0 + (col as f32 - 11.5) * 8.4, y), 3.0, prende, NARANJA);
            }
        }
    }

    fn cinta(&self, ui: &mut egui::Ui, o: Vec2, h: &Habla) {
        let r = CINTA.translate(o);
        let p = ui.painter().with_clip_rect(r);
        let (n, dice) = (h.trozos.len(), self.c.voz.dice.load(Relaxed));
        if n == 0 {
            escribir(&p, r.center(), Align2::CENTER_CENTER, "No encontré palabras en esa voz. Prueba con más trozos.", 14.0, CLARO);
            return;
        }
        // Cada trozo ocupa según lo que dura, pero nunca tan poco que no se pueda tocar.
        let peso = |k: usize| ((h.trozos[k].fin - h.trozos[k].inicio) as f32).sqrt();
        let total: f32 = (0..n).map(peso).sum();
        let mut x = r.min.x;
        for k in 0..n {
            let w = r.width() * peso(k) / total;
            let caja = Rect::from_min_size(pos2(x, r.min.y), vec2(w, r.height())).shrink2(vec2(1.0, 0.0));
            x += w;
            let toque = ui.interact(caja, ui.scope_id().with(("trozo", k)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            if toque.clicked() {
                self.c.voz.probar.store(k as i32, Relaxed);
            }
            let suena = dice == k as i32;
            p.rect_filled(caja, 4.0, if suena { Color32::from_rgb(92, 54, 30) } else if toque.hovered() { Color32::from_rgb(48, 64, 86) } else { Color32::from_rgb(32, 43, 60) });
            let t = h.trozos[k];
            let barras = ((caja.width() / 3.0) as usize).max(1);
            let mayor = h.cuadros[t.inicio..t.fin].iter().map(|c| c.fuerza()).fold(1e-3, f32::max);
            for i in 0..barras {
                let q = &h.cuadros[t.inicio + (t.fin - t.inicio) * i / barras];
                let alto = (q.fuerza() / mayor).sqrt() * 21.0;
                let color = if suena { NARANJA } else { Color32::from_rgb(120, 240, 200).lerp_to_gamma(CLARO, q.aire) };
                let c = pos2(caja.min.x + (i as f32 + 0.5) * caja.width() / barras as f32, r.min.y + 28.0);
                p.line_segment([c - vec2(0.0, alto), c + vec2(0.0, alto)], Stroke::new(1.8, color));
            }
            if caja.width() > 13.0 {
                escribir(&p, pos2(caja.center().x, r.max.y - 11.0), Align2::CENTER_CENTER, &(k + 1).to_string(), 12.0, CLARO);
            }
        }
    }

    fn boton(&self, ui: &mut egui::Ui, r: Rect, texto: &str) -> bool {
        let toque = ui.interact(r, ui.scope_id().with(texto), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect_filled(r, 5.0, if toque.hovered() { NARANJA } else { Color32::from_rgb(58, 76, 102) });
        escribir(ui.painter(), r.center(), Align2::CENTER_CENTER, texto, 13.0, if toque.hovered() { TINTA } else { CLARO });
        toque.clicked()
    }

    fn botones(&self, ui: &mut egui::Ui, o: Vec2, h: &Habla) {
        let caja = |x: f32, w: f32| Rect::from_min_size(pos2(x, 456.0) + o, vec2(w, 26.0));
        let (ruta, corte) = self.c.voz.fuente.lock().unwrap().clone();
        if self.boton(ui, caja(30.0, 96.0), "Cargar voz…") {
            // El cuadro de archivos espera a la persona: va en otro hilo para que nada se congele.
            let c = self.c.clone();
            std::thread::spawn(move || {
                if let Some(r) = rfd::FileDialog::new().set_title("Escoge una grabación de tu voz").add_filter("Audio WAV", &["wav"]).pick_file() {
                    c.voz.cargar((r.to_string_lossy().into(), corte));
                }
            });
        }
        if !ruta.is_empty() {
            if self.boton(ui, caja(132.0, 104.0), "Voz de fábrica") {
                self.c.voz.cargar((String::new(), corte));
            }
            if self.boton(ui, caja(336.0, 74.0), "− Trozos") {
                self.c.voz.cargar((ruta.clone(), (corte - 0.1).max(0.0)));
            }
            if self.boton(ui, caja(416.0, 74.0), "+ Trozos") {
                self.c.voz.cargar((ruta.clone(), (corte + 0.1).min(1.0)));
            }
        }
        let aviso = self.c.voz.aviso.lock().unwrap().clone();
        let (texto, color) = if !aviso.is_empty() { (aviso, NARANJA) } else { (format!("{} · {} trozos. Toca uno para oírlo", h.nombre, h.trozos.len()), CLARO) };
        escribir(ui.painter(), pos2(260.0, 358.0) + o, Align2::CENTER_CENTER, &texto, 13.0, color);
    }

    fn perilla<P: Param>(&self, ui: &mut egui::Ui, c: Pos2, q: &P, set: &ParamSetter) {
        let toque = ui.interact(Rect::from_center_size(c + vec2(0.0, 6.0), vec2(56.0, 62.0)), ui.scope_id().with(q.name()), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        // Las perillas de pasos no se mueven con cambios pequeños: se guarda dónde va la mano.
        let mano = ui.scope_id().with(("mano", q.name()));
        if toque.drag_started() {
            ui.data_mut(|d| d.insert_temp(mano, q.unmodulated_normalized_value()));
            set.begin_set_parameter(q);
        }
        if toque.dragged() {
            let paso = if ui.input(|i| i.modifiers.shift) { 0.001 } else { 0.006 };
            let m = toque.drag_delta();
            let v = (ui.data(|d| d.get_temp::<f32>(mano)).unwrap_or(q.unmodulated_normalized_value()) + (m.x - m.y) * paso).clamp(0.0, 1.0);
            ui.data_mut(|d| d.insert_temp(mano, v));
            set.set_parameter_normalized(q, v);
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
        let viva = toque.hovered() || toque.dragged();
        let p = ui.painter();
        let ang = |k: f32| PI * 0.75 + k * PI * 1.5;
        let arco = |a: f32, b: f32| (0..=24).map(|i| ang(a + (b - a) * i as f32 / 24.0)).map(|g| c + Vec2::angled(g) * 18.0).collect::<Vec<_>>();
        p.add(Shape::line(arco(0.0, 1.0), Stroke::new(3.0, TINTA)));
        p.add(Shape::line(arco(0.0, v.max(0.001)), Stroke::new(3.0, NARANJA)));
        p.circle_filled(c + vec2(0.0, 1.5), 13.0, Color32::from_black_alpha(110));
        p.circle_filled(c, 13.0, if viva { Color32::from_rgb(236, 243, 250) } else { Color32::from_rgb(168, 184, 202) });
        let d = Vec2::angled(ang(v));
        p.line_segment([c + d * 4.0, c + d * 11.5], Stroke::new(3.0, TINTA));
        let texto = if viva { q.to_string() } else { q.name().to_string() };
        escribir(p, c + vec2(0.0, 30.0), Align2::CENTER_CENTER, &texto, 12.5, CLARO);
    }

    fn dibujar(&mut self, ui: &mut egui::Ui) {
        let Some(Abierta { gui, fondo }) = ui.data(|d| d.get_temp(egui::Id::NULL)) else { return };
        let o = ui.max_rect().min.to_vec2();
        let (t, dt) = ui.input(|i| (i.time as f32, i.stable_dt.min(0.1)));
        ui.painter().image(fondo.id(), Rect::from_min_size(o.to_pos2(), vec2(ANCHO, ALTO)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        let p = ui.painter().clone();
        self.cara(&p, o, t, dt);
        let h = self.c.voz.habla.lock().unwrap().clone();
        self.cinta(ui, o, &h);
        self.botones(ui, o, &h);
        let set = gui.param_setter();
        let c = self.c.clone();
        let en = |i: usize| pos2(50.0 + 60.0 * i as f32, 528.0) + o;
        self.perilla(ui, en(0), &c.palabra, &set);
        for (i, q) in [&c.velocidad, &c.cabeza, &c.deslizar, &c.grosor, &c.aire, &c.brillo, &c.volumen].into_iter().enumerate() {
            self.perilla(ui, en(i + 1), q, &set);
        }
    }
}

impl NiceEguiApp for Ventana {
    fn build(&mut self, ctx: egui::Context, gui: GuiContext, _: &mut Frame) -> Result<(), HandlerError> {
        self.cuadro = 0;
        let fondo = ctx.load_texture("fondo", imagen(include_bytes!("../arte/fondo.png")), egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, Abierta { gui, fondo }));
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut Frame) {
        self.dibujar(ui);
        // Con la pantalla ampliada, el programa no se entera del tamaño real: cambiar un punto y volver se lo avisa.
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

