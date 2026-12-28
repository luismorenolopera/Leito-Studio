//! Pruebas del motor y de los archivos. Miden el sonido: no basta con que no falle.

use crate::exportar::{FS, renderizar};
use crate::modelo::*;
use crate::motor::{BLOQUE, Instantanea, Motor, Orden, Tablero, efectos::*};
use crate::muestras::{Banco, Muestra};
use crate::parametros::*;
use crate::preajustes;
use std::sync::Arc;

fn motor(p: &Proyecto) -> Motor {
    let ins = Banco::default().instantanea(p);
    Motor::nuevo(FS as f32, ins, Arc::new(Tablero::nuevo()), None)
}

fn tocar(m: &mut Motor, segundos: f32) -> Vec<[f32; 2]> {
    let mut v = vec![];
    let mut b = [[0.0; 2]; BLOQUE];
    while (v.len() as f32) < segundos * FS as f32 {
        m.bloque(&mut b);
        v.extend_from_slice(&b);
    }
    v
}

fn pico(a: &[[f32; 2]]) -> f32 {
    a.iter().flatten().fold(0.0, |m, v| m.max(v.abs()))
}

/// Energía en una frecuencia (Goertzel).
fn energia(a: &[[f32; 2]], f: f32) -> f32 {
    let w = std::f32::consts::TAU * f / FS as f32;
    let (mut re, mut im) = (0f64, 0f64);
    for (i, s) in a.iter().enumerate() {
        let ventana = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / a.len() as f32).cos();
        let fase = (w as f64 * i as f64) as f64;
        re += (s[0] * ventana) as f64 * fase.cos();
        im += (s[0] * ventana) as f64 * fase.sin();
    }
    (re.hypot(im) / a.len() as f64) as f32
}

fn con_canal(c: Canal) -> Proyecto {
    let mut p = Proyecto::vacio();
    p.mezcla[0].efectos[0] = None;
    p.agregar_canal(c);
    p
}

#[test]
fn los_instrumentos_afinan() {
    for tipo in [TipoInstrumento::Sinte, TipoInstrumento::Fm, TipoInstrumento::Cuerda, TipoInstrumento::Organo] {
        for tono in [45u8, 57, 69] {
            let mut c = Canal::nuevo("x", tipo, [0; 3]);
            if tipo == TipoInstrumento::Sinte {
                c.p[sin::VOL2] = 0.0;
            }
            let mut m = motor(&con_canal(c));
            m.recibir(Orden::NotaOn { canal: 0, tono, fuerza: 1.0 });
            let a = tocar(&mut m, 1.0);
            let a = &a[4800..];
            let f = crate::motor::dsp::frecuencia(tono as f32);
            // La mejor de una rejilla de ±60 centésimas debe quedar a menos de 8.
            let mejor = (-30..=30).map(|k| k as f32 * 2.0).max_by(|x, y| energia(a, f * 2f32.powf(x / 1200.0)).total_cmp(&energia(a, f * 2f32.powf(y / 1200.0)))).unwrap();
            assert!(mejor.abs() <= 8.0, "{tipo:?} en {tono}: {mejor} centésimas");
        }
    }
}

#[test]
fn todos_los_preajustes_suenan_y_se_apagan() {
    for pre in preajustes::LISTA {
        let mut m = motor(&con_canal(pre.canal([0; 3])));
        m.recibir(Orden::NotaOn { canal: 0, tono: 60, fuerza: 1.0 });
        let a = tocar(&mut m, 1.5);
        let p = pico(&a);
        assert!(p > 0.04 && p < 1.6, "{}: pico {p}", pre.nombre);
        m.recibir(Orden::NotaOff { canal: 0, tono: 60 });
        tocar(&mut m, 5.0);
        let q = pico(&tocar(&mut m, 0.2));
        assert!(q < 1e-3, "{} no se apaga: {q}", pre.nombre);
        assert!(preajustes::CATEGORIAS.contains(&pre.categoria), "{}", pre.nombre);
    }
}

