//! Todo lo de plugins VST en pantalla: buscarlos, agregarlos y manejar sus controles.

use super::*;
use crate::vst::buscar::{self, Avance, Catalogo};
use crate::vst::{Estante, Plugin};
use crate::vst::Manija;

pub struct Estado {
    pub estante: Estante,
    pub catalogo: Catalogo,
    pub fichas: Vec<Ficha>,
    buscando: Option<(mpsc::Receiver<Avance>, String)>,
    /// La ventana principal, para que las de los plugins queden encima.
    pub duena: Manija,
    sonaba: bool,
    /// Dónde quedó el primer control en pantalla; lo usa el robot.
    pub primer_control: std::cell::Cell<Rect>,
}

impl Estado {
    pub fn nuevo(duena: Manija, leer: bool) -> Self {
        let catalogo = if leer { Catalogo::leer() } else { Catalogo::default() };
        Estado { estante: Default::default(), fichas: catalogo.fichas(), catalogo, buscando: None, duena, sonaba: false, primer_control: Rect::NOTHING.into() }
    }

    pub fn ocupado(&self) -> bool {
        self.buscando.is_some() || self.estante.ventanas_abiertas() > 0
    }
}

fn corto(ruta: &str) -> String {
    std::path::Path::new(ruta).file_name().map_or(ruta.into(), |n| n.to_string_lossy().to_string())
}

impl App {
    /// Lo que los plugins necesitan en cada cuadro.
    pub(super) fn atender_plugins(&mut self) {
        self.plug.estante.atender();
        let toca = self.tocando();
        if self.plug.sonaba && !toca {
            self.plug.estante.restaurar();
        }
        self.plug.sonaba = toca;
        let Some((r, texto)) = &mut self.plug.buscando else { return };
        for a in r.try_iter().collect::<Vec<_>>() {
            match a {
                Avance::Archivo(i, n, ruta) => *texto = format!("{} de {n}: {}", i + 1, corto(&ruta)),
                Avance::Fin(c) => {
                    if self.robot.is_none() {
                        c.guardar();
                    }
                    self.plug.fichas = c.fichas();
                    self.plug.catalogo = c;
                    self.plug.buscando = None;
                    let n = self.plug.fichas.len();
                    let mal = self.plug.catalogo.fallidos().count();
                    let mut t = match n {
                        0 => "No se encontraron plugins. Si están en otra carpeta, agrégala.".into(),
                        1 => "Un plugin encontrado".to_string(),
                        _ => format!("{n} plugins encontrados"),
                    };
                    if mal > 0 {
                        t += &format!("; {mal} archivos no se pudieron usar");
                    }
                    self.avisar(t, n == 0);
                    break;
                }
            }
        }
    }

    /// `comunes`: también las carpetas donde los instaladores los ponen.
    pub fn buscar_plugins(&mut self, todo: bool, comunes: bool) {
        if self.plug.buscando.is_none() {
            self.plug.buscando = Some((buscar::buscar(self.plug.catalogo.clone(), todo, comunes), "Buscando…".into()));
        }
    }

    pub fn fichas(&self) -> &[Ficha] {
        &self.plug.fichas
    }

    /// Un instrumento va a un canal nuevo; un efecto, a la pista elegida.
    pub fn poner_plugin(&mut self, f: &Ficha) {
        if f.instrumento {
            self.agregar(Canal::de_plugin(f.clone(), color_de(self.proy.canales.len())));
            return;
        }
        let t = if self.foco == Foco::Canal { self.proy.canales.get(self.canal).map_or(0, |c| c.pista) } else { self.pista };
        let Some(r) = self.proy.mezcla[t].efectos.iter().position(Option::is_none) else {
            return self.avisar(format!("La pista «{}» ya tiene {RANURAS} efectos", self.proy.mezcla[t].nombre), true);
        };
        self.proy.poner_efecto(t, r, Some(Efecto::de_plugin(f.clone())));
        self.pista = t;
        self.foco = Foco::Pista;
        self.avisar(format!("{} quedó en la pista «{}»", f.nombre, self.proy.mezcla[t].nombre), false);
    }

    /// Un archivo elegido o soltado a mano, sin pasar por la búsqueda.
    pub(super) fn plugin_de_archivo(&mut self, r: PathBuf) {
        let e = buscar::examinar_aparte(&r);
        if let Some(t) = &e.error {
            return self.avisar(format!("{}: {t}", corto(&r.to_string_lossy())), true);
        }
        for f in e.fichas.iter().take(1) {
            self.poner_plugin(f);
        }
        self.plug.catalogo.archivos.insert(r.to_string_lossy().to_string(), e);
        self.plug.fichas = self.plug.catalogo.fichas();
        if self.robot.is_none() {
            self.plug.catalogo.guardar();
        }
    }

