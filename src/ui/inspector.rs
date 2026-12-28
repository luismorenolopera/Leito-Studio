//! Panel derecho: los controles del canal o de la pista del mezclador que esté elegida.

use super::*;
use crate::motor::dsp::bandas_eq;
use crate::parametros::{TipoEfecto, TipoInstrumento};

impl App {
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (t, f) in [("Instrumento", Foco::Canal), ("Efectos de pista", Foco::Pista)] {
                if ui.selectable_label(self.foco == f, t).clicked() {
                    self.foco = f;
                }
            }
        });
        ui.separator();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.foco {
            Foco::Canal => self.panel_canal(ui),
            Foco::Pista => self.panel_pista(ui),
        });
    }

    fn panel_canal(&mut self, ui: &mut Ui) {
        let i = self.canal;
        let Some(c) = self.proy.canales.get_mut(i) else {
            ui.label(RichText::new("No hay canales").color(TENUE));
            return;
        };
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut c.color);
            ui.add(TextEdit::singleline(&mut c.nombre).desired_width(150.0));
            let r = ui.add(Button::new("Oír").sense(Sense::drag()));
            if r.drag_started() {
                self.audio.as_ref().ok().map(|a| a.ordenes.try_send(Orden::NotaOn { canal: i, tono: TONO_BASE, fuerza: 0.9 }));
            }
            if r.drag_stopped() {
                self.audio.as_ref().ok().map(|a| a.ordenes.try_send(Orden::NotaOff { canal: i, tono: TONO_BASE }));
            }
        });
        let tinte = color(c.color);
        let mut tipo = c.tipo;
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("tipo").width(138.0).selected_text(tipo.nombre()).show_ui(ui, |ui| {
                for t in TipoInstrumento::TODOS {
                    ui.selectable_value(&mut tipo, t, t.nombre());
                }
                if tipo == TipoInstrumento::Plugin {
                    ui.selectable_value(&mut tipo, TipoInstrumento::Plugin, TipoInstrumento::Plugin.nombre());
                }
            });
            ui.label(RichText::new("Pista").size(10.5).color(TENUE));
            ui.add(DragValue::new(&mut c.pista).range(0..=PISTAS_MEZCLA - 1).speed(0.05));
            ui.label(RichText::new("Corte").size(10.5).color(TENUE));
            ui.add(DragValue::new(&mut c.grupo_corte).range(0..=9).speed(0.05)).on_hover_text("Los canales con el mismo número se cortan entre sí (0 = ninguno)");
        });
        if tipo != c.tipo {
            let nuevo = Canal::nuevo("", tipo, c.color);
            c.tipo = tipo;
            c.p = nuevo.p;
            c.plugin = None;
            self.proy.borrar_automatizaciones(|d| matches!(d, Destino::CanalParam(k, _) if *k == i));
            return;
        }
        if let Some(d) = c.plugin.clone() {
            ui.separator();
            ui.label(RichText::new(&d.ficha.nombre).strong());
            if let Some(p) = self.plug.panel(ui, &d, self.fs(), tinte) {
                self.cumplir_plugin(p, |k| Destino::CanalParam(i, k));
            }
            return;
        }
        if tipo == TipoInstrumento::Muestra {
            self.panel_muestra(ui, i, tinte);
        }
        let c = &mut self.proy.canales[i];
        if let Some(k) = Self::perillas(ui, "canal", &mut c.p, tipo.parametros(), tipo.grupos(), tinte) {
            self.automatizar(Destino::CanalParam(i, k));
        }
    }

    fn panel_muestra(&mut self, ui: &mut Ui, i: usize, tinte: Color32) {
        if ui.button("Elegir archivo WAV…").clicked()
            && let Some(r) = rfd::FileDialog::new().add_filter("Audio WAV", &["wav"]).pick_file()
        {
            self.cargar_muestra(i, r);
        }
        let ruta = self.proy.canales[i].ruta_muestra.clone();
        if ruta.is_empty() {
            ui.label(RichText::new("También puedes soltar un WAV sobre la ventana").size(10.5).color(TENUE));
            return;
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, 70.0), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 4, FONDO);
        match self.banco.pedir(&ruta) {
            Ok(m) => {
                let n = r.width() as usize;
                for x in 0..n {
                    let (a, b) = m.resumen[x * m.resumen.len() / n];
                    p.vline(r.left() + x as f32, Rangef::new(r.center().y - b * 33.0, r.center().y - a * 33.0 + 0.5), Stroke::new(1.0, tinte));
                }
                let v = &self.proy.canales[i].p;
                for (a, b) in [(0.0, v[2]), (v[3], 1.0)] {
                    if b > a {
                        p.rect_filled(Rect::from_min_max(pos2(r.left() + a * r.width(), r.top()), pos2(r.left() + b * r.width(), r.bottom())), 0, Color32::from_black_alpha(150));
                    }
                }
                ui.label(RichText::new(format!("{:.2} s · {:.0} Hz", m.segundos(), m.fs)).size(10.5).color(TENUE));
            }
            Err(e) => {
                ui.label(RichText::new(e).color(CORAL));
            }
        }
    }

    fn panel_pista(&mut self, ui: &mut Ui) {
        let t = self.pista;
        let nombres: Vec<String> = self.proy.mezcla.iter().map(|m| m.nombre.clone()).collect();
        let m = &mut self.proy.mezcla[t];
        ui.add(TextEdit::singleline(&mut m.nombre).desired_width(190.0));
        if t > 0 {
            // Solo se ofrecen pistas de número mayor: así nunca hay un ciclo.
            ui.horizontal(|ui| {
                ui.label(RichText::new("Sale a").size(10.5).color(TENUE));
                ComboBox::from_id_salt("salida").width(120.0).selected_text(&nombres[m.salida]).show_ui(ui, |ui| {
                    for (i, n) in nombres.iter().enumerate().filter(|(i, _)| *i == 0 || *i > t) {
                        ui.selectable_value(&mut m.salida, i, n);
                    }
                });
                if t + 1 < PISTAS_MEZCLA {
                    ui.menu_button("+ Envío", |ui| {
                        for (i, n) in nombres.iter().enumerate().skip(t + 1) {
                            if m.envios.iter().all(|e| e.destino != i) && ui.button(n).clicked() {
                                m.envios.push(Envio { destino: i, nivel: 0.25 });
                                ui.close();
                            }
                        }
                    });
                }
            });
            let mut quitar = None;
            for (k, e) in m.envios.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("→ {}", nombres[e.destino])).size(11.0));
                    ui.add(Slider::new(&mut e.nivel, 0.0..=1.0).show_value(false));
                    if letra(ui, "×", false, CORAL, "Quitar envío").clicked() {
                        quitar = Some(k);
                    }
                });
            }
            if let Some(k) = quitar {
                m.envios.remove(k);
            }
        }
        ui.separator();
        let fs = self.fs();
        let mut pedido = None;
        let mut automatizar = None;
        let mut poner: Option<(usize, Option<Efecto>)> = None;
        let mut subir = None;
        for r in 0..RANURAS {
            let plugin = self.proy.mezcla[t].efectos[r].as_ref().and_then(|e| e.plugin.clone());
            let fichas = &self.plug.fichas;
            let m = &mut self.proy.mezcla[t];
            let Some(e) = &mut m.efectos[r] else {
                ui.menu_button(RichText::new(format!("{}   + Agregar efecto", r + 1)).color(TENUE), |ui| {
                    for k in TipoEfecto::TODOS {
                        if ui.button(k.nombre()).clicked() {
                            poner = Some((r, Some(Efecto::nuevo(k))));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if let Some(f) = Self::menu_plugins(fichas, ui, false) {
                        poner = Some((r, Some(Efecto::de_plugin(f))));
                    }
                });
                continue;
            };
            Frame::new().fill(PANEL2).corner_radius(5).inner_margin(6).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if letra(ui, "●", e.activo, VERDE, "Encender o apagar").clicked() {
                        e.activo = !e.activo;
                    }
                    ui.label(RichText::new(e.plugin.as_ref().map_or(e.tipo.nombre(), |d| &d.ficha.nombre)).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if letra(ui, "×", false, CORAL, "Quitar").clicked() {
                            poner = Some((r, None));
                        }
                        if r > 0 && letra(ui, "↑", false, TENUE, "Subir en la cadena").clicked() {
                            subir = Some(r);
                        }
                    });
                });
                if let Some(d) = &plugin {
                    pedido = pedido.take().or(self.plug.panel(ui, d, fs, VERDE).map(|p| (r, p)));
                    return;
                }
                if e.tipo == TipoEfecto::Ecualizador {
                    curva_eq(ui, &e.p);
                }
                if let Some(k) = Self::perillas(ui, &format!("efecto {r}"), &mut e.p, e.tipo.parametros(), &[(0, "")], VERDE) {
                    automatizar = Some(Destino::EfectoParam(t, r, k));
                }
            });
        }
        if let Some((r, p)) = pedido {
            self.cumplir_plugin(p, |k| Destino::EfectoParam(t, r, k));
        }
        if let Some((r, e)) = poner {
            self.proy.poner_efecto(t, r, e);
            self.ajustar_seleccion();
        }
        if let Some(r) = subir {
            self.proy.mezcla[t].efectos.swap(r, r - 1);
            for a in &mut self.proy.automatizaciones {
                if let Destino::EfectoParam(x, k, _) = &mut a.destino
                    && *x == t
                {
                    *k = if *k == r { r - 1 } else if *k == r - 1 { r } else { *k };
                }
            }
        }
        if let Some(d) = automatizar {
            self.automatizar(d);
        }
    }
}

/// Respuesta del ecualizador de 30 Hz a 18 kHz.
fn curva_eq(ui: &mut Ui, p: &[f32]) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 74.0), Sense::hover());
    let g = ui.painter_at(r);
    g.rect_filled(r, 3, FONDO);
    let b = bandas_eq(p, 48_000.0);
    let x_de = |f: f32| r.left() + (f / 30.0).ln() / 600f32.ln() * r.width();
    for (f, t) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] {
        g.vline(x_de(f), r.y_range(), Stroke::new(1.0, LINEA));
        g.text(pos2(x_de(f) + 2.0, r.bottom()), Align2::LEFT_BOTTOM, t, fuente(9.0), TENUE);
    }
    g.hline(r.x_range(), r.center().y, Stroke::new(1.0, LINEA2));
    let n = r.width() as usize / 2;
    let pts = (0..=n)
        .map(|i| {
            let f = 30.0 * 600f32.powf(i as f32 / n as f32);
            let d = 20.0 * b.iter().map(|k| k.respuesta(f, 48_000.0)).product::<f32>().log10();
            pos2(x_de(f), r.center().y - d / 20.0 * r.height() * 0.5)
        })
        .collect();
    g.line(pts, Stroke::new(2.0, VERDE));
}