#[test]
fn los_efectos_aguantan_los_extremos() {
    for tipo in TipoEfecto::TODOS {
        for extremo in 0..3 {
            let p: Vec<f32> = tipo.parametros().iter().map(|d| [d.min, d.defecto, d.max][extremo]).collect();
            let mut e = EstadoEfecto::nuevo(tipo, FS as f32);
            let lat = vec![vec![[0.5; 2]; BLOQUE]; PISTAS_MEZCLA];
            let mut azar = crate::motor::dsp::Azar(77);
            for k in 0..3000 {
                let mut b = [[0.0; 2]; BLOQUE];
                if k < 1500 {
                    b.iter_mut().flatten().for_each(|v| *v = azar.paso());
                }
                let cx = Contexto { fs: FS as f32, muestras_paso: 6000.0, paso: k as f64 * 0.01, avance_paso: 0.01 / 64.0, laterales: &lat };
                e.procesar(&p, &cx, &mut b);
                let m = pico(&b);
                assert!(m.is_finite() && m < 80.0, "{tipo:?} extremo {extremo}: {m}");
            }
        }
    }
}

#[test]
fn el_limitador_respeta_el_techo() {
    let mut e = EstadoEfecto::nuevo(TipoEfecto::Limitador, FS as f32);
    let p = [18.0, -1.0, 100.0];
    let mut azar = crate::motor::dsp::Azar(5);
    for _ in 0..500 {
        let mut b = [[0.0; 2]; BLOQUE];
        b.iter_mut().flatten().for_each(|v| *v = azar.paso());
        e.procesar(&p, &Contexto { fs: FS as f32, muestras_paso: 1.0, paso: 0.0, avance_paso: 0.0, laterales: &[] }, &mut b);
        assert!(pico(&b) <= crate::motor::dsp::db(-1.0) + 1e-6);
    }
}

fn golpes_en(pasos: &[u32]) -> Proyecto {
    let mut p = con_canal(preajustes::buscar("Clave").canal([0; 3]));
    p.patrones[0].notas[0] = pasos.iter().map(|s| Nota { inicio: s * PASO, duracion: PASO, tono: 60, fuerza: 1.0 }).collect();
    p.clips.push(Clip { pista: 0, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Patron(0) });
    p
}

fn arranques(a: &[[f32; 2]]) -> Vec<usize> {
    let mut v = vec![];
    let mut i = 0;
    while i < a.len() {
        if a[i][0].abs() > 0.02 {
            v.push(i);
            i += 4000;
        }
        i += 1;
    }
    v
}

#[test]
fn el_secuenciador_es_exacto() {
    // A 120 ppm un paso son 6000 muestras.
    let a = renderizar(Banco::default().instantanea(&golpes_en(&[0, 3, 8, 14])), None);
    let v = arranques(&a);
    assert_eq!(v.len(), 4, "{v:?}");
    for (x, s) in v.iter().zip([0, 3, 8, 14]) {
        assert!(x.abs_diff(s * 6000) < 12, "{x} en vez de {}", s * 6000);
    }
}

#[test]
fn el_bucle_no_pierde_ni_repite_golpes() {
    let mut m = motor(&golpes_en(&[0, 4, 8, 12]));
    m.recibir(Orden::Tocar);
    let v = arranques(&tocar(&mut m, 7.99));
    assert_eq!(v.len(), 16);
    assert!(v.windows(2).all(|w| (w[1] - w[0]).abs_diff(24000) < 6), "{v:?}");
}

#[test]
fn balanceo_silencio_solo_y_pistas_calladas() {
    let mut p = golpes_en(&[0, 1]);
    p.balanceo = 1.0;
    let v = arranques(&renderizar(Banco::default().instantanea(&p), None));
    assert!(v[1].abs_diff(9000) < 12, "el paso impar se atrasa medio paso: {v:?}");
    let callado = |f: &dyn Fn(&mut Proyecto)| {
        let mut p = golpes_en(&[0]);
        f(&mut p);
        pico(&renderizar(Banco::default().instantanea(&p), None)) < 1e-4
    };
    assert!(!callado(&|_| {}));
    assert!(callado(&|p| p.canales[0].silencio = true));
    assert!(callado(&|p| p.pistas_calladas[0] = true));
    assert!(callado(&|p| p.mezcla[0].silencio = true));
    assert!(callado(&|p| {
        p.canales[0].pista = 1;
        p.mezcla[2].solo = true;
    }));
    assert!(!callado(&|p| {
        p.canales[0].pista = 1;
        p.mezcla[1].salida = 5;
        p.mezcla[1].solo = true;
    }), "el solo deja pasar por su grupo");
}

