//! Pruebas con plugins de verdad: los de `plugins-prueba`, hechos con bibliotecas ajenas.

use super::*;
use crate::exportar::{FS, renderizar};
use crate::modelo::*;
use crate::motor::{BLOQUE, Motor, Orden, Tablero};
use crate::muestras::Banco;
use crate::preajustes;
use std::path::PathBuf;
use std::sync::OnceLock;

const BIBLIOTECAS: [&str; 2] = if cfg!(windows) { ["prueba_vst2.dll", "prueba_vst3.dll"] } else { ["libprueba_vst2.so", "libprueba_vst3.so"] };

thread_local! {
    /// Cuántas veces más un VST3 se niega a decir el tamaño de su ventana, como hacen algunos en Linux.
    pub static NIEGA: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Compila los plugins una vez y devuelve (sinte VST3, ganancia VST3, VST2).
fn fichas() -> &'static [Ficha; 3] {
    static F: OnceLock<[Ficha; 3]> = OnceLock::new();
    F.get_or_init(|| {
        let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
        let ok = std::process::Command::new(env!("CARGO")).current_dir(raiz).args(["build", "--release", "-q", "-p", "prueba-vst2", "-p", "prueba-vst3"]).status().unwrap().success();
        assert!(ok);
        let tres = raiz.join("target/release/Prueba.vst3");
        // Si otra prueba lo tiene cargado, ya está copiado.
        let _ = std::fs::copy(raiz.join("target/release").join(BIBLIOTECAS[1]), &tres);
        let mut v = buscar::examinar(&tres).unwrap();
        v.sort_by_key(|f| !f.instrumento);
        v.extend(buscar::examinar(&raiz.join("target/release").join(BIBLIOTECAS[0])).unwrap());
        v.try_into().unwrap()
    })
}

/// Compila un plugin de los que vienen con el programa y devuelve dónde quedó.
fn propio(paquete: &str, nombre: &str) -> PathBuf {
    // Una sola vez: reescribir el archivo mientras otra prueba lo tiene cargado tumba el proceso en Linux.
    static LISTOS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let mut listos = LISTOS.lock().unwrap_or_else(|e| e.into_inner());
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ruta = raiz.join("target/release").join(format!("{nombre}.vst3"));
    if listos.contains(&ruta) {
        return ruta;
    }
    assert!(std::process::Command::new(env!("CARGO")).current_dir(raiz).args(["build", "--release", "-q", "-p", paquete]).status().unwrap().success());
    let p = paquete.replace('-', "_");
    let _ = std::fs::copy(raiz.join("target/release").join(if cfg!(windows) { format!("{p}.dll") } else { format!("lib{p}.so") }), &ruta);
    listos.push(ruta.clone());
    ruta
}

fn lama() -> PathBuf {
    propio("leito-lama", "El Leito Lama")
}

fn instrumentos() -> [&'static Ficha; 2] {
    [&fichas()[0], &fichas()[2]]
}

fn con_notas(f: &Ficha, pasos: &[(u32, u32, u8)]) -> Proyecto {
    let mut p = Proyecto::vacio();
    p.mezcla[0].efectos[0] = None;
    let mut c = Canal::de_plugin(f.clone(), [0; 3]);
    c.volumen = 1.0;
    p.agregar_canal(c);
    p.patrones[0].notas[0] = pasos.iter().map(|n| Nota { inicio: n.0 * PASO, duracion: n.1 * PASO, tono: n.2, fuerza: 1.0 }).collect();
    p.clips.push(Clip { pista: 0, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Patron(0) });
    p
}

fn render(p: &Proyecto) -> Vec<[f32; 2]> {
    let plugins = Estante::default().copias(p, FS as f32).unwrap();
    renderizar(Banco::default().con_plugins(p, plugins), None)
}

fn pico(a: &[[f32; 2]]) -> f32 {
    a.iter().flatten().fold(0.0, |m, v| m.max(v.abs()))
}

fn cruces(a: &[[f32; 2]]) -> usize {
    a.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count()
}

