//! La lista de canales con el secuenciador por pasos.

use super::*;
use crate::parametros::{DefParam, TipoInstrumento};

/// Las notas caben en la rejilla de pasos: cortas, alineadas y sin cambiar de tono.
fn son_pasos(notas: &[Nota]) -> bool {
    notas.iter().all(|n| n.inicio % PASO == 0 && n.duracion <= PASO && n.tono == TONO_BASE)
}

impl App {
    pub(super) fn barra_canales(&mut self, ui: &mut Ui) {
        let p = &mut self.proy.patrones[self.patron];
        ui.add(TextEdit::singleline(&mut p.nombre).desired_width(130.0));
        ui.color_edit_button_srgb(&mut p.color);
        ui.label(RichText::new("Compases").size(10.5).color(TENUE));
        ui.add(DragValue::new(&mut p.compases).range(1..=64).speed(0.05));
        let i = self.patron;
        if ui.button("Duplicar").on_hover_text("Copia de este patrón").clicked() {
            let mut copia = self.proy.patrones[i].clone();
            copia.nombre += " (copia)";
            self.proy.patrones.push(copia);
            self.elegir_patron(self.proy.patrones.len() - 1);
        }
        if ui.add_enabled(self.proy.patrones.len() > 1, Button::new("Borrar patrón")).clicked() {
            self.proy.borrar_patron(i);
            self.elegir_patron(i.min(self.proy.patrones.len() - 1));
            self.ajustar_seleccion();
        }
        ui.menu_button("+ Canal", |ui| {
            for t in TipoInstrumento::TODOS {
                if ui.button(t.nombre()).clicked() {
                    self.agregar(Canal::nuevo(t.nombre(), t, color_de(self.proy.canales.len())));
                    ui.close();
                }
            }
            if let Some(f) = Self::menu_plugins(self.fichas(), ui, true) {
                self.poner_plugin(&f);
            }
        });
    }

    pub fn agregar(&mut self, mut canal: Canal) {
        if self.proy.canales.len() >= MAX_CANALES {
            return self.avisar(format!("Máximo {MAX_CANALES} canales"), true);
        }
        if canal.pista == 0 {
            // A una pista del mezclador que nadie use, si queda alguna.
            let p = &self.proy;
            let libre = |t: &usize| {
                p.canales.iter().all(|c| c.pista != *t) && p.mezcla[*t].efectos.iter().all(Option::is_none) && p.mezcla.iter().all(|m| m.salida != *t && m.envios.iter().all(|e| e.destino != *t))
            };
            canal.pista = (1..PISTAS_MEZCLA).find(libre).unwrap_or(0);
        }
        let i = self.proy.agregar_canal(canal);
        self.elegir_canal(i);
        self.abajo = Abajo::Canales;
    }