#[test]
fn la_automatizacion_mueve_el_volumen() {
    let mut p = con_canal(preajustes::buscar("Órgano suave").canal([0; 3]));
    p.patrones[0].notas[0].push(Nota { inicio: 0, duracion: COMPAS, tono: 60, fuerza: 1.0 });
    p.clips.push(Clip { pista: 0, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Patron(0) });
    p.automatizaciones.push(Automatizacion { nombre: "v".into(), destino: Destino::CanalVolumen(0), puntos: vec![(0, 0.0), (COMPAS, 1.0)] });
    p.clips.push(Clip { pista: 1, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Automatizacion(0) });
    let a = renderizar(Banco::default().instantanea(&p), None);
    let (x, y) = (pico(&a[4000..12000]), pico(&a[80000..92000]));
    assert!(x < y * 0.1, "{x} {y}");
}

#[test]
fn la_compresion_lateral_baja_la_otra_pista() {
    let nivel = |lateral: f32| {
        let mut p = con_canal(preajustes::buscar("Órgano suave").canal([0; 3]));
        p.agregar_canal(preajustes::buscar("Bombo largo").canal([0; 3]));
        p.canales[0].pista = 2;
        p.canales[1].pista = 1;
        p.mezcla[1].salida = 9;
        p.mezcla[9].silencio = true;
        let mut e = Efecto::nuevo(TipoEfecto::Compresor);
        (e.p[0], e.p[1], e.p[5]) = (-40.0, 20.0, lateral);
        p.mezcla[2].efectos[0] = Some(e);
        let mut m = motor(&p);
        m.recibir(Orden::NotaOn { canal: 0, tono: 60, fuerza: 0.3 });
        tocar(&mut m, 0.3);
        m.recibir(Orden::NotaOn { canal: 1, tono: 60, fuerza: 1.0 });
        tocar(&mut m, 0.05);
        pico(&tocar(&mut m, 0.05))
    };
    // La pista 14 no suena: sin señal lateral no hay compresión.
    assert!(nivel(1.0) < nivel(14.0) * 0.4);
}

#[test]
fn las_muestras_respetan_velocidad_y_corte() {
    let datos: Vec<[f32; 2]> = (0..44100 * 2).map(|i| [(i as f32 * 441.0 * std::f32::consts::TAU / 44100.0).sin() * 0.5; 2]).collect();
    let mut p = con_canal(Canal::nuevo("m", TipoInstrumento::Muestra, [0; 3]));
    p.clips.push(Clip { pista: 0, inicio: 0, duracion: COMPAS / 4, desfase: 0, contenido: Contenido::Audio(0) });
    let ins = Arc::new(Instantanea { proyecto: p, muestras: vec![Some(Arc::new(Muestra::nueva(44100.0, datos)))], plugins: Default::default() });
    let a = renderizar(ins, None);
    assert!(energia(&a[2000..22000], 441.0) > 5.0 * energia(&a[2000..22000], 480.0), "no cambia de tono con otra frecuencia de muestreo");
    assert!(pico(&a[25500..30000]) < 1e-3, "el clip corta la muestra donde termina");
}