    pub(super) fn lista_plugins(&mut self, ui: &mut Ui, busca: &str) {
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.plug.buscando.is_none(), Button::new("Buscar plugins")).on_hover_text("En las carpetas donde se instalan y en las que agregues").clicked() {
                // Los que fallaron pueden haberse arreglado: buscar de nuevo repite todo.
                let repetir = !self.plug.fichas.is_empty() || self.plug.catalogo.fallidos().next().is_some();
                self.buscar_plugins(repetir, true);
            }
            ui.menu_button("Más", |ui| {
                if ui.button("Agregar carpeta…").clicked()
                    && let Some(c) = rfd::FileDialog::new().pick_folder()
                {
                    if !self.plug.catalogo.carpetas.contains(&c) {
                        self.plug.catalogo.carpetas.push(c);
                    }
                    self.buscar_plugins(false, true);
                }
                if ui.button("Abrir un archivo…").clicked()
                    && let Some(r) = rfd::FileDialog::new().add_filter("Plugins VST", &["vst3", buscar::BIBLIOTECA]).pick_file()
                {
                    self.plugin_de_archivo(r);
                }
                let mut quitar = None;
                for (i, c) in self.plug.catalogo.carpetas.iter().enumerate() {
                    if ui.button(format!("Quitar {}", corto(&c.to_string_lossy()))).on_hover_text(c.to_string_lossy()).clicked() {
                        quitar = Some(i);
                    }
                }
                if let Some(i) = quitar {
                    self.plug.catalogo.carpetas.remove(i);
                    self.buscar_plugins(false, true);
                }
            });
        });
        if let Some((_, t)) = &self.plug.buscando {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.add(Label::new(RichText::new(t).size(10.5).color(TENUE)).truncate());
            });
        } else if self.plug.fichas.is_empty() {
            ui.label(RichText::new("Pulsa «Buscar plugins» para encontrar los VST2 y VST3 de 64 bits instalados. También puedes soltar un archivo de plugin sobre la ventana.").size(11.0).color(TENUE));
        } else {
            ui.label(RichText::new("+ lo pone: instrumentos en un canal, efectos en la pista elegida").size(10.0).color(TENUE));
        }
        let mut poner = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (t, inst) in [("Instrumentos", true), ("Efectos", false)] {
                let suyos: Vec<&Ficha> = self.plug.fichas.iter().filter(|f| f.instrumento == inst && (f.nombre.to_lowercase().contains(busca) || f.fabricante.to_lowercase().contains(busca))).collect();
                if suyos.is_empty() {
                    continue;
                }
                CollapsingHeader::new(RichText::new(t).strong()).default_open(true).show(ui, |ui| {
                    for f in suyos {
                        ui.horizontal(|ui| {
                            if letra(ui, "+", false, VERDE, "Agregar").clicked() {
                                poner = Some(f.clone());
                            }
                            ui.add(Label::new(&f.nombre).truncate().selectable(false)).on_hover_text(format!("{} · {} · {}\n{}", f.nombre, f.fabricante, f.formato.nombre(), f.ruta));
                        });
                    }
                });
            }
            let mal: Vec<_> = self.plug.catalogo.fallidos().collect();
            if !mal.is_empty() {
                CollapsingHeader::new(RichText::new(format!("No se pudieron usar ({})", mal.len())).color(TENUE)).show(ui, |ui| {
                    for (r, e) in mal {
                        ui.add(Label::new(RichText::new(corto(r)).size(11.0)).truncate()).on_hover_text(r);
                        ui.label(RichText::new(e).size(10.0).color(CORAL));
                    }
                });
            }
        });
        if let Some(f) = poner {
            self.poner_plugin(&f);
        }
    }

    /// Para los menús de agregar canal o efecto. Devuelve el elegido.
    pub(super) fn menu_plugins(fichas: &[Ficha], ui: &mut Ui, instrumentos: bool) -> Option<Ficha> {
        let mut elegido = None;
        ui.menu_button("Plugins VST", |ui| {
            ui.set_min_width(200.0);
            let hay = fichas.iter().filter(|f| f.instrumento == instrumentos);
            if hay.clone().next().is_none() {
                ui.label(RichText::new("Búscalos en la pestaña Plugins,\na la izquierda").color(TENUE));
            }
            ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for f in hay {
                    if ui.add(Button::new(&f.nombre).shortcut_text(f.formato.nombre())).clicked() {
                        elegido = Some(f.clone());
                        ui.close();
                    }
                }
            });
        });
        elegido
    }

    pub fn abrir_plugin(&mut self, id: u64, titulo: &str) {
        let duena = self.plug.duena;
        if let Err(e) = self.plug.estante.abrir_ventana(id, titulo, duena) {
            self.avisar(e, true);
        }
    }

    /// Hace lo que se pidió en el panel de un plugin. `destino` arma el de automatizar.
    pub(super) fn cumplir_plugin(&mut self, p: PedidoPlugin, destino: impl Fn(usize) -> Destino) {
        match p {
            PedidoPlugin::Automatizar(k) => self.automatizar(destino(k)),
            PedidoPlugin::Abrir(id, titulo) => self.abrir_plugin(id, &titulo),
            PedidoPlugin::Reintentar(id) => {
                self.plug.estante.vivos.remove(&id);
                self.enviado = None;
            }
        }
    }

    pub(super) fn fs(&self) -> f32 {
        self.audio.as_ref().map_or(exportar::FS as f32, |a| a.fs)
    }
}

