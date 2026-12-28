//! Panel izquierdo: sonidos incluidos y archivos de audio del computador.

use super::*;
use crate::muestras::Muestra;
use crate::parametros::TipoInstrumento;
use crate::preajustes::{CATEGORIAS, LISTA, Preajuste};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Hoja {
    #[default]
    Sonidos,
    Archivos,
    Plugins,
}

#[derive(Default)]
pub struct Estado {
    pub hoja: Hoja,
    buscar: String,
    carpeta: Option<PathBuf>,
    lista: Vec<PathBuf>,
    previas: HashMap<&'static str, Arc<Muestra>>,
}

/// WAV de una carpeta y sus subcarpetas, con tope para no recorrer un disco entero.
fn listar(carpeta: &Path) -> Vec<PathBuf> {
    let mut faltan = vec![(carpeta.to_path_buf(), 0)];
    let mut v = vec![];
    while let Some((c, nivel)) = faltan.pop() {
        let Ok(d) = std::fs::read_dir(&c) else { continue };
        for e in d.flatten() {
            let r = e.path();
            // `file_type` no sigue enlaces: así no se entra en ciclos.
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if nivel < 5 {
                    faltan.push((r, nivel + 1));
                }
            } else if r.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")) {
                v.push(r);
                if v.len() >= 3000 {
                    return v;
                }
            }
        }
    }
    v.sort();
    v
}

fn nombre(r: &Path) -> String {
    r.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string())
}

impl App {
    /// Un segundo y pico del sonido, hecho con el motor.
    fn previa(&mut self, p: &'static Preajuste) {
        let m = self.exp.previas.entry(p.nombre).or_insert_with(|| {
            let mut proy = Proyecto::vacio();
            proy.agregar_canal(p.canal([0; 3]));
            let grave = ["Bajos"].contains(&p.categoria);
            let dura = if p.categoria == "Ambientes" { COMPAS } else { PPN * 2 };
            proy.patrones[0].notas[0].push(Nota { inicio: 0, duracion: dura, tono: if grave { 36 } else { TONO_BASE }, fuerza: 0.9 });
            proy.clips.push(Clip { pista: 0, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Patron(0) });
            Arc::new(Muestra::nueva(exportar::FS as f32, exportar::renderizar(Banco::default().instantanea(&proy), None)))
        });
        let m = m.clone();
        self.mandar(Orden::Previa(m));
    }

    pub(super) fn busqueda(&self) -> &str {
        &self.exp.buscar
    }

    pub(super) fn cargar_muestra(&mut self, canal: usize, ruta: PathBuf) {
        let texto = ruta.to_string_lossy().to_string();
        match self.banco.pedir(&texto) {
            Ok(_) => {
                self.proy.canales[canal].ruta_muestra = texto;
                self.proy.canales[canal].nombre = nombre(&ruta);
            }
            Err(e) => self.avisar(e, true),
        }
    }

    pub(super) fn soltar_archivo(&mut self, r: PathBuf) {
        match r.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref() {
            Some("wav") => self.canal_de_archivo(r),
            Some("leito" | "guacha") => match Proyecto::abrir(&r) {
                Ok(p) => self.pedir(Pendiente::Reemplazar(Box::new(p), Some(r))),
                Err(e) => self.avisar(e, true),
            },
            Some("vst3" | crate::vst::buscar::BIBLIOTECA) => self.plugin_de_archivo(r),
            _ => self.avisar("Se pueden soltar archivos WAV, plugins VST y proyectos .leito", true),
        }
    }

    pub(super) fn canal_de_archivo(&mut self, r: PathBuf) {
        if let Err(e) = self.banco.pedir(&r.to_string_lossy()) {
            return self.avisar(e, true);
        }
        self.agregar(Canal::nuevo("Muestra", TipoInstrumento::Muestra, color_de(self.proy.canales.len())));
        let i = self.proy.canales.len() - 1;
        self.cargar_muestra(i, r);
        // Listo para ponerlo entero en el arreglo.
        self.pincel = Contenido::Audio(i);
    }

    pub(super) fn explorador(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (t, a) in [("Sonidos", Hoja::Sonidos), ("Archivos", Hoja::Archivos), ("Plugins", Hoja::Plugins)] {
                if ui.selectable_label(self.exp.hoja == a, t).clicked() {
                    self.exp.hoja = a;
                }
            }
        });
        let r = ui.add(TextEdit::singleline(&mut self.exp.buscar).hint_text("Buscar").desired_width(f32::INFINITY));
        self.zonas.insert("buscar", r.rect);
        let busca = self.exp.buscar.to_lowercase();
        match self.exp.hoja {
            Hoja::Sonidos => {}
            Hoja::Archivos => return self.lista_archivos(ui, &busca),
            Hoja::Plugins => return self.lista_plugins(ui, &busca),
        }
        ui.label(RichText::new("Clic escucha, + agrega un canal").size(10.0).color(TENUE));
        let (mut oir, mut agregar) = (None, None);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for cat in CATEGORIAS {
                let suyos: Vec<_> = LISTA.iter().filter(|p| p.categoria == *cat && (busca.is_empty() || p.nombre.to_lowercase().contains(&busca))).collect();
                if suyos.is_empty() {
                    continue;
                }
                CollapsingHeader::new(RichText::new(*cat).strong()).default_open(true).show(ui, |ui| {
                    for p in suyos {
                        ui.horizontal(|ui| {
                            if letra(ui, "+", false, VERDE, "Agregar como canal").clicked() {
                                agregar = Some(p);
                            }
                            if ui.add(Label::new(p.nombre).selectable(false).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                oir = Some(p);
                            }
                        });
                    }
                });
            }
        });
        if let Some(p) = oir {
            self.previa(p);
        }
        if let Some(p) = agregar {
            self.agregar(p.canal(color_de(self.proy.canales.len())));
        }
    }

    fn lista_archivos(&mut self, ui: &mut Ui, busca: &str) {
        if ui.button("Elegir carpeta con WAV…").clicked()
            && let Some(c) = rfd::FileDialog::new().pick_folder()
        {
            self.exp.lista = listar(&c);
            self.exp.carpeta = Some(c);
        }
        let Some(c) = &self.exp.carpeta else {
            ui.label(RichText::new("Elige una carpeta con tus sonidos. También puedes soltar un WAV sobre la ventana.").size(11.0).color(TENUE));
            return;
        };
        ui.label(RichText::new(format!("{} · {} archivos", c.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string()), self.exp.lista.len())).size(10.5).color(TENUE));
        let visibles: Vec<PathBuf> = self.exp.lista.iter().filter(|r| busca.is_empty() || nombre(r).to_lowercase().contains(busca)).cloned().collect();
        let (mut oir, mut agregar) = (None, None);
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, 20.0, visibles.len(), |ui, filas| {
            for r in &visibles[filas] {
                ui.horizontal(|ui| {
                    if letra(ui, "+", false, VERDE, "Agregar como canal").clicked() {
                        agregar = Some(r.clone());
                    }
                    if ui.add(Label::new(nombre(r)).truncate().selectable(false).sense(Sense::click())).on_hover_text(r.to_string_lossy()).clicked() {
                        oir = Some(r.clone());
                    }
                });
            }
        });
        if let Some(r) = oir {
            match self.banco.pedir(&r.to_string_lossy()) {
                Ok(m) => {
                    self.mandar(Orden::Previa(m));
                }
                Err(e) => self.avisar(e, true),
            }
        }
        if let Some(r) = agregar {
            self.canal_de_archivo(r);
        }
    }
}