#[test]
fn guardar_abrir_y_midi() {
    let p = crate::demo::cancion();
    let dir = std::env::temp_dir().join(format!("leito-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("demo.leito");
    p.guardar(&ruta).unwrap();
    assert_eq!(Proyecto::abrir(&ruta).unwrap(), p);
    std::fs::write(&ruta, "{ esto no es").unwrap();
    assert!(Proyecto::abrir(&ruta).is_err());

    let m = crate::midi::leer(&crate::midi::escribir(&p)).unwrap();
    assert!((m.tempo.unwrap() - p.tempo).abs() < 0.01);
    let bajo: usize = m.partes.iter().filter(|x| x.0 != 9 && x.1.iter().any(|n| n.tono < 50)).map(|x| x.1.len()).sum();
    assert_eq!(bajo, 32 * 6, "32 compases de bajo, seis notas cada uno");
    let bytes = crate::midi::escribir(&p);
    for corte in (0..bytes.len()).step_by(37) {
        let _ = crate::midi::leer(&bytes[..corte]);
    }
}

#[test]
fn borrar_corrige_las_referencias() {
    let mut p = crate::demo::cancion();
    p.automatizaciones.push(Automatizacion { nombre: "c".into(), destino: Destino::CanalParam(8, 3), puntos: vec![] });
    let bajo = p.canales[8].nombre.clone();
    p.borrar_canal(2);
    let Destino::CanalParam(c, _) = p.automatizaciones.last().unwrap().destino else { panic!() };
    assert_eq!(p.canales[c].nombre, bajo);
    p.borrar_patron(0);
    let antes = p.clone();
    p.normalizar();
    assert_eq!(p, antes, "sigue siendo válido");
}

#[test]
fn la_demo_suena_bien_medida() {
    let p = crate::demo::cancion();
    let a = renderizar(Banco::default().instantanea(&p), None);
    let seg = a.len() as f32 / FS as f32;
    let rms = |x: &[[f32; 2]]| (x.iter().flatten().map(|v| v * v).sum::<f32>() / (x.len() * 2) as f32).sqrt();
    let compas = (FS as f32 * 240.0 / p.tempo) as usize;
    for c in (0..40).step_by(4) {
        println!("compás {c:2}: {:.1} dB", 20.0 * rms(&a[c * compas..(c + 4) * compas]).log10());
    }
    println!("{seg:.0} s, pico {:.3}", pico(&a));
    assert!(pico(&a) <= 1.0);
    let coro = 20.0 * rms(&a[12 * compas..20 * compas]).log10();
    assert!((-20.0..-9.0).contains(&coro), "coro a {coro} dB");
}

/// Mide una canción por tramos: el puente debe ser más suave que el final. Compases de (inicio, cantidad).
fn medir_contraste(p: Proyecto, puente: (usize, usize), fin: (usize, usize)) {
    let a = renderizar(Banco::default().instantanea(&p), None);
    let compas = (FS as f32 * 240.0 / p.tempo) as usize;
    let nivel = |c: usize, n: usize| {
        let x = &a[c * compas..(c + n) * compas];
        20.0 * (x.iter().flatten().map(|v| v * v).sum::<f32>() / (x.len() * 2) as f32).sqrt().log10()
    };
    for c in (0..p.largo_cancion() as usize / COMPAS as usize).step_by(4) {
        println!("{} compás {c:2}: {:.1} dB", p.nombre, nivel(c, 4));
    }
    println!("{} pico {:.3}", p.nombre, pico(&a));
    assert!(pico(&a) <= 1.0);
    let (puente, fin) = (nivel(puente.0, puente.1), nivel(fin.0, fin.1));
    assert!((-16.0..-9.0).contains(&fin), "final a {fin} dB");
    assert!(fin > puente + 1.0, "el puente ({puente} dB) debe ser más suave que el final ({fin} dB)");
}

#[test]
fn neon_suena_bien_medida() {
    medir_contraste(crate::demo::neon(), (24, 4), (36, 8));
}

#[test]
fn paramo_suena_bien_medida() {
    medir_contraste(crate::demo::paramo(), (40, 4), (52, 8));
}

#[test]
fn soltar_suena_bien_medida() {
    medir_contraste(crate::demo::soltar(), (88, 8), (104, 16));
}

#[test]
fn marea_suena_bien_medida() {
    medir_contraste(crate::demo::marea(), (28, 4), (32, 8));
}

#[test]
fn cada_silaba_tiene_su_nota() {
    use crate::demo::*;
    for (letra, notas) in [SOLTAR_ESTROFA_1, SOLTAR_ESTROFA_2, SOLTAR_ANTES, SOLTAR_CORO, SOLTAR_PUENTE].into_iter().flatten() {
        assert_eq!(letra.split([' ', '-']).count(), notas.len(), "{letra}");
        // Ninguna se monta sobre la siguiente ni se sale de sus cuatro compases.
        assert!(notas.windows(2).all(|n| n[0].0 + n[0].1 <= n[1].0) && notas.last().is_some_and(|n| n.0 + n.1 <= 32), "{letra}");
    }
}

/// Va aparte porque mide con reloj: junto a las demás mediría la carga del equipo, no el motor.
#[test]
#[ignore = "correr sola: cargo test --release velocidad -- --ignored"]
fn velocidad_del_motor() {
    let ins = Banco::default().instantanea(&crate::demo::cancion());
    let t = std::time::Instant::now();
    let a = renderizar(ins, None);
    let veces = a.len() as f32 / FS as f32 / t.elapsed().as_secs_f32();
    println!("{veces:.1}x tiempo real");
    // Con 1x ya se cortaría; 4x deja margen para la ventana y otros programas.
    assert!(veces > 4.0, "solo {veces}x");
}

#[test]
fn los_proyectos_terminan_en_leito() {
    let r = |t: &str| con_extension(t.into()).to_string_lossy().to_string();
    assert_eq!([r("Mi canción"), r("Demo 1.2"), r("a.leito"), r("vieja.guacha"), r("A.LEITO")], ["Mi canción.leito", "Demo 1.2.leito", "a.leito", "vieja.guacha", "A.LEITO"]);
}