pub(super) enum PedidoPlugin {
    Automatizar(usize),
    Abrir(u64, String),
    Reintentar(u64),
}

impl Estado {
    /// Los controles de un plugin en el panel derecho.
    pub(super) fn panel(&self, ui: &mut Ui, d: &DatosPlugin, fs: f32, tinte: Color32) -> Option<PedidoPlugin> {
        ui.label(RichText::new(format!("{} · {}", d.ficha.fabricante, d.ficha.formato.nombre())).size(10.5).color(TENUE));
        let p = match self.estante.vivos.get(&d.id) {
            Some(Ok(p)) => p.clone(),
            Some(Err(e)) => {
                ui.label(RichText::new(e).color(CORAL));
                ui.label(RichText::new("Sus ajustes siguen guardados en el proyecto.").size(10.5).color(TENUE));
                return ui.button("Volver a intentar").clicked().then_some(PedidoPlugin::Reintentar(d.id));
            }
            None => return None,
        };
        let mut pedido = None;
        ui.horizontal(|ui| {
            if ui.add_enabled(p.tiene_ventana(), Button::new("Abrir ventana")).clicked() {
                pedido = Some(PedidoPlugin::Abrir(d.id, d.ficha.nombre.clone()));
            }
            let l = p.latencia();
            if l > 0 {
                ui.label(RichText::new(format!("Atraso {:.0} ms", l as f32 / fs * 1000.0)).size(10.5).color(TENUE)).on_hover_text("El programa no lo compensa: esta pista suena ese tiempo más tarde");
            }
        });
        controles(ui, d.id, &p, tinte, &self.primer_control).map(PedidoPlugin::Automatizar).or(pedido)
    }
}

/// Una fila por parámetro. Solo se dibujan las visibles: hay plugins con miles.
fn controles(ui: &mut Ui, id: u64, p: &Plugin, tinte: Color32, primero: &std::cell::Cell<Rect>) -> Option<usize> {
    let lista = p.params();
    if lista.is_empty() {
        ui.label(RichText::new("No tiene parámetros para mostrar").size(10.5).color(TENUE));
        return None;
    }
    let clave = egui::Id::unique(("filtro de plugin", id));
    let mut filtro: String = ui.data(|d| d.get_temp(clave)).unwrap_or_default();
    if lista.len() > 8 {
        ui.add(TextEdit::singleline(&mut filtro).hint_text(format!("Buscar entre {} parámetros", lista.len())).desired_width(f32::INFINITY));
        ui.data_mut(|d| d.insert_temp(clave, filtro.clone()));
    }
    let filtro = filtro.to_lowercase();
    let suyos: Vec<_> = lista.iter().filter(|x| x.nombre.to_lowercase().contains(&filtro)).collect();
    let mut pedido = None;
    const ALTO: f32 = 32.0;
    ScrollArea::vertical().id_salt(("params", id)).max_height(suyos.len().min(9) as f32 * (ALTO + 3.0)).auto_shrink([false, true]).show_rows(ui, ALTO, suyos.len(), |ui, filas| {
        ui.spacing_mut().item_spacing.y = 3.0;
        for x in &suyos[filas] {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ALTO), Sense::click_and_drag());
            if x.id == lista[0].id {
                primero.set(r);
            }
            let v = p.valor(x.id).clamp(0.0, 1.0);
            let nuevo = if resp.double_clicked() {
                Some(x.defecto)
            } else if resp.dragged_by(PointerButton::Primary) || (resp.clicked() && !resp.double_clicked()) {
                resp.interact_pointer_pos().map(|q| ((q.x - r.left()) / r.width()).clamp(0.0, 1.0) as f64)
            } else {
                None
            };
            if let Some(n) = nuevo {
                let n = if x.pasos > 0 { (n * x.pasos as f64).round() / x.pasos as f64 } else { n };
                if (n - v).abs() > 1e-6 {
                    p.poner(x.id, n);
                }
            }
            resp.context_menu(|ui| {
                ui.label(RichText::new(&x.nombre).color(TENUE));
                if ui.button("Restablecer").clicked() {
                    p.poner(x.id, x.defecto);
                    ui.close();
                }
                if ui.button("Automatizar en el arreglo").clicked() {
                    pedido = Some(x.id as usize);
                    ui.close();
                }
            });
            let g = ui.painter();
            g.rect_filled(r, 3, if resp.hovered() { RELIEVE } else { FONDO });
            g.rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() - 4.0), vec2(r.width() * v as f32, 4.0)), 2, tinte);
            let mut t = p.texto(x.id, v);
            if !x.unidad.is_empty() && !t.ends_with(&x.unidad) {
                t = format!("{t} {}", x.unidad);
            }
            let valor = g.text(r.right_center() + vec2(-5.0, -2.0), Align2::RIGHT_CENTER, t, fuente(11.0), TEXTO);
            texto_en(g, Rect::from_min_max(r.min + vec2(2.0, 0.0), pos2(valor.left() - 4.0, r.bottom() - 4.0)), &x.nombre, 11.0, TENUE);
        }
    });
    pedido
}
