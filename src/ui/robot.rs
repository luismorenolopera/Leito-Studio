//! Prueba la interfaz de verdad: mueve el ratón y el teclado dentro del programa, toma capturas
//! y comprueba el resultado. Se usa con `leito-studio --robot CARPETA`.

use super::*;

enum Paso {
    Espera(u32),
    /// Espera de reloj, no de cuadros.
    Segundos(f32),
    Hacer(fn(&mut App)),
    /// Pulsa, se mueve y suelta. La función calcula los puntos con la pantalla ya dibujada.
    Arrastrar(fn(&App) -> (Pos2, Pos2), PointerButton, Modifiers),
    Mover(fn(&App) -> Pos2),
    Tecla(Key, Modifiers),
    Texto(&'static str),
    Tamano(f32, f32),
    Foto(&'static str),
    Comprobar(&'static str, fn(&App) -> bool),
}

thread_local! {
    /// Desde cuándo se cuentan los cuadros y cuántos van.
    static RITMO: std::cell::Cell<Option<(std::time::Instant, u32)>> = const { std::cell::Cell::new(None) };
}

pub struct Robot {
    carpeta: PathBuf,
    pasos: std::collections::VecDeque<Paso>,
    pendientes: std::collections::VecDeque<Vec<Event>>,
    espera: u32,
    hasta: Option<std::time::Instant>,
    fallos: u32,
    modificadores: Modifiers,
}

fn en_piano(a: &App, paso: f32, tono: u8) -> Pos2 {
    let r = a.zonas["piano"];
    pos2(r.left() + (paso * PASO as f32 - a.v_piano.x) * a.v_piano.zoom, r.top() + (127.5 - tono as f32) * 13.0 - a.v_piano.y)
}

fn en_arreglo(a: &App, compas: f32, pista: usize) -> Pos2 {
    let r = a.zonas["arreglo"];
    pos2(r.left() + (compas * COMPAS as f32 - a.v_arreglo.x) * a.v_arreglo.zoom, r.top() + (pista as f32 + 0.5) * 40.0 - a.v_arreglo.y)
}

fn en_paso(a: &App, k: f32) -> Pos2 {
    let r = a.zonas["pasos"];
    pos2(r.left() + k * 21.0 + (k / 4.0).floor() * 4.0 + 9.0, r.center().y)
}

fn notas(a: &App) -> &Vec<Nota> {
    &a.proy.patrones[a.patron].notas[a.canal]
}

impl Robot {
    pub fn nuevo(carpeta: PathBuf) -> Self {
        use Paso::*;
        use PointerButton::{Primary as Izq, Secondary as Der};
        const NO: Modifiers = Modifiers::NONE;
        const CTRL: Modifiers = Modifiers::COMMAND;
        let clic = |f: fn(&App) -> (Pos2, Pos2), b| Arrastrar(f, b, NO);
        let pasos = vec![
            Espera(20),
            Foto("1-arreglo"),
            Hacer(|a| {
                a.mandar(Orden::IrA(13 * COMPAS));
            }),
            clic(|a| (a.zonas["tocar"].center(), a.zonas["tocar"].center()), Izq),
            Espera(150),
            Comprobar("la canción avanza", |a| a.tocando() && a.posicion() > 13.2 * COMPAS as f32),
            Comprobar("sale sonido por la maestra", |a| a.niveles[0][0] > 0.05),
            Hacer(|a| {
                a.abajo = Abajo::Mezclador;
                a.pista = 4;
                a.foco = Foco::Pista;
            }),
            Espera(20),
            Foto("2-mezclador"),
            Tecla(Key::Space, NO),
            Espera(12),
            Comprobar("la barra espaciadora para", |a| !a.tocando()),
            clic(|a| (a.zonas["maestra"].center_top() + vec2(0.0, 12.0), a.zonas["maestra"].center_top() + vec2(0.0, 12.0)), Izq),
            Comprobar("un clic elige la maestra", |a| a.pista == 0 && a.foco == Foco::Pista),
            Espera(8),
            Foto("3-maestra"),
            Tecla(Key::F7, NO),
            Hacer(|a| {
                a.elegir_patron(7);
                a.elegir_canal(10);
                a.centrar_piano();
                a.pia.escala = 2;
                a.pia.raiz = 9;
                a.abajo = Abajo::Canales;
            }),
            Espera(8),
            Foto("4-piano"),
            // Archivo → Ejemplos → el último de la lista.
            clic(|a| (a.zonas["archivo"].center(), a.zonas["archivo"].center()), Izq),
            Mover(|a| a.zonas["ejemplos"].center()),
            Espera(20),
            Mover(|a| a.zonas["ultimo ejemplo"].center()),
            Espera(8),
            Foto("0-ejemplos"),
            clic(|a| (a.zonas["ultimo ejemplo"].center(), a.zonas["ultimo ejemplo"].center()), Izq),
            Comprobar("el submenú abre el ejemplo", |a| a.proy.nombre == demo::EJEMPLOS.last().unwrap().0),
            Espera(8),
            Comprobar("y sus plugins quedan abiertos, si están instalados", |a| a.proy.plugins().any(|d| !std::path::Path::new(&d.ficha.ruta).exists()) || a.plug.estante.vivos.values().flatten().count() == a.proy.plugins().count()),
            Hacer(|a| {
                a.mandar(Orden::IrA(32 * COMPAS));
                a.alternar();
            }),
            Segundos(4.0),
            Comprobar("suena sin ahogar el procesador", |a| {
                let c = leer(&a.tablero.carga);
                println!("      carga {:.0}%, nivel {:.2}", c * 100.0, a.niveles[0][0]);
                a.niveles[0][0] > 0.05 && c < 0.7
            }),
            Foto("0-ultimo-ejemplo"),
            // Con la ventana de un plugin abierta, la principal se sigue dibujando.
            Hacer(|a| {
                if !a.tocando() {
                    a.mandar(Orden::IrA(32 * COMPAS));
                    a.alternar();
                }
                let d = a.proy.plugins().next().map(|d| (d.id, d.ficha.nombre.clone()));
                if let Some((id, n)) = d.filter(|d| a.plug.estante.vivo(d.0).is_some()) {
                    a.abrir_plugin(id, &n);
                }
            }),
            Segundos(1.0),
            Hacer(|_| RITMO.set(Some((std::time::Instant::now(), 0)))),
            Segundos(3.0),
            Comprobar("con la ventana de un plugin abierta el programa se sigue dibujando", |_| {
                let (t, n) = RITMO.take().unwrap();
                let r = n as f32 / t.elapsed().as_secs_f32();
                println!("      {r:.0} cuadros por segundo");
                r > 10.0
            }),
            Comprobar("la ventana del plugin se ve entera", |a| a.plug.estante.ventanas_enteras()),
            // Un proyecto nuevo, hecho a mano.
            Hacer(|a| {
                a.reemplazar(demo::plantilla(), None);
                a.poner_modo(false);
                a.pia = Default::default();
                a.v_piano = Vista { x: 0.0, y: 700.0, zoom: 1.2 };
            }),
            Espera(8),
            clic(|a| (en_paso(a, 0.0), en_paso(a, 3.0)), Izq),
            Comprobar("arrastrar pinta cuatro pasos", |a| a.proy.patrones[0].notas[0].len() == 4),
            clic(|a| (en_paso(a, 1.0), en_paso(a, 1.0)), Izq),
            Comprobar("otro clic borra el paso", |a| a.proy.patrones[0].notas[0].iter().map(|n| n.inicio).eq([0, 2 * PASO, 3 * PASO])),
            clic(|a| (en_paso(a, 3.0), en_paso(a, 3.0)), Der),
            Comprobar("el clic derecho borra", |a| a.proy.patrones[0].notas[0].len() == 2),
            Tecla(Key::Z, CTRL),
            Comprobar("Ctrl+Z deshace un solo cambio", |a| a.proy.patrones[0].notas[0].len() == 3),
            Hacer(|a| {
                a.elegir_canal(5);
                a.arriba = Arriba::Piano;
            }),
            Espera(5),
            clic(|a| (en_piano(a, 0.5, 64), en_piano(a, 0.5, 64)), Izq),
            Comprobar("un clic pone una nota", |a| notas(a).len() == 1 && notas(a)[0] == Nota { inicio: 0, duracion: PASO, tono: 64, fuerza: 0.8 }),
            clic(|a| (en_piano(a, 0.95, 64), en_piano(a, 3.95, 64)), Izq),
            Comprobar("el borde la alarga", |a| notas(a)[0].duracion == 4 * PASO),
            clic(|a| (en_piano(a, 1.0, 64), en_piano(a, 5.0, 67)), Izq),
            Comprobar("arrastrar la mueve", |a| (notas(a)[0].inicio, notas(a)[0].tono) == (4 * PASO, 67)),
            Hacer(|a| a.pia.acorde = 2),
            clic(|a| (en_piano(a, 8.5, 57), en_piano(a, 8.5, 57)), Izq),
            Comprobar("el acorde menor pone tres notas", |a| notas(a)[1..].iter().map(|n| n.tono).eq([57, 60, 64])),
            clic(|a| (a.zonas["fuerzas"].left_top() + vec2(8.0 * PASO as f32 * a.v_piano.zoom + 3.0, 40.0), a.zonas["fuerzas"].left_top() + vec2(8.0 * PASO as f32 * a.v_piano.zoom + 3.0, 40.0)), Izq),
            Comprobar("la fuerza se ajusta abajo", |a| notas(a)[1].fuerza < 0.5 && notas(a)[0].fuerza == 0.8),
            Tecla(Key::D, CTRL),
            Comprobar("Ctrl+D duplica la selección", |a| notas(a).len() == 7),
            Arrastrar(|a| (en_piano(a, 8.3, 54), en_piano(a, 15.5, 70)), Izq, CTRL),
            Comprobar("Ctrl y arrastrar selecciona", |a| a.sel_notas.len() == 6),
            Hacer(|a| a.transformar(3)),
            Comprobar("arpegiar reparte los acordes", |a| notas(a).iter().filter(|n| n.inicio == 9 * PASO).count() == 1),
            Espera(5),
            Foto("5-piano-hecho-a-mano"),
            Tecla(Key::Delete, NO),
            Comprobar("Suprimir borra la selección", |a| notas(a).len() == 1),
            // Arreglo.
            Hacer(|a| {
                a.arriba = Arriba::Arreglo;
                a.v_arreglo = Vista { x: 0.0, y: 0.0, zoom: 0.2 };
            }),
            Espera(5),
            clic(|a| (en_arreglo(a, 1.3, 0), en_arreglo(a, 1.3, 0)), Izq),
            Comprobar("un clic pone el patrón en su compás", |a| a.proy.clips.len() == 1 && a.proy.clips[0].inicio == COMPAS && a.proy.clips[0].duracion == COMPAS),
            clic(|a| (en_arreglo(a, 1.96, 0), en_arreglo(a, 3.96, 0)), Izq),
            Comprobar("el clip se estira", |a| a.proy.clips[0].duracion == 3 * COMPAS),
            clic(|a| (en_arreglo(a, 1.5, 0), en_arreglo(a, 0.5, 2)), Izq),
            Comprobar("el clip se mueve", |a| (a.proy.clips[0].inicio, a.proy.clips[0].pista) == (0, 2)),
            Hacer(|a| a.herramienta = Herramienta::Cortar),
            clic(|a| (en_arreglo(a, 2.01, 2), en_arreglo(a, 2.01, 2)), Izq),
            Comprobar("la tijera lo parte", |a| a.proy.clips.len() == 2 && a.proy.clips[1].desfase == 2 * COMPAS),
            Hacer(|a| {
                a.herramienta = Herramienta::Dibujar;
                a.automatizar(Destino::CanalVolumen(5));
            }),
            Comprobar("se crea la automatización", |a| a.proy.automatizaciones.len() == 1 && a.proy.clips.len() == 3),
            Espera(12),
            Foto("6-automatizacion"),
            Hacer(|a| {
                a.editando_auto = None;
                a.poner_modo(false);
                a.grabando = true;
                a.elegir_canal(4);
            }),
            Espera(4),
            Tecla(Key::Space, NO),
            Espera(20),
            Tecla(Key::Z, NO),
            Espera(20),
            Comprobar("grabar escribe la nota tocada", |a| a.proy.patrones[0].notas[4].len() == 1 && a.proy.patrones[0].notas[4][0].tono == 60),
            Tecla(Key::Space, NO),
            Hacer(|a| {
                a.grabando = false;
                a.agregar(crate::preajustes::buscar("Colchón cálido").canal([128, 148, 240]));
                a.poner_modo(true);
            }),
            Espera(10),
            Foto("7-sintetizador"),
            Hacer(|a| {
                let (h, r) = (a.proy.clone(), a.historia.len());
                a.mover_historial(true);
                assert!(r > 0 && a.proy != h);
                a.mover_historial(false);
            }),
            Comprobar("rehacer recupera", |a| a.proy.canales.len() == 7),
            Hacer(|a| a.abajo = Abajo::Mezclador),
            Espera(8),
            clic(|a| (a.zonas["maestra"].left_top() + vec2(24.0, 86.0), a.zonas["maestra"].left_top() + vec2(24.0, 126.0)), Izq),
            Comprobar("el fader baja la maestra", |a| a.proy.mezcla[0].volumen < 0.7),
            Tecla(Key::Z, CTRL),
            Comprobar("el fader se deshace de una vez", |a| a.proy.mezcla[0].volumen == 0.8),
            Hacer(|a| {
                let r = std::env::temp_dir().join("leito-robot.wav");
                exportar::escribir_wav(&r, &exportar::renderizar(a.banco.instantanea(&a.proy), None)).unwrap();
                a.soltar_archivo(r);
            }),
            Comprobar("soltar un WAV crea un canal", |a| a.proy.canales.len() == 8 && a.pincel == Contenido::Audio(7) && a.proy.canales[7].pista > 0),
            Espera(5),
            clic(|a| (en_arreglo(a, 0.2, 5), en_arreglo(a, 0.2, 5)), Izq),
            Comprobar("el audio va al arreglo con su largo", |a| a.proy.clips.last().is_some_and(|c| c.contenido == Contenido::Audio(7) && c.duracion > 3 * COMPAS)),
            // Escribir en un cuadro de texto no debe tocar notas ni disparar atajos.
            clic(|a| (a.zonas["buscar"].center(), a.zonas["buscar"].center()), Izq),
            Texto("bajo z"),
            Tecla(Key::Z, NO),
            Tecla(Key::Space, NO),
            Comprobar("escribir no toca notas", |a| a.pulsadas.is_empty() && !a.tocando() && a.busqueda() == "bajo z"),
            Foto("8-audio"),
            Tamano(1240.0, 700.0),
            Espera(25),
            Hacer(|a| a.avisar("Aviso de prueba", false)),
            Segundos(3.0),
            Comprobar("el aviso sigue a los 3 segundos", |a| a.aviso.is_some()),
            Segundos(2.0),
            Comprobar("a los 5 segundos ya se fue", |a| a.aviso.is_none()),
            Foto("9-ventana-chica"),
            Hacer(|a| {
                let _ = std::fs::remove_file(&a.proy.canales[7].ruta_muestra);
            }),
        ];
        // Con `--robot CARPETA PLUGINS` también se prueban los VST de esa carpeta.
        let mut pasos: std::collections::VecDeque<Paso> = pasos.into();
        if carpeta_plugins().is_some() {
            pasos.extend(pasos_plugins());
        }
        pasos.extend(pasos_audio());
        pasos.extend(pasos_conexiones());
        if std::env::var_os("LEITO_PIPEWIRE").is_some() {
            // Los demás pasos ya se prueban aparte.
            pasos = pasos_pipewire().into();
        }
        if std::env::var_os("LEITO_BUCLE").is_some() {
            pasos.extend(pasos_bucle());
        }
        if std::env::var_os("LEITO_VENTANA").is_some() {
            // Solo el último ejemplo con la ventana de su plugin.
            let a = pasos.iter().position(|p| matches!(p, Paso::Foto("4-piano"))).unwrap();
            let b = pasos.iter().position(|p| matches!(p, Paso::Comprobar("la ventana del plugin se ve entera", _))).unwrap();
            pasos = pasos.drain(a..=b).collect();
            pasos.push_front(Paso::Segundos(4.0));
        }
        Robot { carpeta, pasos, pendientes: Default::default(), espera: 0, hasta: None, fallos: 0, modificadores: Modifiers::NONE }
    }
}

fn carpeta_plugins() -> Option<PathBuf> {
    std::env::args().nth(3).map(PathBuf::from)
}

fn nivel_plugin(a: &App) -> f64 {
    let d = a.proy.canales.last().and_then(|c| c.plugin.as_ref());
    d.and_then(|d| a.plug.estante.vivo(d.id)).map_or(-1.0, |p| p.valor(p.params()[0].id))
}

/// La carpeta trae `Prueba.vst3` y `prueba_vst2.dll` (`.so` en Linux) (ver `plugins-prueba`) otra copia de este llamada
/// `se_cae.dll`, que falla a propósito, y una biblioteca de 32 bits como `viejo.vst3`.
fn pasos_plugins() -> Vec<Paso> {
    use Paso::*;
    use PointerButton::Primary as Izq;
    const NO: Modifiers = Modifiers::NONE;
    let poner = |n: &'static str| -> fn(&mut App) {
        match n {
            "tres" => |a| a.poner_plugin(&a.fichas().iter().find(|f| f.nombre == "Prueba Tres").unwrap().clone()),
            "dos" => |a| a.poner_plugin(&a.fichas().iter().find(|f| f.nombre == "Prueba Dos").unwrap().clone()),
            _ => |a| a.poner_plugin(&a.fichas().iter().find(|f| f.nombre == "Prueba Ganancia").unwrap().clone()),
        }
    };
    let mut v = vec![
        // Sale del cuadro de búsqueda, que se quedaría con Ctrl+Z.
        Tecla(Key::Escape, NO),
        Tamano(1440.0, 860.0),
        Hacer(|a| {
            a.reemplazar(Proyecto::vacio(), None);
            a.poner_modo(false);
            a.exp = Default::default();
            a.exp.hoja = explorador::Hoja::Plugins;
            a.plug.catalogo.carpetas = carpeta_plugins().into_iter().collect();
            a.buscar_plugins(true, false);
        }),
        Segundos(6.0),
        Comprobar("la búsqueda encuentra los tres plugins", |a| a.fichas().iter().map(|f| f.nombre.as_str()).filter(|n| !["El Leito Lama", "Leito Robot"].contains(n)).eq(["Prueba Dos", "Prueba Ganancia", "Prueba Tres"])),
        Comprobar("y explica los que no sirven, aunque se caigan", |a| {
            let mal: Vec<_> = a.plug.catalogo.fallidos().map(|f| f.1.as_str()).collect();
            mal.len() == 2 && mal.iter().any(|m| m.contains("Se cayó")) && mal.iter().any(|m| m.contains("32 bits"))
        }),
    ];
    for (n, foto) in [("tres", "10-vst3"), ("dos", "11-vst2")] {
        v.extend([
            Hacer(poner(n)),
            Espera(10),
            Comprobar("el plugin queda en un canal y abierto", |a| (nivel_plugin(a) - 0.5).abs() < 1e-6),
            Hacer(|a| a.nota_on(60, 0.9)),
            Segundos(0.4),
            Comprobar("suena al tocarlo", |a| a.niveles_canal[a.canal] > 0.1 && a.niveles[0][0] > 0.05),
            Hacer(|a| a.nota_off(60)),
            Segundos(1.5),
            Comprobar("se calla al soltarlo", |a| a.niveles_canal[a.canal] < 0.01),
            Arrastrar(|a| (a.plug.primer_control.get().left_center() + vec2(8.0, 0.0), a.plug.primer_control.get().left_center() + vec2(60.0, 0.0)), Izq, NO),
            Comprobar("el control del panel lo mueve", |a| (0.1..0.3).contains(&nivel_plugin(a)) && a.sin_guardar()),
            Hacer(|a| {
                let d = a.proy.canales.last().unwrap().plugin.clone().unwrap();
                a.abrir_plugin(d.id, &d.ficha.nombre);
            }),
            Espera(20),
            Comprobar("se abre la ventana del plugin", |a| a.plug.estante.ventanas_abiertas() == 1),
            Foto(foto),
            Hacer(|a| a.proy.borrar_canal(a.proy.canales.len() - 1)),
            Espera(10),
            Comprobar("borrar el canal cierra plugin y ventana", |a| a.plug.estante.vivos.is_empty() && a.plug.estante.ventanas_abiertas() == 0),
            Tecla(Key::Z, Modifiers::COMMAND),
            Espera(10),
            Comprobar("deshacer lo devuelve como estaba", |a| (0.1..0.3).contains(&nivel_plugin(a))),
            Hacer(|a| a.reemplazar(Proyecto::vacio(), None)),
            Espera(10),
        ]);
    }
    v.extend([
        Hacer(|a| a.agregar(crate::preajustes::buscar("Órgano suave").canal([128, 148, 240]))),
        Hacer(poner("ganancia")),
        Espera(10),
        Comprobar("el efecto va a la pista del canal", |a| a.pista == a.proy.canales[0].pista && a.proy.mezcla[a.pista].efectos[0].as_ref().is_some_and(|e| e.plugin.is_some())),
        Hacer(|a| {
            let k = a.plug.estante.vivos.values().flatten().next().unwrap().params()[0].id as usize;
            a.automatizar(Destino::EfectoParam(a.pista, 0, k));
        }),
        Espera(10),
        Comprobar("se automatiza con su nombre", |a| a.proy.automatizaciones[0].nombre == "Prueba Ganancia · Nivel"),
        Foto("12-efecto"),
        Espera(10),
    ]);
    v
}

/// La pestaña Conexiones, con un mapa simulado.
fn pasos_conexiones() -> Vec<Paso> {
    use Paso::*;
    use PointerButton::{Primary as Izq, Secondary as Der};
    const NO: Modifiers = Modifiers::NONE;
    fn punto(a: &App, clave: &str) -> Pos2 {
        let m = a.con.mapa();
        let id = &m.nodos.iter().flat_map(|n| &n.puertos).find(|p| p.clave == clave).unwrap().id;
        a.con.puntos[id]
    }
    fn unidos(a: &App, x: &str, y: &str) -> bool {
        let m = a.con.mapa();
        m.enlaces.iter().any(|e| m.puerto(&e.de).unwrap().1.clave == x && m.puerto(&e.a).unwrap().1.clave == y)
    }
    vec![
        Hacer(|a| {
            a.reemplazar(Proyecto::vacio(), None);
            a.grab.abierta = false;
        }),
        Tecla(Key::F10, NO),
        Espera(8),
        Comprobar("sin mapa del sistema muestra lo propio", |a| a.arriba == Arriba::Conexiones && a.con.mapa().nodos.iter().any(|n| n.nombre.contains("salida"))),
        Foto("16-conexiones-propias"),
        Hacer(|a| a.con.simular()),
        Segundos(1.5),
        Foto("17-conexiones"),
        Arrastrar(|a| (punto(a, "gp-entrega|AUX2"), punto(a, "leito|entra|0")), Izq, NO),
        Segundos(0.3),
        Comprobar("arrastrar une dos puertos", |a| unidos(a, "gp-entrega|AUX2", "leito|entra|0")),
        Arrastrar(|a| (punto(a, "leito|entra|1"), punto(a, "gp-entrega|AUX3")), Izq, NO),
        Segundos(0.3),
        Comprobar("también al revés", |a| unidos(a, "gp-entrega|AUX3", "leito|entra|1")),
        Arrastrar(|a| (punto(a, "gp-midi|GP-150 MIDI 1"), punto(a, "audifonos|Derecha")), Izq, NO),
        Segundos(0.3),
        Comprobar("MIDI con audio no se une, y lo explica", |a| a.con.mapa().enlaces.len() == 7 && a.aviso.as_ref().is_some_and(|x| x.1)),
        // El medio de un cable es el medio de sus puntas.
        Arrastrar(|a| { let m = punto(a, "gp-entrega|AUX2").lerp(punto(a, "leito|entra|0"), 0.5); (m, m) }, Der, NO),
        Segundos(0.3),
        Comprobar("clic derecho quita un cable", |a| !unidos(a, "gp-entrega|AUX2", "leito|entra|0") && a.con.mapa().enlaces.len() == 6),
        Arrastrar(|a| { let m = punto(a, "gp-entrega|AUX3").lerp(punto(a, "leito|entra|1"), 0.5); (m, m) }, Izq, NO),
        Tecla(Key::Delete, NO),
        Segundos(0.3),
        Comprobar("clic y Supr también", |a| a.con.mapa().enlaces.len() == 5),
        Arrastrar(|a| (a.zonas["cablear"].center(), a.zonas["cablear"].center()), Izq, NO),
        Segundos(1.0),
        Comprobar("cablea la GP-150 entera y suelta los audífonos", |a| {
            unidos(a, "leito|sale|3", "gp-recibe|AUX3") && unidos(a, "gp-entrega|AUX5", "leito|entra|5") && !unidos(a, "leito|sale|0", "audifonos|Izquierda") && unidos(a, "navegador|Izquierda", "audifonos|Izquierda")
        }),
        Foto("18-gp150-cableada"),
        Arrastrar(|a| { let q = punto(a, "gp-recibe|AUX0") + vec2(80.0, -20.0); (q, q + vec2(40.0, 150.0)) }, Izq, NO),
        Comprobar("las cajas se mueven y sus cables las siguen", |a| punto(a, "gp-recibe|AUX0").y > punto(a, "audifonos|Izquierda").y + 180.0),
        Comprobar("y queda en el proyecto", |a| a.proy.conexiones.len() == 10 && a.sin_guardar()),
        Tecla(Key::F5, NO),
        Hacer(|a| a.reemplazar(Proyecto::vacio(), None)),
        Espera(5),
    ]
}

/// El compás por el que va, contando lo que haga falta para entender una falla.
fn estado_audio(a: &App) -> f32 {
    let c = a.posicion() / COMPAS as f32;
    println!("      compás {c:.2}, tocando {}, nivel {:.2}, {} bloques, {} reaperturas", a.tocando(), a.niveles[0][0], a.tablero.latidos.load(Relaxed), a.grab.vigia.reaperturas);
    c
}

fn bloque_pipewire(n: &str) {
    let r = std::process::Command::new("pw-metadata").args(["-n", "settings", "0", "clock.force-quantum", n]).output();
    println!("      bloques de {n}: {}", r.is_ok_and(|r| r.status.success()));
}

/// Con `LEITO_PIPEWIRE=1`, en un Linux con PipeWire y una GP-150 de verdad o simulada: la cablea.
fn pasos_pipewire() -> Vec<Paso> {
    use Paso::*;
    use PointerButton::Primary as Izq;
    vec![
        Hacer(|a| {
            a.con.usar_sistema();
            a.arriba = Arriba::Conexiones;
        }),
        Segundos(2.5),
        Foto("19-pipewire"),
        Comprobar("lee el mapa de PipeWire", |a| a.con.mapa().falta.is_none() && a.con.mapa().para_gp150().is_ok()),
        Arrastrar(|a| (a.zonas["cablear"].center(), a.zonas["cablear"].center()), Izq, Modifiers::NONE),
        Segundos(7.0),
        Foto("20-pipewire-cableada"),
        Comprobar("Leito queda unido solo a la GP-150, con sus diez cables", |a| {
            let (mut hay, mut quiere) = (a.con.mapa().propias(), a.proy.conexiones.clone());
            hay.sort();
            quiere.sort();
            println!("      {} cables; entrada: {:?}, segundos {:?}", hay.len(), a.grab.equipo_entrada(), a.grab.nivel());
            if hay != quiere {
                a.con.mapa().nodos.iter().for_each(|n| println!("      {}: {} [{}] propio {} {:?}", n.id, n.nombre, n.clave, n.propio, n.puertos.iter().map(|p| (&p.id, &p.clave)).collect::<Vec<_>>()));
                println!("      {:?}", a.con.mapa().enlaces);
            }
            hay == quiere && hay.len() == 10
        }),
        Hacer(|a| {
            let c = std::mem::take(&mut a.proy.conexiones);
            a.reemplazar(Proyecto { conexiones: c, ..demo::cancion() }, None);
            a.poner_modo(true);
            a.mandar(Orden::IrA(4 * COMPAS));
        }),
        Segundos(1.0),
        Tecla(Key::F8, Modifiers::NONE),
        Segundos(4.0),
        Comprobar("graba por la GP-150 mientras avanza la canción", |a| estado_audio(a) > 4.8 && a.grab.grabando().is_some_and(|s| s > 2.0)),
        Tecla(Key::F8, Modifiers::NONE),
        Segundos(1.0),
        Comprobar("queda la toma", |a| a.proy.canales.len() > demo::cancion().canales.len()),
        Hacer(|a| {
            a.mandar(Orden::IrA(4 * COMPAS));
        }),
        Tecla(Key::Space, Modifiers::NONE),
        Segundos(3.0),
        Comprobar("después de grabar, el arreglo suena y avanza", |a| estado_audio(a) > 4.8 && a.niveles[0][0] > 0.05),
        // Al abrirse otros programas, PipeWire cambia el tamaño de los bloques.
        Hacer(|_| bloque_pipewire("2048")),
        Segundos(4.0),
        Hacer(|a| {
            a.mandar(Orden::IrA(4 * COMPAS));
        }),
        Segundos(3.0),
        Comprobar("sigue con bloques de una pedalera", |a| estado_audio(a) > 4.8),
        Hacer(|_| bloque_pipewire("8192")),
        Segundos(7.0),
        Hacer(|a| {
            a.mandar(Orden::IrA(4 * COMPAS));
        }),
        Segundos(3.0),
        Comprobar("sigue con bloques grandes", |a| estado_audio(a) > 4.8),
        Hacer(|_| bloque_pipewire("64")),
        Segundos(4.0),
        Hacer(|a| {
            a.mandar(Orden::IrA(4 * COMPAS));
        }),
        Segundos(3.0),
        Comprobar("y con bloques chicos", |a| estado_audio(a) > 4.8),
    ]
}

/// Con `LEITO_BUCLE=1`, y la entrada predeterminada recibiendo lo que sale: graba un golpe y mide si queda a tiempo.
fn pasos_bucle() -> Vec<Paso> {
    use Paso::*;
    vec![
        Hacer(|a| {
            let mut p = Proyecto::vacio();
            p.agregar_canal(crate::preajustes::buscar("Bombo seco").canal([240, 180, 60]));
            // A 120 ppm, el paso 5 suena a los 0,5 segundos.
            p.patrones[0].notas[0].push(Nota { inicio: PPN, duracion: PASO, tono: TONO_BASE, fuerza: 1.0 });
            p.clips.push(Clip { pista: 0, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Patron(0) });
            a.reemplazar(p, None);
            a.grab.bucle();
        }),
        Segundos(1.0),
        Hacer(|a| a.alternar_grabacion()),
        Segundos(2.5),
        Hacer(|a| a.alternar_grabacion()),
        Espera(20),
        Comprobar("lo grabado de verdad queda a tiempo", |a| {
            let Some(m) = a.proy.canales.get(1).and_then(|c| a.banco.ya_leida(&c.ruta_muestra)) else { return false };
            let pico = m.datos.iter().fold(0f32, |p, s| p.max(s[0].abs()));
            let golpe = m.datos.iter().position(|s| s[0].abs() > pico * 0.2).unwrap_or(0) as f32 / m.fs;
            println!("      pico {pico:.3}; el golpe quedó corrido {:.1} ms", (golpe - 0.5) * 1000.0);
            pico > 0.05 && (golpe - 0.5).abs() < 0.03
        }),
        Hacer(|a| a.reemplazar(Proyecto::vacio(), None)),
        Espera(5),
    ]
}

/// Grabar y manejar la GP-150, con una pedalera simulada.
fn pasos_audio() -> Vec<Paso> {
    use Paso::*;
    use PointerButton::Primary as Izq;
    const NO: Modifiers = Modifiers::NONE;
    vec![
        Tecla(Key::Escape, NO),
        Tamano(1440.0, 860.0),
        Hacer(|a| {
            let mut p = demo::cancion();
            p.cambios_patch = vec![(4, 12), (5, 130)];
            a.reemplazar(p, None);
            a.poner_modo(true);
            a.arriba = Arriba::Arreglo;
            a.abajo = Abajo::Canales;
            a.v_arreglo = Vista { x: 0.0, y: 0.0, zoom: 0.075 };
            a.grab.simular(a.tablero.clone());
            a.mandar(Orden::IrA(4 * COMPAS));
        }),
        Segundos(0.5),
        Foto("13-audio"),
        Comprobar("parada no cambia el patch", |a| a.grab.mensajes() == 0),
        Arrastrar(|a| (a.zonas["grabar audio"].center(), a.zonas["grabar audio"].center()), Izq, NO),
        Segundos(3.0),
        Foto("14-grabando"),
        Comprobar("graba mientras suena la canción", |a| a.tocando() && a.grab.grabando().is_some_and(|s| s > 2.0) && a.niveles[0][0] > 0.05),
        Comprobar("la pedalera recibe los cambios de patch", |a| a.grab.mensajes() == if a.posicion() >= 5.0 * COMPAS as f32 { 4 } else { 2 }),
        Tecla(Key::F8, NO),
        Espera(20),
        Comprobar("F8 termina y quedan la toma y la seca, silenciada", |a| {
            let n = a.proy.canales.len();
            a.grab.grabando().is_none() && !a.tocando() && !a.proy.canales[n - 2].silencio && a.proy.canales[n - 1].silencio && a.proy.canales[n - 1].nombre.contains("seca")
        }),
        Comprobar("la toma empieza donde empezó la canción y dura lo que sonó", |a| {
            let c = &a.proy.clips[a.proy.clips.len() - 2];
            let m = a.banco.ya_leida(&a.proy.canales[a.proy.canales.len() - 2].ruta_muestra).unwrap();
            println!("      toma de {:.2} s en el compás {}", m.segundos(), c.inicio / COMPAS + 1);
            c.inicio == 4 * COMPAS && (3.0..12.0).contains(&m.segundos()) && m.datos.iter().any(|s| s[0].abs() > 0.05)
        }),
        Comprobar("sin las cuatro salidas no deja reamplificar", |a| a.audio.as_ref().map_or(0, |x| x.canales) >= 4 || a.impide_reamplificar().is_some_and(|t| t.contains("salida"))),
        Foto("15-toma"),
        Tecla(Key::Z, Modifiers::COMMAND),
        Comprobar("Ctrl+Z quita la toma", |a| a.proy.canales.len() == demo::cancion().canales.len()),
        Hacer(|a| {
            a.mover_historial(false);
            for c in &a.proy.canales {
                if c.ruta_muestra.contains("leito-tomas") {
                    let _ = std::fs::remove_file(&c.ruta_muestra);
                }
            }
        }),
        Espera(5),
    ]
}

fn escribir_png(ruta: PathBuf, i: &ColorImage) {
    let Ok(f) = std::fs::File::create(ruta) else { return };
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), i.resolution()[0] as u32, i.resolution()[1] as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let datos: Vec<u8> = i.pixels().iter().flat_map(|p| p.to_array()).collect();
    if let Ok(mut w) = e.write_header() {
        let _ = w.write_image_data(&datos);
    }
}

pub fn intervenir(app: &mut App, ctx: &egui::Context, crudo: &mut RawInput) {
    let Some(mut r) = app.robot.take() else { return };
    RITMO.set(RITMO.get().map(|(t, n)| (t, n + 1)));
    // Lo que haga la persona con el ratón mientras tanto no cuenta.
    crudo.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone | Event::Key { .. } | Event::Text(_) | Event::ModifiersChanged(_) | Event::MouseWheel { .. }));
    if let Some(e) = r.pendientes.pop_front() {
        crudo.events.push(Event::ModifiersChanged(r.modificadores));
        crudo.events.extend(e);
        app.robot = Some(r);
        return;
    }
    r.modificadores = Modifiers::NONE;
    crudo.events.push(Event::ModifiersChanged(Modifiers::NONE));
    if r.hasta.is_some_and(|t| std::time::Instant::now() < t) {
        app.robot = Some(r);
        return;
    }
    if r.espera > 0 {
        r.espera -= 1;
        app.robot = Some(r);
        return;
    }
    match r.pasos.pop_front() {
        None => {
            println!("{}", if r.fallos == 0 { "ROBOT: todo bien".into() } else { format!("ROBOT: {} fallos", r.fallos) });
            app.salir = true;
            return;
        }
        Some(Paso::Espera(n)) => r.espera = n,
        Some(Paso::Segundos(s)) => r.hasta = Some(std::time::Instant::now() + std::time::Duration::from_secs_f32(s)),
        Some(Paso::Hacer(f)) => f(app),
        Some(Paso::Arrastrar(f, button, modifiers)) => {
            let (a, b) = f(app);
            r.modificadores = modifiers;
            let boton = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers };
            r.pendientes.extend([vec![Event::PointerMoved(a)], vec![Event::PointerMoved(a)], vec![boton(a, true)], vec![]]);
            if a != b {
                for k in 1..=8 {
                    r.pendientes.push_back(vec![Event::PointerMoved(a + (b - a) * k as f32 / 8.0)]);
                }
            }
            r.pendientes.extend([vec![boton(b, false)], vec![], vec![Event::PointerGone], vec![]]);
            // Una pausa para que dos clics seguidos no cuenten como doble clic.
            r.espera = 25;
        }
        Some(Paso::Tecla(key, modifiers)) => {
            r.modificadores = modifiers;
            let t = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            r.pendientes.extend([vec![t(true)], vec![], vec![], vec![], vec![t(false)], vec![], vec![]]);
        }
        Some(Paso::Mover(f)) => r.pendientes.extend([vec![Event::PointerMoved(f(app))], vec![], vec![]]),
        Some(Paso::Texto(t)) => r.pendientes.extend([vec![Event::Text(t.into())], vec![], vec![]]),
        Some(Paso::Tamano(x, y)) => ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(x, y))),
        Some(Paso::Foto(n)) => {
            let ruta = r.carpeta.join(format!("{n}.png"));
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |i| escribir_png(ruta, &i))));
            r.espera = 6;
        }
        Some(Paso::Comprobar(n, f)) => {
            let ok = f(app);
            r.fallos += !ok as u32;
            println!("{} {n}", if ok { "bien " } else { "FALLA" });
            if !ok {
                println!("      notas {:?}\n      clips {:?} pos {}", app.proy.patrones[app.patron].notas.get(app.canal), app.proy.clips.iter().take(4).collect::<Vec<_>>(), app.posicion());
            }
        }
    }
    app.robot = Some(r);
}