#[test]
fn se_reconocen_los_plugins_y_lo_que_no_lo_es() {
    let [s, g, d] = fichas();
    assert_eq!((s.nombre.as_str(), s.fabricante.as_str(), s.formato, s.instrumento), ("Prueba Tres", "Leito", Formato::Vst3, true));
    assert_eq!((g.nombre.as_str(), g.formato, g.instrumento), ("Prueba Ganancia", Formato::Vst3, false));
    assert_eq!((d.nombre.as_str(), d.fabricante.as_str(), d.formato, d.instrumento), ("Prueba Dos", "Leito", Formato::Vst2, true));
    // En forma de carpeta, como los instala casi todo el mundo.
    let paquete = std::env::temp_dir().join(format!("leito-{}", std::process::id())).join("Paquete.vst3");
    let dentro = paquete.join("Contents").join(if cfg!(windows) { "x86_64-win" } else { "x86_64-linux" });
    std::fs::create_dir_all(&dentro).unwrap();
    std::fs::copy(&s.ruta, dentro.join(if cfg!(windows) { "Paquete.vst3" } else { "Paquete.so" })).unwrap();
    assert_eq!(buscar::examinar(&paquete).unwrap().len(), 2);

    let falla = |r: &str| buscar::examinar(Path::new(r)).unwrap_err();
    if cfg!(windows) {
        assert!(falla("C:/Windows/SysWOW64/version.dll").contains("32 bits"));
        assert!(falla("C:/Windows/System32/version.dll").contains("No es un plugin VST2"));
    } else {
        let viejo = paquete.with_file_name("viejo.so");
        std::fs::write(&viejo, [&b"\x7fELF\x01\x01\x01"[..], &[0; 11], &[3, 0]].concat()).unwrap();
        assert!(falla(&viejo.to_string_lossy()).contains("32 bits"));
        std::fs::write(&viejo, b"MZ-un-plugin-de-Windows-cualquiera").unwrap();
        assert!(falla(&viejo.to_string_lossy()).contains("Es para Windows"));
        assert!(falla("/lib/x86_64-linux-gnu/libm.so.6").contains("No es un plugin VST2"));
    }
    assert!(falla("C:/no/existe.vst3").contains("No se encontró"));
    assert!(falla(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml").to_string_lossy()).contains("No es una biblioteca"));
}

#[test]
fn las_notas_llegan_en_la_muestra_exacta() {
    for f in instrumentos() {
        // A 120 ppm un paso son 6000 muestras. La segunda y la tercera son la misma nota, pegadas.
        let a = render(&con_notas(f, &[(1, 2, 69), (5, 1, 69), (6, 1, 69), (9, 2, 57)]));
        let suena = |i: usize| a[i][0].abs() > 1e-4;
        assert!(!(0..5990).any(suena), "{}: suena antes de tiempo", f.nombre);
        let inicio = (0..a.len()).find(|i| suena(*i)).unwrap();
        assert!(inicio.abs_diff(6000) <= 2, "{}: empieza en {inicio}", f.nombre);
        let fin = (6000..29000).rev().find(|i| suena(*i)).unwrap();
        assert!(fin.abs_diff(18000) <= 2, "{}: termina en {fin}", f.nombre);
        assert!(cruces(&a[6000..18000]).abs_diff(110) <= 1, "{}: {} ciclos de 440 Hz en 0,25 s", f.nombre, cruces(&a[6000..18000]));
        assert!(pico(&a[36100..41900]) > 0.3, "{}: la nota repetida no volvió a sonar", f.nombre);
        assert!(cruces(&a[54000..66000]).abs_diff(55) <= 1, "{}", f.nombre);
        assert_eq!(pico(&a[66010..80000]), 0.0, "{}: quedó una nota pegada", f.nombre);
    }
}

#[test]
fn tocar_en_vivo_parar_y_panico() {
    for f in instrumentos() {
        let p = con_notas(f, &[(0, 16, 60)]);
        let ins = Banco::default().con_plugins(&p, Estante::default().copias(&p, FS as f32).unwrap());
        let mut m = Motor::nuevo(FS as f32, ins, Arc::new(Tablero::nuevo()), None);
        let nivel = |m: &mut Motor| {
            let mut b = [[0.0; 2]; BLOQUE];
            (0..40).for_each(|_| m.bloque(&mut b));
            (0..20).fold(0f32, |x, _| {
                m.bloque(&mut b);
                x.max(pico(&b))
            })
        };
        m.recibir(Orden::NotaOn { canal: 0, tono: 64, fuerza: 0.9 });
        assert!(nivel(&mut m) > 0.3, "{}", f.nombre);
        m.recibir(Orden::NotaOff { canal: 0, tono: 64 });
        assert_eq!(nivel(&mut m), 0.0);
        // Encender y soltar en el mismo bloque no deja nada pegado.
        m.recibir(Orden::NotaOn { canal: 0, tono: 64, fuerza: 0.9 });
        m.recibir(Orden::NotaOff { canal: 0, tono: 64 });
        assert_eq!(nivel(&mut m), 0.0);
        m.recibir(Orden::Tocar);
        assert!(nivel(&mut m) > 0.3);
        m.recibir(Orden::Parar);
        assert_eq!(nivel(&mut m), 0.0, "{}: parar suelta las notas", f.nombre);
        m.recibir(Orden::NotaOn { canal: 0, tono: 64, fuerza: 0.9 });
        m.recibir(Orden::Panico);
        assert_eq!(nivel(&mut m), 0.0, "{}: el pánico calla", f.nombre);
    }
}

#[test]
fn el_estado_se_guarda_y_se_recupera() {
    for f in instrumentos() {
        let mut p = con_notas(f, &[(0, 16, 60)]);
        let id = p.canales[0].plugin.as_ref().unwrap().id;
        let mut e = Estante::default();
        e.ajustar(&p, 48_000.0);
        let v = e.vivo(id).unwrap().clone();
        let k = v.params().iter().find(|x| x.nombre == "Nivel").unwrap().id;
        assert!((v.valor(k) - 0.5).abs() < 1e-6 && !e.tocado());
        v.poner(k, 0.125);
        assert!(e.tocado());
        assert!((v.valor(k) - 0.125).abs() < 1e-6, "se ve antes de que pase el audio");
        e.capturar(&mut p);
        assert!(!e.tocado());

        let r = std::env::temp_dir().join(format!("leito-{}-{:?}.leito", std::process::id(), f.formato));
        p.guardar(&r).unwrap();
        let otro = Proyecto::abrir(&r).unwrap();
        std::fs::remove_file(&r).unwrap();
        assert_eq!(otro, p);
        let mut e2 = Estante::default();
        e2.ajustar(&otro, 48_000.0);
        assert!((e2.vivo(id).unwrap().valor(k) - 0.125).abs() < 1e-6, "{}", f.nombre);
        let a = pico(&render(&otro)[1000..20000]);
        assert!((a - 0.125 * crate::motor::dsp::paneo(0.0).0).abs() < 0.02, "{}: suena a {a}", f.nombre);

        // Quitar el canal y deshacer lo devuelve como estaba, aunque no se hubiera guardado.
        v.poner(k, 0.75);
        drop(v);
        e.ajustar(&Proyecto::vacio(), 48_000.0);
        assert!(e.vivo(id).is_none());
        e.atender();
        assert!(e.jubilados.is_empty());
        e.ajustar(&p, 48_000.0);
        assert!((e.vivo(id).unwrap().valor(k) - 0.75).abs() < 1e-6, "{}", f.nombre);
    }
}

#[test]
fn como_efecto_y_cuando_falta() {
    let mut p = Proyecto::vacio();
    p.mezcla[0].efectos[0] = None;
    p.agregar_canal(preajustes::buscar("Órgano suave").canal([0; 3]));
    p.patrones[0].notas[0].push(Nota { inicio: 0, duracion: COMPAS, tono: 60, fuerza: 1.0 });
    p.clips.push(Clip { pista: 0, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Patron(0) });
    let limpio = render(&p);
    for f in &fichas()[1..] {
        p.mezcla[0].efectos[0] = Some(Efecto::de_plugin(f.clone()));
        let a = render(&p);
        let error = limpio.iter().zip(&a).map(|(x, y)| (x[0] * 0.5 - y[0]).abs()).fold(0.0, f32::max);
        assert!(error < 1e-5, "{}: {error}", f.nombre);
        // Sin el plugin abierto la señal pasa igual.
        assert_eq!(renderizar(Banco::default().instantanea(&p), None).len(), limpio.len());
    }
    let mut perdida = fichas()[1].clone();
    perdida.ruta = "C:/no/existe.vst3".into();
    p.mezcla[0].efectos[0] = Some(Efecto::de_plugin(perdida));
    assert!(Estante::default().copias(&p, 48_000.0).is_err());
    let antes = p.clone();
    p.normalizar();
    assert_eq!(p, antes, "un plugin que falta conserva sus datos");
}

#[test]
fn la_automatizacion_mueve_el_plugin_y_luego_vuelve() {
    for f in instrumentos() {
        let mut p = con_notas(f, &[(0, 16, 60)]);
        let id = p.canales[0].plugin.as_ref().unwrap().id;
        let mut e = Estante::default();
        e.ajustar(&p, 48_000.0);
        let v = e.vivo(id).unwrap().clone();
        let k = v.params().iter().find(|x| x.nombre == "Nivel").unwrap().id;
        p.automatizaciones.push(Automatizacion { nombre: "n".into(), destino: Destino::CanalParam(0, k as usize), puntos: vec![(0, 0.0), (COMPAS, 1.0)] });
        p.clips.push(Clip { pista: 1, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Automatizacion(0) });
        let vivos = e.ajustar(&p, 48_000.0);
        let ins = Banco::default().con_plugins(&p, vivos);
        let a = renderizar(ins.clone(), None);
        assert!(pico(&a[3000..9000]) < 0.12 && pico(&a[80000..92000]) > 0.55, "{}: {} {}", f.nombre, pico(&a[3000..9000]), pico(&a[80000..92000]));
        e.atender();
        assert!(v.valor(k) > 0.95, "la ventana sigue a la automatización");
        // Lo mismo que hace exportar por pistas: la segunda vuelta suena igual que la primera.
        v.reiniciar();
        assert!((v.valor(k) - 0.5).abs() < 1e-6, "{}", f.nombre);
        let b = renderizar(ins, None);
        assert!(a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| (x[0] - y[0]).abs() < 1e-6), "{}", f.nombre);
    }
}

/// Lo que hace falta para mirar las ventanas desde afuera, en cada sistema.
#[cfg(windows)]
mod pantalla {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub fn hay() -> bool {
        true
    }
    pub fn interior(h: Manija) -> (i32, i32) {
        unsafe {
            let mut r = std::mem::zeroed();
            GetClientRect(h, &mut r);
            (r.right, r.bottom)
        }
    }
    pub fn hija(h: Manija) -> Option<Manija> {
        let v = unsafe { GetWindow(h, GW_CHILD) };
        (!v.is_null()).then_some(v)
    }
    /// Como si la persona arrastrara el borde.
    pub fn estirar(h: Manija, w: i32, a: i32) {
        ventana::medir(h, w, a);
    }
    pub fn pedir_cierre(h: Manija) {
        unsafe { SendMessageW(h, WM_CLOSE, 0, 0) };
    }
    pub fn existe(h: Manija) -> bool {
        unsafe { IsWindow(h) != 0 }
    }
    pub fn bombear() {
        unsafe {
            let mut m = std::mem::zeroed();
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }

    /// Lo que se ve en una ventana, aunque esté tapada: ancho, alto y colores RGBA.
    pub fn fotografiar(h: Manija) -> (u32, u32, Vec<u8>) {
        use windows_sys::Win32::Graphics::Gdi::*;
        use windows_sys::Win32::Storage::Xps::PrintWindow;
        unsafe {
            let (w, a) = interior(h);
            let pantalla = GetDC(h);
            let dc = CreateCompatibleDC(pantalla);
            let mapa = CreateCompatibleBitmap(pantalla, w, a);
            SelectObject(dc, mapa);
            // 3 = solo el interior, con lo que dibuja la tarjeta gráfica.
            PrintWindow(h, dc, 3);
            let mut i: BITMAPINFO = std::mem::zeroed();
            i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -a, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut d = vec![0u8; (w * a * 4) as usize];
            GetDIBits(dc, mapa, 0, a as u32, d.as_mut_ptr() as *mut _, &mut i, DIB_RGB_COLORS);
            DeleteObject(mapa);
            DeleteDC(dc);
            ReleaseDC(h, pantalla);
            d.as_chunks_mut::<4>().0.iter_mut().for_each(|p| *p = [p[2], p[1], p[0], 255]);
            (w as u32, a as u32, d)
        }
    }
}

#[cfg(not(windows))]
mod pantalla {
    use super::*;
    use std::sync::LazyLock;
    use x11rb::protocol::xproto::*;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    static X: LazyLock<Option<RustConnection>> = LazyLock::new(|| Some(x11rb::connect(None).ok()?.0));

    fn x() -> &'static RustConnection {
        X.as_ref().unwrap()
    }
    fn id(h: Manija) -> Window {
        h as usize as Window
    }
    pub fn hay() -> bool {
        // En las pruebas automáticas la pantalla es obligatoria: sin ella no se probaría nada.
        assert!(X.is_some() || std::env::var_os("CI").is_none(), "falta el servidor X");
        X.is_some()
    }
    pub fn interior(h: Manija) -> (i32, i32) {
        let g = x().get_geometry(id(h)).unwrap().reply().unwrap();
        (g.width as i32, g.height as i32)
    }
    pub fn hija(h: Manija) -> Option<Manija> {
        x().query_tree(id(h)).unwrap().reply().unwrap().children.first().map(|v| *v as usize as Manija)
    }
    pub fn estirar(h: Manija, w: i32, a: i32) {
        x().configure_window(id(h), &ConfigureWindowAux::new().width(w as u32).height(a as u32)).unwrap().check().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    pub fn pedir_cierre(h: Manija) {
        let atomo = |n: &[u8]| x().intern_atom(false, n).unwrap().reply().unwrap().atom;
        let e = ClientMessageEvent::new(32, id(h), atomo(b"WM_PROTOCOLS"), [atomo(b"WM_DELETE_WINDOW"), 0, 0, 0, 0]);
        x().send_event(false, id(h), EventMask::NO_EVENT, e).unwrap().check().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    pub fn existe(h: Manija) -> bool {
        x().get_geometry(id(h)).unwrap().reply().is_ok()
    }
    pub fn bombear() {}

    pub fn fotografiar(h: Manija) -> (u32, u32, Vec<u8>) {
        x().sync().unwrap();
        let (w, a) = interior(h);
        let i = x().get_image(ImageFormat::Z_PIXMAP, id(h), 0, 0, w as u16, a as u16, !0).unwrap().reply().unwrap();
        (w as u32, a as u32, i.data.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect())
    }
}

#[test]
fn las_ventanas_se_abren_se_estiran_y_se_cierran() {
    if !pantalla::hay() {
        return println!("Sin pantalla no hay ventanas que probar");
    }
    for (f, tam) in instrumentos().into_iter().zip([(320, 180), (300, 160)]) {
        let v = Plugin::crear(f, &[], 48_000.0, false).unwrap();
        for _ in 0..2 {
            let w = ventana::Ventana::abrir(v.clone(), "Prueba", std::ptr::null_mut()).unwrap();
            let h = v.buzon.hwnd();
            let hija = pantalla::hija(h).unwrap_or_else(|| panic!("{}: no dibujó nada", f.nombre));
            assert_eq!((pantalla::interior(h), pantalla::interior(hija)), (tam, tam), "{}", f.nombre);
            if f.formato == Formato::Vst3 {
                pantalla::estirar(h, 500, 300);
                assert!(!w.cerrada());
                assert_eq!(pantalla::interior(hija), (500, 300));
                pantalla::estirar(h, 320, 180);
                assert!(!w.cerrada());
            }
            v.atender();
            pantalla::pedir_cierre(h);
            assert!(w.cerrada());
            drop(w);
            assert!(!pantalla::existe(h));
            v.atender();
        }
    }
    let g = Plugin::crear(&fichas()[1], &[], 48_000.0, false).unwrap();
    assert!(ventana::Ventana::abrir(g.clone(), "Prueba", std::ptr::null_mut()).is_err_and(|e| e.contains("no tiene ventana")));
    assert_eq!(g.latencia(), 480);
}

#[test]
fn se_abre_aunque_el_plugin_no_diga_su_tamano() {
    if !pantalla::hay() {
        return println!("Sin pantalla no hay ventanas que probar");
    }
    let v = Plugin::crear(&fichas()[0], &[], 48_000.0, false).unwrap();
    // Lo dice apenas tiene ventana.
    NIEGA.set(1);
    let w = ventana::Ventana::abrir(v.clone(), "Prueba", std::ptr::null_mut()).unwrap();
    assert_eq!(pantalla::interior(v.buzon.hwnd()), (320, 180));
    drop(w);
    // Lo dice un rato después.
    NIEGA.set(4);
    let w = ventana::Ventana::abrir(v.clone(), "Prueba", std::ptr::null_mut()).unwrap();
    assert_eq!(pantalla::interior(v.buzon.hwnd()), PROVISIONAL);
    if cfg!(not(windows)) {
        for _ in 0..6 {
            assert!(!w.cerrada());
        }
        assert_eq!(pantalla::interior(v.buzon.hwnd()), (320, 180), "no se ajustó cuando lo dijo");
    }
    NIEGA.set(0);
}

/// Guarda la foto de una ventana y cuenta sus colores.
fn fotografiar(h: Manija, ruta: &Path) -> usize {
    let (w, a, d) = pantalla::fotografiar(h);
    let mut e = png::Encoder::new(std::fs::File::create(ruta).unwrap(), w, a);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&d).unwrap();
    d.as_chunks::<4>().0.iter().collect::<std::collections::HashSet<_>>().len()
}

/// Con plugins de verdad: `LEITO_PLUGINS=carpeta cargo test --release instalados -- --ignored --nocapture`.
/// Deja fotos de sus ventanas en la carpeta temporal.
#[test]
#[ignore = "necesita una carpeta con plugins en LEITO_PLUGINS"]
fn los_instalados_funcionan() {
    buscar::iniciar_ole();
    let mut rutas = vec![];
    buscar::candidatos(Path::new(&std::env::var_os("LEITO_PLUGINS").unwrap()), true, &mut rutas);
    assert!(!rutas.is_empty());
    for f in rutas.iter().flat_map(|r| buscar::examinar(r).unwrap_or_else(|e| panic!("{}: {e}", r.display()))) {
        let t = std::time::Instant::now();
        let v = Plugin::crear(&f, &[], FS as f32, false).unwrap();
        println!("{} [{}] ({}, instrumento: {}) abre en {:?}; {} parámetros, atraso {}", f.nombre, f.clase, f.fabricante, f.instrumento, t.elapsed(), v.params().len(), v.latencia());

        let mut p = con_notas(&f, &[(0, 4, 57), (8, 4, 64)]);
        if !f.instrumento {
            p.canales[0] = preajustes::buscar("Órgano suave").canal([0; 3]);
            p.mezcla[0].efectos[0] = Some(Efecto::de_plugin(f.clone()));
        }
        let t = std::time::Instant::now();
        let a = render(&p);
        let seg = a.len() as f32 / FS as f32;
        println!("  suena: pico {:.3}, {seg:.1} s en {:?}; final {:.5}", pico(&a), t.elapsed(), pico(&a[a.len() - 2000..]));
        assert!(pico(&a[..24000]) > 0.01 && pico(&a) < 4.0);
        assert!(pico(&a[a.len() - 2000..]) < 0.01, "quedó algo sonando");

        // Como en el programa: el audio y la pantalla siguen andando. Hay plugins que publican sus valores así,
        // un momento después de abrirse.
        let andar = |p: &Arc<Plugin>| {
            pantalla::bombear();
            for _ in 0..8 {
                p.procesar(&mut [[0.0; 2]; BLOQUE], &[], &[], &Transporte { tempo: 120.0, ..Default::default() });
            }
            p.atender();
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        (0..15).for_each(|_| andar(&v));
        // Un parámetro cambiado sobrevive a guardar y abrir.
        let todos = v.params();
        let sirve = |x: &&ParamPlugin| x.pasos == 0;
        let k = todos.iter().filter(sirve).find(|x| v.valor(x.id) > 0.0).or_else(|| todos.iter().find(sirve)).unwrap().clone();
        v.poner(k.id, 0.3);
        andar(&v);
        let quedo = v.valor(k.id);
        assert!((quedo - 0.3).abs() < 0.1, "{} no se dejó mover: {quedo}", k.nombre);
        let e = v.estado();
        let otro = Plugin::crear(&f, &e, FS as f32, false).unwrap();
        println!("  estado de {} bytes; {}: {} y vuelve {}", e.len(), k.nombre, quedo, otro.valor(k.id));
        assert!((otro.valor(k.id) - quedo).abs() < 1e-3);
        (0..15).for_each(|_| (andar(&v), andar(&otro)).0);
        let distintos = v.params().iter().filter(|x| (v.valor(x.id) - otro.valor(x.id)).abs() > 1e-3).map(|x| format!("{}: {} y {}", x.nombre, v.valor(x.id), otro.valor(x.id))).collect::<Vec<_>>();
        assert!(distintos.is_empty(), "no volvieron igual: {distintos:?}");

        for vuelta in 0..2 {
            let w = ventana::Ventana::abrir(v.clone(), &f.nombre, std::ptr::null_mut()).unwrap();
            let h = v.buzon.hwnd();
            let fin = std::time::Instant::now() + std::time::Duration::from_millis(1500);
            if vuelta == 1 && f.instrumento {
                // La segunda vez va con una nota puesta: hay ventanas que se mueven al sonar.
                v.procesar(&mut [[0.0; 2]; BLOQUE], &[Evento { espera: 0, tono: 57, fuerza: 1.0, enciende: true }], &[], &Transporte { tempo: 120.0, ..Default::default() });
            }
            while std::time::Instant::now() < fin {
                pantalla::bombear();
                assert!(!w.cerrada());
                if vuelta == 1 {
                    andar(&v);
                }
                v.atender();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let foto = std::env::temp_dir().join(format!("leito-{}.png", f.nombre));
            let colores = fotografiar(h, &foto);
            println!("  ventana {}: {colores} colores en {}", vuelta + 1, foto.display());
            assert!(colores > 50, "la ventana salió vacía");
            drop(w);
        }
    }
}

#[test]
fn niebla_suena_bien_medida() {
    let Some(ruta) = crate::demo::surge() else { return println!("Sin Surge XT no hay nada que medir") };
    assert_eq!(buscar::examinar(&ruta).unwrap()[0].clase, crate::demo::SURGE_CLASE);
    let p = crate::demo::niebla();
    assert!(p.plugins().count() == 8 && p.plugins().all(|d| d.estado.0.len() > 1000), "faltan los sonidos de Surge");
    let a = render(&p);
    let compas = (FS as f32 * 240.0 / p.tempo) as usize;
    let nivel = |a: &[[f32; 2]], c: usize, n: usize| {
        let x = &a[c * compas..(c + n) * compas];
        20.0 * (x.iter().flatten().map(|v| v * v).sum::<f32>() / (x.len() * 2) as f32).sqrt().max(1e-9).log10()
    };
    for c in (0..44).step_by(4) {
        println!("compás {c:2}: {:.1} dB", nivel(&a, c, 4));
    }
    println!("{:.0} s, pico {:.3}", a.len() as f32 / FS as f32, pico(&a));
    assert!(pico(&a) <= 1.0);
    if std::env::var_os("LEITO_BALANCE").is_some() {
        // Cada canal solo, durante el final, para ver quién tapa a quién.
        let uno = |i: usize| {
            let mut q = p.clone();
            q.mezcla[0].efectos.fill(None);
            q.canales[i].solo = true;
            // Sin los demás plugins, que solo gastarían tiempo.
            q.canales.iter_mut().enumerate().filter(|(k, _)| *k != i).for_each(|(_, c)| c.plugin = None);
            let a = render(&q);
            println!("{:24} tema {:6.1}  B {:6.1}  calma {:6.1}  final {:6.1}", p.canales[i].nombre, nivel(&a, 12, 8), nivel(&a, 20, 8), nivel(&a, 28, 4), nivel(&a, 32, 8));
        };
        let (uno, n) = (&uno, p.canales.len());
        std::thread::scope(|s| (0..4).for_each(|h| drop(s.spawn(move || (h..n).step_by(4).for_each(uno)))));
    }
    let (calma, fin) = (nivel(&a, 28, 4), nivel(&a, 32, 8));
    assert!((-16.0..-9.0).contains(&fin) && fin > calma + 2.0, "calma {calma}, final {fin}");
}

#[test]
fn estepa_suena_bien_medida() {
    let ruta = lama();
    let f = buscar::examinar(&ruta).unwrap().remove(0);
    assert_eq!((f.nombre.as_str(), f.clase.as_str(), f.instrumento), ("El Leito Lama", buscar::LAMA_CLASE, true));
    let mut p = crate::demo::estepa();
    // Con el recién compilado, no con otro que esté instalado.
    p.canales.iter_mut().filter_map(|c| c.plugin.as_mut()).for_each(|d| d.ficha = f.clone());
    // Los ajustes de cada voz llegan al plugin, y las automatizaciones apuntan a parámetros que existen.
    let voz = Plugin::crear(&f, &p.canales[0].plugin.as_ref().unwrap().estado.0, FS as f32, false).unwrap();
    let garganta = voz.params().iter().find(|x| x.nombre == "Garganta").unwrap().id;
    assert!((voz.valor(garganta) - 0.7).abs() < 1e-3);
    for a in &p.automatizaciones {
        if let Destino::CanalParam(c, k) = a.destino {
            assert!(p.canales[c].plugin.is_some() && voz.params().iter().any(|x| x.id as usize == k), "{}", a.nombre);
        }
    }
    let compas = (FS as f32 * 240.0 / p.tempo) as usize;
    let nivel = |a: &[[f32; 2]], c: usize, n: usize| {
        let x = &a[c * compas..(c + n) * compas];
        20.0 * (x.iter().flatten().map(|v| v * v).sum::<f32>() / (x.len() * 2) as f32).sqrt().max(1e-9).log10()
    };
    const PARTES: [(&str, usize, usize); 8] = [("intro", 0, 4), ("silbo", 4, 4), ("galope", 8, 8), ("baile", 16, 8), ("canto", 24, 8), ("calma", 32, 8), ("final", 44, 16), ("adiós", 60, 4)];
    let a = render(&p);
    println!("{:.0} s, pico {:.3}: {}", a.len() as f32 / FS as f32, pico(&a), PARTES.map(|(n, c, l)| format!("{n} {:.1}", nivel(&a, c, l))).join(", "));
    if let Some(d) = std::env::var_os("LEITO_WAV") {
        crate::exportar::escribir_wav(Path::new(&d), &a).unwrap();
    }
    if std::env::var_os("LEITO_BALANCE").is_some() {
        let uno = |i: usize| {
            let mut q = p.clone();
            q.mezcla[0].efectos.fill(None);
            q.canales[i].solo = true;
            q.canales.iter_mut().enumerate().filter(|(k, _)| *k != i).for_each(|(_, c)| c.plugin = None);
            let a = render(&q);
            println!("{:24}{}", p.canales[i].nombre, PARTES.map(|(_, c, l)| format!("{:7.1}", nivel(&a, c, l).max(-99.0))).concat());
        };
        let (uno, n) = (&uno, p.canales.len());
        std::thread::scope(|s| (0..4).for_each(|h| drop(s.spawn(move || (h..n).step_by(4).for_each(uno)))));
    }
    assert!(pico(&a) <= 1.0);
    let (calma, fin) = (nivel(&a, 32, 8), nivel(&a, 44, 16));
    assert!((-16.0..-9.0).contains(&fin) && fin > calma + 2.0, "calma {calma}, final {fin}");
}

/// Con clics sobre la ventana del plugin.
#[cfg(windows)]
#[test]
fn el_lama_canta_al_arrastrar_en_su_tabla() {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    buscar::iniciar_ole();
    let f = buscar::examinar(&lama()).unwrap().remove(0);
    let v = Plugin::crear(&f, &[], FS as f32, false).unwrap();
    let w = ventana::Ventana::abrir(v.clone(), &f.nombre, std::ptr::null_mut()).unwrap();
    let suena = |ms: u64| {
        let mut m = 0f32;
        for _ in 0..ms / 10 {
            // Windows avisa que el ratón salió, porque el de verdad está en otra parte: ese aviso se descarta.
            unsafe {
                let mut aviso = std::mem::zeroed();
                while PeekMessageW(&mut aviso, std::ptr::null_mut(), 0x2a3, 0x2a3, PM_REMOVE) != 0 {}
            }
            pantalla::bombear();
            let mut b = [[0.0; 2]; BLOQUE];
            v.procesar(&mut b, &[], &[], &Transporte { tempo: 120.0, ..Default::default() });
            v.atender();
            m = m.max(pico(&b));
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        m
    };
    assert_eq!(suena(400), 0.0);
    // La ventana más adentro es la que dibuja el plugin.
    let mut h = v.buzon.hwnd();
    while let c = unsafe { GetWindow(h, GW_CHILD) }
        && !c.is_null()
    {
        h = c;
    }
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(h, &mut r) };
    let escala = r.right as f32 / 420.0;
    let en = |m: u32, boton: usize, x: f32, y: f32| unsafe { SendMessageW(h, m, boton, (((y * escala) as isize) << 16) | (x * escala) as isize) };
    let clic = |m: u32, x: f32, y: f32| {
        en(WM_MOUSEMOVE, 0, x, y);
        suena(60);
        en(m, (m == WM_LBUTTONDOWN) as usize, x, y);
    };
    let que_pase_el_eco = || {
        suena(100);
        (0..FS as usize * 4 / BLOQUE).for_each(|_| assert!(v.procesar(&mut [[0.0; 2]; BLOQUE], &[], &[], &Transporte { tempo: 120.0, ..Default::default() })));
    };
    let vocal = v.params()[0].id;
    clic(WM_LBUTTONDOWN, 200.0, 520.0);
    assert!(suena(500) > 0.05, "no cantó");
    let abajo = v.valor(vocal);
    en(WM_MOUSEMOVE, 1, 260.0, 460.0);
    suena(200);
    let arriba = v.valor(vocal);
    assert!(abajo < 0.3 && arriba > 0.75, "la vocal no siguió al ratón: {abajo} {arriba}");
    clic(WM_LBUTTONUP, 260.0, 460.0);
    que_pase_el_eco();
    assert!(suena(100) < 0.02, "siguió cantando");
    // Si la cierran con el dedo puesto, se calla.
    clic(WM_LBUTTONDOWN, 200.0, 500.0);
    assert!(suena(300) > 0.05);
    drop(w);
    que_pase_el_eco();
    assert!(suena(100) < 0.02, "siguió cantando sin ventana");
}

/// Con la voz guardada en su estado, como al abrir un proyecto.
#[test]
fn el_robot_canta_con_una_grabacion_y_la_recuerda() {
    let f = buscar::examinar(&propio("leito-robot", "Leito Robot")).unwrap().remove(0);
    assert_eq!((f.nombre.as_str(), f.clase.as_str(), f.instrumento), ("Leito Robot", buscar::ROBOT_CLASE, true));
    // Dos zumbidos de 0,3 s separados por silencio.
    let ruta = std::env::temp_dir().join("leito-voz-de-prueba.wav");
    let onda: Vec<[f32; 2]> = (0..48_000).map(|i| i as f32 / 48_000.0).map(|t| [if (t % 0.5) < 0.3 { ((t * 150.0).fract() - 0.5) * 0.8 } else { 0.0 }; 2]).collect();
    crate::exportar::escribir_wav(&ruta, &onda).unwrap();
    let estado = |ruta: &str| {
        let campo = serde_json::to_string(&serde_json::json!([ruta, 0.5])).unwrap();
        let t = serde_json::json!({ "version": "1.0.0", "params": {}, "fields": { "voz": campo } }).to_string();
        [&(t.len() as u32).to_le_bytes()[..], t.as_bytes()].concat()
    };
    let canta = |v: &Plugin| {
        let inicio = [Evento { espera: 0, tono: 57, fuerza: 1.0, enciende: true }];
        let mut a = vec![];
        for i in 0..120 {
            let mut b = [[0.0; 2]; BLOQUE];
            v.procesar(&mut b, if i == 0 { &inicio } else { &[] }, &[], &Transporte { tempo: 120.0, ..Default::default() });
            a.extend(b);
        }
        a
    };
    let de_fabrica = canta(&Plugin::crear(&f, &[], FS as f32, false).unwrap());
    let v = Plugin::crear(&f, &estado(&ruta.to_string_lossy()), FS as f32, false).unwrap();
    let grabada = canta(&v);
    assert!(pico(&de_fabrica) > 0.1 && pico(&grabada) > 0.1);
    assert!(de_fabrica.iter().zip(&grabada).any(|(a, b)| (a[0] - b[0]).abs() > 0.05), "sonó la de fábrica");
    // Al guardar y volver a abrir suena igual.
    assert_eq!(canta(&Plugin::crear(&f, &v.estado(), FS as f32, false).unwrap()), grabada);
    // Si borraron la grabación sigue sonando, y el proyecto no olvida cuál era.
    let v = Plugin::crear(&f, &estado("no/existe.wav"), FS as f32, false).unwrap();
    assert!(pico(&canta(&v)) > 0.1 && String::from_utf8_lossy(&v.estado()).contains("no/existe.wav"));
}

#[test]
fn lata_suena_bien_medida() {
    let f = buscar::examinar(&propio("leito-robot", "Leito Robot")).unwrap().remove(0);
    let mut p = crate::demo::lata();
    p.canales.iter_mut().filter_map(|c| c.plugin.as_mut()).for_each(|d| d.ficha = f.clone());
    // Los ajustes llegan al plugin, también los que van por pasos.
    let coro = Plugin::crear(&f, &p.canales[2].plugin.as_ref().unwrap().estado.0, FS as f32, false).unwrap();
    let palabra = coro.params().iter().find(|x| x.nombre == "Palabra").unwrap().id;
    assert!((coro.valor(palabra) - 2.0 / 64.0).abs() < 1e-3, "{}", coro.valor(palabra));
    let compas = (FS as f32 * 240.0 / p.tempo) as usize;
    let nivel = |a: &[[f32; 2]], c: usize, n: usize| {
        let x = &a[c * compas..(c + n) * compas];
        20.0 * (x.iter().flatten().map(|v| v * v).sum::<f32>() / (x.len() * 2) as f32).sqrt().max(1e-9).log10()
    };
    const PARTES: [(&str, usize, usize); 8] = [("teclas", 0, 4), ("entra", 4, 4), ("tema", 8, 8), ("lleno", 16, 8), ("solo", 24, 7), ("calma", 32, 6), ("final", 40, 16), ("adiós", 60, 4)];
    let a = render(&p);
    println!("{:.0} s, pico {:.3}: {}", a.len() as f32 / FS as f32, pico(&a), PARTES.map(|(n, c, l)| format!("{n} {:.1}", nivel(&a, c, l))).join(", "));
    if let Some(d) = std::env::var_os("LEITO_WAV") {
        crate::exportar::escribir_wav(Path::new(&d), &a).unwrap();
    }
    if std::env::var_os("LEITO_BALANCE").is_some() {
        let uno = |i: usize| {
            let mut q = p.clone();
            q.mezcla[0].efectos.fill(None);
            q.canales[i].solo = true;
            let a = render(&q);
            println!("{:20}{}", p.canales[i].nombre, PARTES.map(|(_, c, l)| format!("{:7.1}", nivel(&a, c, l).max(-99.0))).concat());
        };
        let (uno, n) = (&uno, p.canales.len());
        std::thread::scope(|s| (0..4).for_each(|h| drop(s.spawn(move || (h..n).step_by(4).for_each(uno)))));
    }
    assert!(pico(&a) <= 1.0);
    let (calma, fin) = (nivel(&a, 32, 6), nivel(&a, 40, 16));
    assert!((-16.0..-9.0).contains(&fin) && fin > calma + 2.0, "calma {calma}, final {fin}");
}