    pub(super) fn canales(&mut self, ui: &mut Ui) {
        if self.proy.canales.is_empty() {
            ui.centered_and_justified(|ui| ui.label(RichText::new("Agrega un sonido desde la lista de la izquierda").color(TENUE)));
            return;
        }
        let pasos = self.proy.patrones[self.patron].largo() / PASO;
        let mut borrar = None;
        let mut duplicar = None;
        let mut automatizar = None;
        ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for i in 0..self.proy.canales.len() {
                ui.horizontal(|ui| {
                    ui.set_height(26.0);
                    let c = &mut self.proy.canales[i];
                    let tinte = color(c.color);
                    if letra(ui, "S", c.silencio, CORAL, "Silenciar").clicked() {
                        c.silencio = !c.silencio;
                    }
                    if letra(ui, "O", c.solo, MOSTAZA, "Solo este").clicked() {
                        c.solo = !c.solo;
                    }
                    if perilla_sola(ui, &mut c.paneo, &DEF_PANEO, tinte, 9.0, true).automatizar {
                        automatizar = Some(Destino::CanalPaneo(i));
                    }
                    if perilla_sola(ui, &mut c.volumen, &DEF_VOLUMEN, tinte, 9.0, true).automatizar {
                        automatizar = Some(Destino::CanalVolumen(i));
                    }
                    ui.add_sized([28.0, 18.0], DragValue::new(&mut c.pista).range(0..=PISTAS_MEZCLA - 1).speed(0.05)).on_hover_text("Pista del mezclador (0 = maestra)");
                    let nombre = c.nombre.clone();
                    let (r, resp) = ui.allocate_exact_size(vec2(132.0, 24.0), Sense::click());
                    let elegido = self.canal == i && self.foco == Foco::Canal;
                    let p = ui.painter();
                    p.rect_filled(r, 4, if elegido { mezcla(PANEL2, tinte, 0.4) } else if resp.hovered() { RELIEVE } else { PANEL2 });
                    p.rect_filled(Rect::from_min_size(r.min, vec2(4.0, r.height())), 2, tinte);
                    let nivel = self.niveles_canal[i].min(1.0).sqrt();
                    p.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0, r.bottom() - 3.0), vec2((r.width() - 10.0) * nivel, 2.0)), 0, tinte);
                    texto_en(p, r.shrink2(vec2(6.0, 0.0)), &nombre, 12.0, TEXTO);
                    if resp.clicked() {
                        self.elegir_canal(i);
                    }
                    if resp.double_clicked() {
                        self.arriba = Arriba::Piano;
                        self.centrar_piano();
                    }
                    resp.context_menu(|ui| {
                        if ui.button("Abrir en el piano").clicked() {
                            self.elegir_canal(i);
                            self.arriba = Arriba::Piano;
                            self.centrar_piano();
                            ui.close();
                        }
                        for (t, cada) in [("Llenar cada 2 pasos", 2), ("Llenar cada 4 pasos", 4)] {
                            if ui.button(t).clicked() {
                                self.proy.patrones[self.patron].notas[i] =
                                    (0..pasos).step_by(cada).map(|k| Nota { inicio: k * PASO, duracion: PASO, tono: TONO_BASE, fuerza: 0.85 }).collect();
                                ui.close();
                            }
                        }
                        if ui.button("Vaciar en este patrón").clicked() {
                            self.proy.patrones[self.patron].notas[i].clear();
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Duplicar canal").clicked() {
                            duplicar = Some(i);
                            ui.close();
                        }
                        if ui.button("Borrar canal").clicked() {
                            borrar = Some(i);
                            ui.close();
                        }
                    });
                    self.pasos(ui, i, pasos, tinte);
                });
            }
        });
        if let Some(d) = automatizar {
            self.automatizar(d);
        }
        if let Some(i) = duplicar {
            let mut c = self.proy.canales[i].clone();
            c.nombre += " 2";
            if let Some(d) = &mut c.plugin {
                // Otro plugin aparte, que arranca como está este ahora.
                if let Some(v) = self.plug.estante.vivo(d.id) {
                    d.estado = crate::modelo::Estado(v.estado().into());
                }
                d.id = id_nuevo();
            }
            self.agregar(c);
        }
        if let Some(i) = borrar {
            self.mandar(Orden::Panico);
            self.proy.borrar_canal(i);
            self.ajustar_seleccion();
        }
    }

    fn pasos(&mut self, ui: &mut Ui, canal: usize, pasos: u32, tinte: Color32) {
        const ANCHO: f32 = 21.0;
        let (r, resp) = ui.allocate_exact_size(vec2(pasos as f32 * ANCHO + (pasos / 4) as f32 * 4.0, 24.0), Sense::click_and_drag());
        if canal == 0 {
            self.zonas.insert("pasos", r);
        }
        let notas = &mut self.proy.patrones[self.patron].notas[canal];
        let sonando = self.tablero.tocando.load(Relaxed) && !self.cancion;
        let ahora = leer(&self.tablero.posicion);
        let p = ui.painter();
        if !son_pasos(notas) {
            // Tiene melodía: se muestra en pequeño y se abre en el piano.
            p.rect_filled(r, 3, FONDO);
            dibujar_notas(p, r.shrink(2.0), notas, 0.0, pasos as f32 * PASO as f32, tinte);
            if sonando {
                p.vline(r.left() + r.width() * ahora / (pasos * PASO) as f32, r.y_range(), Stroke::new(1.0, TEXTO));
            }
            if resp.on_hover_text("Clic para abrir en el piano").clicked() {
                self.elegir_canal(canal);
                self.arriba = Arriba::Piano;
                self.centrar_piano();
            }
            return;
        }
        let x_de = |k: u32| r.left() + k as f32 * ANCHO + (k / 4) as f32 * 4.0;
        for k in 0..pasos {
            let q = Rect::from_min_size(pos2(x_de(k), r.top()), vec2(ANCHO - 2.0, r.height()));
            if !ui.is_rect_visible(q) {
                continue;
            }
            let nota = notas.iter().find(|n| n.inicio == k * PASO);
            let apagado = if (k / 4) % 2 == 0 { RELIEVE } else { mezcla(RELIEVE, FONDO, 0.35) };
            let mut c = nota.map_or(apagado, |n| mezcla(apagado, tinte, 0.35 + 0.65 * n.fuerza));
            if sonando && ahora as u32 / PASO == k {
                c = mezcla(c, Color32::WHITE, 0.45);
            }
            p.rect_filled(q, 3, c);
        }
        if let Some(pos) = resp.interact_pointer_pos().filter(|q| r.contains(*q)) {
            let Some(k) = (0..pasos).find(|k| pos.x < x_de(*k) + ANCHO) else { return };
            let hay = notas.iter().position(|n| n.inicio == k * PASO);
            // Se decide al empezar: si el primer paso estaba vacío, el arrastre pinta; si no, borra.
            let id = resp.id.with("pinta");
            let (pulsado, derecho) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.secondary_down()));
            if pulsado {
                ui.data_mut(|d| d.insert_temp(id, hay.is_none() && !derecho));
            }
            let pinta = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
            if ui.input(|i| i.pointer.any_down()) {
                match (pinta, hay) {
                    (true, None) => notas.push(Nota { inicio: k * PASO, duracion: PASO, tono: TONO_BASE, fuerza: 0.85 }),
                    (false, Some(j)) => {
                        notas.remove(j);
                    }
                    _ => {}
                }
                if pulsado && pinta {
                    self.mandar(Orden::NotaOn { canal, tono: TONO_BASE, fuerza: 0.85 });
                    self.mandar(Orden::NotaOff { canal, tono: TONO_BASE });
                }
            }
        }
    }

    /// Una perilla por parámetro, agrupadas, con las automatizaciones que se pidan.
    pub(super) fn perillas(ui: &mut Ui, sal: &str, p: &mut [f32], defs: &[DefParam], grupos: &[(usize, &str)], tinte: Color32) -> Option<usize> {
        let mut pedido = None;
        for (g, (ini, t)) in grupos.iter().enumerate() {
            let fin = grupos.get(g + 1).map_or(defs.len(), |x| x.0);
            if !t.is_empty() {
                titulo(ui, t);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 4.0);
                for i in *ini..fin {
                    if parametro(ui, (sal, i), &mut p[i], &defs[i], tinte).automatizar {
                        pedido = Some(i);
                    }
                }
            });
        }
        pedido
    }
}

/// Notas en miniatura entre los pulsos `ini` y `fin`.
pub fn dibujar_notas(p: &Painter, r: Rect, notas: &[Nota], ini: f32, fin: f32, c: Color32) {
    let (min, max) = notas.iter().fold((127, 0), |(a, b), n| (n.tono.min(a), n.tono.max(b)));
    if notas.is_empty() {
        return;
    }
    let p = p.with_clip_rect(r);
    let filas = (max - min + 1).max(8) as f32;
    let alto = (r.height() / filas).clamp(1.0, 4.0);
    for n in notas {
        let x = r.left() + (n.inicio as f32 - ini) / (fin - ini) * r.width();
        let w = (n.duracion as f32 / (fin - ini) * r.width()).max(1.5);
        if x > r.right() || x + w < r.left() {
            continue;
        }
        let y = r.bottom() - (n.tono - min) as f32 / filas * r.height() - alto;
        p.rect_filled(Rect::from_min_size(pos2(x, y), vec2((w - 0.5).max(1.0), alto)), 0, c);
    }
}
