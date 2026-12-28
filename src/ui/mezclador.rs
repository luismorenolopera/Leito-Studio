//! El mezclador: una tira por pista.

use super::*;

impl App {
    pub(super) fn mezclador(&mut self, ui: &mut Ui) {
        let alto = (ui.available_height() - 104.0).max(70.0);
        let mut automatizar = None;
        let hay_solo = self.proy.mezcla.iter().skip(1).any(|t| t.solo);
        ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for t in 0..PISTAS_MEZCLA {
                    let usada = t == 0 || self.proy.canales.iter().any(|c| c.pista == t) || self.proy.mezcla.iter().any(|m| m.salida == t || m.envios.iter().any(|e| e.destino == t));
                    let elegida = self.pista == t && self.foco == Foco::Pista;
                    let tinte = if t == 0 { MOSTAZA } else { self.proy.canales.iter().find(|c| c.pista == t).map_or(TENUE, |c| color(c.color)) };
                    let fondo = if elegida { RELIEVE } else if t == 0 { PANEL2 } else { mezcla(PANEL, PANEL2, 0.5) };
                    let marco = Frame::new().fill(fondo).corner_radius(5).inner_margin(5);
                    let r = marco.show(ui, |ui| {
                        ui.set_width(56.0);
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            let m = &mut self.proy.mezcla[t];
                            let (q, _) = ui.allocate_exact_size(vec2(56.0, 16.0), Sense::hover());
                            ui.painter().rect_filled(Rect::from_min_size(q.min, vec2(56.0, 2.0)), 1, tinte);
                            texto_en(ui.painter(), q, &m.nombre, 10.5, if usada { TEXTO } else { TENUE });
                            let e = deslizador(ui, &mut m.volumen, &DefParam { defecto: 0.8, ..DEF_VOLUMEN }, alto, self.niveles[t]);
                            if e.automatizar {
                                automatizar = Some(Destino::PistaVolumen(t));
                            }
                            if perilla_sola(ui, &mut m.paneo, &DEF_PANEO, tinte, 9.0, true).automatizar {
                                automatizar = Some(Destino::PistaPaneo(t));
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                ui.add_space(5.0);
                                if letra(ui, "S", m.silencio, CORAL, "Silenciar").clicked() {
                                    m.silencio = !m.silencio;
                                }
                                if t > 0 && letra(ui, "O", m.solo, MOSTAZA, "Solo esta").clicked() {
                                    m.solo = !m.solo;
                                }
                            });
                            // Un punto por ranura: se ve de un vistazo qué pistas tienen efectos.
                            let (q, _) = ui.allocate_exact_size(vec2(50.0, 7.0), Sense::hover());
                            for (k, e) in m.efectos.iter().enumerate() {
                                let c = match e {
                                    Some(e) if e.activo => VERDE,
                                    Some(_) => LINEA2,
                                    None => LINEA,
                                };
                                ui.painter().circle_filled(q.left_center() + vec2(5.0 + k as f32 * 8.0, 0.0), 2.5, c);
                            }
                        });
                    });
                    // Un clic en cualquier parte de la tira la elige, sin quitarle el clic a los controles.
                    let clic = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| r.response.rect.contains(q) && ui.clip_rect().contains(q)));
                    if clic {
                        self.pista = t;
                        self.foco = Foco::Pista;
                    }
                    if t == 0 {
                        self.zonas.insert("maestra", r.response.rect);
                        ui.add_space(6.0);
                    }
                    if hay_solo && t > 0 && !self.proy.mezcla[t].solo {
                        ui.painter().rect_filled(r.response.rect, 5, Color32::from_black_alpha(70));
                    }
                }
            });
        });
        if let Some(d) = automatizar {
            self.automatizar(d);
        }
    }
}

use crate::parametros::DefParam;
