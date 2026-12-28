#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Leito Studio: un estudio de música hecho en Rust.

mod ajustes;
mod conexiones;
mod demo;
mod exportar;
mod grabacion;
mod midi;
mod modelo;
mod motor;
mod muestras;
mod parametros;
mod pedalera;
mod preajustes;
#[cfg(test)]
mod pruebas;
mod ui;
mod vst;

use std::path::{Path, PathBuf};

/// Leito, el gato de la casa, con sus audífonos.
fn icono() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../recursos/leito-256.png")).expect("el ícono viene dentro del programa")
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [orden, archivo] = &args[..]
        && orden == "--examinar"
    {
        vst::buscar::proceso_aparte(Path::new(archivo));
    }
    // Sin ventana: leito-studio --exportar cancion.leito salida.wav
    if let [orden, entrada, salida] = &args[..]
        && orden == "--exportar"
    {
        // La entrada puede ser también el nombre de un ejemplo.
        let ejemplo = demo::EJEMPLOS.iter().find(|e| e.0 == entrada);
        let r = ejemplo
            .map_or_else(|| modelo::Proyecto::abrir(Path::new(entrada)), |e| Ok(e.2()))
            .and_then(|p| {
                vst::buscar::iniciar_ole();
                let plugins = vst::Estante::default().copias(&p, exportar::FS as f32)?;
                exportar::escribir_wav(Path::new(salida), &exportar::renderizar(muestras::Banco::default().con_plugins(&p, plugins), None))
            });
        if let Err(e) = r {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let robot = (args.first().map(String::as_str) == Some("--robot")).then(|| ui::robot::Robot::nuevo(PathBuf::from(args.get(1).map_or(".", String::as_str))));
    let abrir = args.first().filter(|a| !a.starts_with("--")).map(PathBuf::from);
    let opciones = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_app_id("leito-studio").with_icon(icono()).with_inner_size([1440.0, 860.0]).with_min_inner_size([1240.0, 700.0]),
        #[cfg(windows)]
        event_loop_builder: Some(Box::new(|b| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            b.with_msg_hook(|_| {
                vst::ventana::rescatar_principal();
                false
            });
        })),
        ..Default::default()
    };
    eframe::run_native("Leito Studio", opciones, Box::new(move |cc| Ok(Box::new(ui::App::nueva(cc, abrir, robot)))))
}
