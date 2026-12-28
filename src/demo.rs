//! Canción de demostración: «Río de madrugada», una cumbia electrónica compuesta para este programa.

use crate::modelo::*;
use crate::parametros::TipoEfecto as E;
use crate::preajustes::buscar;

const S: u32 = PASO;

/// Notas a partir de (paso, pasos que dura, tono).
fn linea(notas: &[(u32, u32, u8)], fuerza: f32) -> Vec<Nota> {
    notas
        .iter()
        .map(|&(p, d, t)| Nota { inicio: p * S, duracion: (d * S).saturating_sub(3).max(1), tono: t, fuerza: if p % 4 == 0 { fuerza } else { fuerza * 0.86 } })
        .collect()
}

/// Un compás escrito como dibujo: `X` fuerte, `x` normal, `.` silencio. Se repite `veces`.
fn golpes(dibujo: &str, tono: u8, veces: u32) -> Vec<Nota> {
    let mut v = vec![];
    for k in 0..veces {
        for (i, c) in dibujo.chars().enumerate() {
            let fuerza = match c {
                'X' => 0.95,
                'x' => 0.6,
                _ => continue,
            };
            v.push(Nota { inicio: k * COMPAS + i as u32 * S, duracion: S, tono, fuerza });
        }
    }
    v
}

fn efecto(tipo: E, valores: &[(usize, f32)]) -> Option<Efecto> {
    let mut e = Efecto::nuevo(tipo);
    for (i, v) in valores {
        e.p[*i] = *v;
    }
    Some(e)
}

/// Canales de percusión básicos para empezar de cero.
pub fn plantilla() -> Proyecto {
    let mut p = Proyecto::vacio();
    for (i, n) in ["Bombo redondo", "Aplauso", "Charles cerrado", "Guacharaca", "Bajo redondo", "Piano eléctrico"].iter().enumerate() {
        let mut c = buscar(n).canal(color_de(i));
        c.pista = i + 1;
        p.mezcla[i + 1].nombre = (*n).into();
        p.agregar_canal(c);
    }
    p
}

pub fn cancion() -> Proyecto {
    let mut p = Proyecto::vacio();
    p.nombre = "Río de madrugada".into();
    p.tempo = 98.0;
    p.balanceo = 0.12;
    p.patrones.clear();
    // (sonido, volumen, paneo, pista del mezclador)
    let canales = [
        ("Bombo redondo", 0.86, 0.0, 1),
        ("Aplauso", 0.62, 0.0, 2),
        ("Charles cerrado", 0.42, 0.15, 2),
        ("Charles abierto", 0.42, 0.15, 2),
        ("Guacharaca", 0.66, -0.3, 3),
        ("Conga abierta", 0.66, 0.35, 3),
        ("Conga seca", 0.55, 0.35, 3),
        ("Tambora", 0.66, -0.1, 3),
        ("Bajo redondo", 0.84, 0.0, 4),
        ("Órgano tropical", 0.56, -0.2, 5),
        ("Acordeón de luz", 0.70, 0.05, 6),
        ("Guitarra de nailon", 0.66, 0.3, 7),
        ("Colchón cálido", 0.58, 0.0, 8),
        ("Marimba", 0.62, -0.35, 7),
        ("Subida de ruido", 0.44, 0.0, 8),
        ("Platillo", 0.46, 0.0, 2),
    ];
    for (i, (n, v, pan, t)) in canales.iter().enumerate() {
        let mut c = buscar(n).canal(color_de(i));
        (c.volumen, c.paneo, c.pista) = (*v, *pan, *t);
        p.agregar_canal(c);
    }
    let [bombo, palma, ch, cha, gua, conga, seca, tamb, bajo, org, acor, guit, colch, mar, subida, plat] = std::array::from_fn(|i| i);

    let nuevo = |p: &mut Proyecto, nombre: &str, compases: u32, partes: Vec<(usize, Vec<Nota>)>| {
        let i = p.nuevo_patron();
        p.patrones[i].nombre = nombre.into();
        p.patrones[i].compases = compases;
        for (c, n) in partes {
            p.patrones[i].notas[c].extend(n);
        }
        i
    };

    let base = nuevo(&mut p, "Ritmo base", 1, vec![(bombo, golpes("X...X...X...X...", 60, 1)), (ch, golpes("..x...x...x...x.", 60, 1)), (cha, golpes("..............x.", 60, 1))]);
    let palmas = nuevo(&mut p, "Palmas", 1, vec![(palma, golpes("....X.......X...", 60, 1))]);
    let cumbia = nuevo(
        &mut p,
        "Cumbia",
        2,
        vec![
            (gua, golpes("X.xxX.xxX.xxX.xx", 60, 2)),
            (conga, [golpes("..X...X...X...X.", 60, 1), linea(&[(18, 1, 60), (22, 1, 60), (26, 1, 60), (29, 1, 57), (30, 1, 60), (31, 1, 62)], 0.85)].concat()),
            (seca, golpes("x..x....x..x....", 60, 2)),
            (tamb, linea(&[(7, 1, 60), (15, 1, 60), (23, 1, 60), (28, 1, 64), (30, 1, 62), (31, 1, 60)], 0.8)),
        ],
    );

    // Rueda de ocho compases: La menor, Fa, Do, Sol, La menor, Re menor, Mi, Mi.
    let acordes: [(u8, [u8; 3]); 8] =
        [(45, [57, 60, 64]), (41, [57, 60, 65]), (48, [55, 60, 64]), (43, [55, 59, 62]), (45, [57, 60, 64]), (38, [57, 62, 65]), (40, [56, 59, 64]), (40, [56, 59, 62])];
    let (mut nb, mut no, mut nc, mut ng) = (vec![], vec![], vec![], vec![]);
    for (i, (raiz, tri)) in acordes.iter().enumerate() {
        let c = i as u32 * 16;
        let quinta = if *raiz >= 43 { raiz - 5 } else { raiz + 7 };
        nb.extend(linea(&[(c, 3, *raiz), (c + 4, 2, *raiz), (c + 6, 2, quinta), (c + 8, 3, *raiz), (c + 12, 2, raiz + 12), (c + 14, 2, quinta)], 0.9));
        for t in tri {
            for paso in [2, 6, 10, 14] {
                no.extend(linea(&[(c + paso, 1, *t)], 0.8));
            }
            nc.extend(linea(&[(c, 16, *t)], 0.6));
        }
        let arpegio = [tri[0], tri[1], tri[2], tri[0] + 12, tri[2], tri[1], tri[2], tri[1]];
        for (k, t) in arpegio.iter().enumerate() {
            ng.extend(linea(&[(c + k as u32 * 2, 2, *t)], 0.72));
        }
    }
    let p_bajo = nuevo(&mut p, "Bajo", 8, vec![(bajo, nb)]);
    let p_org = nuevo(&mut p, "Órgano a contratiempo", 8, vec![(org, no)]);
    let p_col = nuevo(&mut p, "Colchón", 8, vec![(colch, nc)]);
    let p_gui = nuevo(&mut p, "Guitarra", 8, vec![(guit, ng)]);
    let estrofa = linea(
        &[
            (2, 2, 69), (4, 1, 72), (5, 3, 71), (8, 2, 69), (10, 4, 64),
            (18, 2, 65), (20, 1, 69), (21, 3, 67), (24, 2, 65), (26, 5, 60),
            (34, 2, 64), (36, 1, 67), (37, 3, 72), (40, 2, 71), (42, 2, 67), (44, 3, 64),
            (50, 2, 62), (52, 2, 67), (54, 2, 71), (56, 6, 69),
            (66, 2, 69), (68, 1, 76), (69, 3, 74), (72, 2, 72), (74, 4, 69),
            (82, 2, 65), (84, 2, 69), (86, 2, 74), (88, 3, 72), (92, 3, 69),
            (98, 2, 68), (100, 1, 71), (101, 3, 76), (104, 2, 74), (106, 2, 71), (108, 3, 68),
            (114, 2, 64), (116, 2, 68), (118, 2, 71), (120, 5, 74),
        ],
        0.8,
    );
    let p_mel = nuevo(&mut p, "Melodía", 8, vec![(acor, estrofa)]);
    let coro = linea(
        &[
            (0, 3, 76), (3, 1, 74), (4, 2, 72), (6, 2, 76), (8, 4, 81), (12, 2, 79), (14, 2, 76),
            (16, 3, 77), (19, 1, 76), (20, 2, 72), (22, 6, 69), (30, 2, 72),
            (32, 3, 79), (35, 1, 76), (36, 2, 72), (38, 2, 76), (40, 4, 79), (44, 2, 76), (46, 2, 72),
            (48, 3, 74), (51, 1, 71), (52, 2, 67), (54, 7, 74),
            (64, 3, 72), (67, 1, 74), (68, 2, 76), (70, 2, 72), (72, 4, 81), (76, 2, 83), (78, 2, 81),
            (80, 3, 77), (83, 1, 81), (84, 2, 77), (86, 6, 74), (94, 2, 72),
            (96, 3, 71), (99, 1, 72), (100, 2, 74), (102, 2, 76), (104, 4, 80), (108, 2, 76), (110, 2, 71),
            (112, 2, 68), (114, 2, 71), (116, 2, 74), (118, 8, 76),
        ],
        0.88,
    );
    let p_coro = nuevo(&mut p, "Coro", 8, vec![(acor, coro)]);
    let p_mar = nuevo(
        &mut p,
        "Marimba",
        2,
        vec![(mar, linea(&[(0, 1, 76), (3, 1, 76), (6, 1, 81), (8, 1, 76), (11, 1, 72), (14, 1, 76), (16, 1, 76), (19, 1, 72), (22, 1, 69), (26, 1, 72), (28, 1, 76), (30, 1, 72)], 0.7))],
    );
    let p_redoble = nuevo(&mut p, "Redoble", 1, vec![(tamb, linea(&[(8, 1, 60), (10, 1, 60), (11, 1, 62), (12, 1, 64), (13, 1, 64), (14, 1, 67), (15, 1, 69)], 0.95)), (palma, golpes("............x.xX", 60, 1))]);
    let p_subida = nuevo(&mut p, "Subida", 2, vec![(subida, linea(&[(0, 32, 60)], 0.8))]);
    let p_plat = nuevo(&mut p, "Platillo", 1, vec![(plat, golpes("X...............", 60, 1))]);

    // Mezcla.
    for (i, n) in [(1, "Bombo"), (2, "Batería"), (3, "Percusión"), (4, "Bajo"), (5, "Órgano"), (6, "Acordeón"), (7, "Cuerdas"), (8, "Ambiente"), (12, "Grupo armonía"), (15, "Sala"), (16, "Eco")] {
        p.mezcla[i].nombre = n.into();
    }
    p.mezcla[0].efectos[0] = efecto(E::Ecualizador, &[(0, 1.0), (1, 70.0), (6, 2.0), (7, 9000.0)]);
    p.mezcla[0].efectos[1] = efecto(E::Compresor, &[(0, -14.0), (1, 2.0), (2, 25.0), (3, 160.0), (4, 1.5)]);
    p.mezcla[0].efectos[2] = efecto(E::Limitador, &[(0, 2.5), (1, -0.5)]);
    p.mezcla[1].efectos[0] = efecto(E::Ecualizador, &[(0, 2.0), (1, 65.0), (2, -3.0), (3, 320.0)]);
    p.mezcla[3].efectos[0] = efecto(E::Ecualizador, &[(0, -3.0), (6, 1.5)]);
    p.mezcla[4].efectos[0] = efecto(E::Compresor, &[(0, -22.0), (1, 5.0), (2, 1.0), (3, 130.0), (5, 1.0)]);
    p.mezcla[4].efectos[1] = efecto(E::Distorsion, &[(1, 5.0), (2, 2600.0), (3, 0.35), (4, -1.0)]);
    p.mezcla[5].efectos[0] = efecto(E::Coro, &[(3, 0.35)]);
    p.mezcla[6].efectos[0] = efecto(E::Ecualizador, &[(0, -6.0), (1, 200.0), (4, 2.0)]);
    p.mezcla[8].efectos[0] = efecto(E::Filtro, &[(1, 9000.0), (2, 0.15)]);
    p.mezcla[12].efectos[0] = efecto(E::Compresor, &[(0, -26.0), (1, 3.0), (2, 1.0), (3, 190.0), (5, 1.0)]);
    p.mezcla[12].efectos[1] = efecto(E::Estereo, &[(0, 1.25), (1, 160.0)]);
    p.mezcla[15].efectos[0] = efecto(E::Reverberacion, &[(0, 0.62), (4, 1.0)]);
    p.mezcla[16].efectos[0] = efecto(E::Retardo, &[(0, 3.0), (1, 0.42), (2, 3200.0), (4, 1.0)]);
    p.mezcla[16].volumen = 0.62;
    for t in [5, 7, 8] {
        p.mezcla[t].salida = 12;
    }
    for (t, d, n) in [(2, 15, 0.12), (3, 15, 0.15), (5, 15, 0.12), (6, 15, 0.24), (6, 16, 0.22), (7, 15, 0.28), (7, 16, 0.12), (8, 15, 0.35), (16, 0, 0.0)] {
        if d > t {
            p.mezcla[t].envios.push(Envio { destino: d, nivel: n });
        }
    }

    // Arreglo: (fila, compás, compases, patrón).
    let arreglo = [
        (0, 4, 16, base), (0, 24, 16, base),
        (1, 12, 8, palmas), (1, 28, 8, palmas),
        (2, 2, 18, cumbia), (2, 22, 18, cumbia),
        (3, 4, 16, p_bajo), (3, 24, 16, p_bajo),
        (4, 4, 16, p_org), (4, 24, 16, p_org),
        (5, 0, 8, p_gui), (5, 20, 20, p_gui),
        (6, 0, 4, p_col), (6, 12, 12, p_col), (6, 28, 8, p_col),
        (7, 4, 8, p_mel), (7, 12, 8, p_coro), (7, 28, 8, p_coro),
        (8, 12, 8, p_mar), (8, 24, 12, p_mar),
        (9, 3, 1, p_redoble), (9, 11, 1, p_redoble), (9, 27, 1, p_redoble),
        (10, 10, 2, p_subida), (10, 22, 2, p_subida),
        (11, 4, 1, p_plat), (11, 12, 1, p_plat), (11, 24, 1, p_plat), (11, 28, 1, p_plat),
    ];
    for (pista, c, n, pat) in arreglo {
        let largo = p.patrones[pat].largo();
        // Los clips que no arrancan en un múltiplo del patrón entran en el compás que toca.
        let desfase = if largo == 8 * COMPAS { (c * COMPAS + 4 * COMPAS) % largo } else { 0 };
        let desfase = if [p_gui, p_col].contains(&pat) || largo == 8 * COMPAS { desfase } else { 0 };
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion: n * COMPAS, desfase, contenido: Contenido::Patron(pat) });
    }

    // El filtro del ambiente se abre en la introducción y en el puente.
    p.automatizaciones.push(Automatizacion {
        nombre: "Abrir ambiente".into(),
        destino: Destino::EfectoParam(8, 0, 1),
        puntos: vec![(0, 0.35), (4 * COMPAS, 0.9)],
    });
    p.automatizaciones.push(Automatizacion { nombre: "Cierre".into(), destino: Destino::PistaVolumen(0), puntos: vec![(0, 0.64), (3 * COMPAS, 0.5), (4 * COMPAS, 0.0)] });
    p.automatizaciones.push(Automatizacion { nombre: "Volumen inicial".into(), destino: Destino::PistaVolumen(0), puntos: vec![(0, 0.64)] });
    p.clips.push(Clip { pista: 12, inicio: 0, duracion: 4 * COMPAS, desfase: 0, contenido: Contenido::Automatizacion(0) });
    p.clips.push(Clip { pista: 12, inicio: 20 * COMPAS, duracion: 4 * COMPAS, desfase: 0, contenido: Contenido::Automatizacion(0) });
    p.clips.push(Clip { pista: 13, inicio: 0, duracion: COMPAS, desfase: 0, contenido: Contenido::Automatizacion(2) });
    p.clips.push(Clip { pista: 13, inicio: 36 * COMPAS, duracion: 4 * COMPAS, desfase: 0, contenido: Contenido::Automatizacion(1) });
    p.normalizar();
    p
}

/// «Neón en la Oriental»: house con filtros y sinte robótico, compuesto para este programa.
pub fn neon() -> Proyecto {
    use crate::parametros::sin::*;
    let mut p = Proyecto::vacio();
    p.nombre = "Neón en la Oriental".into();
    p.tempo = 118.0;
    p.balanceo = 0.08;
    p.patrones.clear();
    // (sonido, volumen, paneo, pista del mezclador, ajustes)
    type Ajustes = &'static [(usize, f32)];
    let canales: [(&str, f32, f32, usize, Ajustes); 13] = [
        ("Bombo seco", 0.92, 0.0, 1, &[(1, 0.0), (2, 0.9)]),
        ("Aplauso", 0.66, 0.0, 2, &[]),
        ("Charles cerrado", 0.66, 0.12, 2, &[]),
        ("Charles abierto", 0.72, -0.1, 2, &[]),
        ("Maraca", 0.58, -0.35, 2, &[]),
        ("Cencerro", 0.30, 0.4, 2, &[]),
        ("Bajo de sierra", 0.80, 0.0, 3, &[(CORTE, 520.0), (FD, 0.13), (S, 0.45), (DESLIZ, 0.02)]),
        ("Líder brillante", 0.50, 0.0, 4, &[(D, 0.18), (S, 0.25), (R, 0.12), (CORTE, 6500.0)]),
        ("Piano eléctrico", 0.58, -0.2, 5, &[]),
        // La «voz»: pulso y sierra por un pasabanda que el LFO mueve como una boca.
        ("Líder cuadrado", 0.78, 0.0, 6, &[(ONDA2, 0.0), (VOL2, 0.6), (FINO2, 6.0), (FILTRO, 1.0), (CORTE, 900.0), (RESON, 0.45), (ENVF, 0.35), (FA, 0.05), (FD, 0.16), (LFO_DEST, 1.0), (LFO_VEL, 3.93), (LFO_CANT, 0.3), (DESLIZ, 0.03)]),
        ("Pulso corto", 0.50, 0.3, 7, &[]),
        ("Colchón cálido", 0.46, 0.0, 8, &[]),
        ("Subida de ruido", 0.42, 0.0, 9, &[]),
    ];
    for (i, (n, v, pan, t, aj)) in canales.iter().enumerate() {
        let mut c = buscar(n).canal(color_de(i));
        (c.volumen, c.paneo, c.pista) = (*v, *pan, *t);
        for (k, x) in *aj {
            c.p[*k] = *x;
        }
        p.agregar_canal(c);
    }
    let [bombo, palma, ch, cha, maraca, cenc, bajo, golpe, piano, voz, pulso, colch, subida] = std::array::from_fn(|i| i);
    let nuevo = |p: &mut Proyecto, nombre: &str, compases: u32, partes: Vec<(usize, Vec<Nota>)>| {
        let i = p.nuevo_patron();
        p.patrones[i].nombre = nombre.into();
        p.patrones[i].compases = compases;
        for (c, n) in partes {
            p.patrones[i].notas[c].extend(n);
        }
        i
    };

    let p_bombo = nuevo(&mut p, "Bombo", 1, vec![(bombo, golpes("X...X...X...X...", 60, 1))]);
    let p_platos = nuevo(&mut p, "Platos", 1, vec![(cha, golpes("..X...X...X...X.", 60, 1)), (ch, golpes("x..xx..xx..xx.xx", 60, 1)), (maraca, golpes("xxxxxxxxxxxxxxxx", 60, 1))]);
    let p_palmas = nuevo(&mut p, "Palmas", 2, vec![(palma, [golpes("....X.......X...", 60, 1), linea(&[(20, 1, 60), (28, 1, 60), (31, 1, 60)], 0.95)].concat()), (cenc, linea(&[(3, 1, 60), (11, 1, 60), (14, 1, 60), (22, 1, 60), (27, 1, 60)], 0.7))]);

    // Fa menor 9, Do menor 7, La bemol mayor 7, Sol menor 7.
    let acordes: [(u8, [u8; 4]); 4] = [(41, [56, 60, 63, 67]), (36, [55, 58, 60, 63]), (44, [55, 60, 63, 68]), (43, [53, 58, 62, 67])];
    let (mut nb, mut ng, mut np, mut nc, mut na) = (vec![], vec![], vec![], vec![], vec![]);
    for (i, (r, tri)) in acordes.iter().enumerate() {
        let c = i as u32 * 16;
        nb.extend(linea(&[(c, 2, *r), (c + 3, 1, *r), (c + 5, 1, r + 12), (c + 6, 2, r + 10), (c + 9, 1, *r), (c + 10, 2, r + 7), (c + 13, 1, r + 12), (c + 14, 2, if i == 3 { r - 2 } else { r + 3 })], 0.92));
        for t in tri {
            ng.extend(linea(&[(c + 2, 1, *t), (c + 5, 2, *t), (c + 10, 1, *t), (c + 13, 2, *t)], 0.85));
            np.extend(linea(&[(c, 3, *t), (c + 7, 2, *t), (c + 11, 4, *t)], 0.66));
            nc.extend(linea(&[(c, 16, *t)], 0.6));
        }
        for (k, g) in [0, 2, 1, 3, 2, 0, 3, 1].iter().enumerate() {
            na.extend(linea(&[(c + k as u32 * 2 + 1, 1, tri[*g] + 12)], 0.7));
        }
    }
    let p_bajo = nuevo(&mut p, "Bajo", 4, vec![(bajo, nb)]);
    let p_golpe = nuevo(&mut p, "Golpes filtrados", 4, vec![(golpe, ng)]);
    let p_piano = nuevo(&mut p, "Piano", 4, vec![(piano, np)]);
    let p_colch = nuevo(&mut p, "Colchón", 4, vec![(colch, nc)]);
    let p_pulso = nuevo(&mut p, "Pulsos", 4, vec![(pulso, na)]);
    let voz_a = linea(
        &[
            (4, 3, 72), (8, 2, 75), (11, 4, 70), (18, 2, 67), (21, 2, 70), (24, 6, 72),
            (36, 3, 75), (40, 2, 79), (43, 4, 77), (50, 2, 74), (53, 2, 70), (56, 5, 67),
        ],
        0.85,
    );
    let voz_b = linea(
        &[
            (0, 1, 80), (2, 1, 79), (3, 3, 75), (8, 2, 72), (11, 3, 75), (16, 1, 79), (18, 1, 75), (19, 4, 70), (26, 2, 72), (29, 3, 67),
            (32, 1, 72), (34, 1, 75), (35, 3, 80), (40, 2, 79), (43, 3, 84), (48, 1, 82), (50, 1, 79), (51, 4, 74), (58, 2, 77), (61, 2, 74),
        ],
        0.9,
    );
    let p_voz_a = nuevo(&mut p, "Robot pregunta", 4, vec![(voz, voz_a)]);
    let p_voz_b = nuevo(&mut p, "Robot responde", 4, vec![(voz, voz_b)]);
    let p_redoble = nuevo(&mut p, "Redoble", 1, vec![(palma, golpes("x...x...x.x.xxXX", 60, 1))]);
    let p_subida = nuevo(&mut p, "Subida", 2, vec![(subida, linea(&[(0, 32, 60)], 0.8))]);

    for (i, n) in [(1, "Bombo"), (2, "Batería"), (3, "Bajo"), (4, "Golpes"), (5, "Piano"), (6, "Robot"), (7, "Pulsos"), (8, "Colchón"), (9, "Subidas"), (12, "Grupo filtro"), (15, "Sala"), (16, "Eco")] {
        p.mezcla[i].nombre = n.into();
    }
    p.mezcla[0].efectos[0] = efecto(E::Ecualizador, &[(0, 1.0), (1, 60.0), (2, -3.0), (3, 280.0), (4, 1.0), (5, 3000.0), (6, 3.5), (7, 8000.0)]);
    p.mezcla[0].efectos[1] = efecto(E::Compresor, &[(0, -14.0), (1, 2.0), (2, 25.0), (3, 140.0), (4, 1.5)]);
    p.mezcla[0].efectos[2] = efecto(E::Limitador, &[(0, 2.5), (1, -0.5)]);
    p.mezcla[3].efectos[0] = efecto(E::Compresor, &[(0, -24.0), (1, 5.0), (2, 1.0), (3, 120.0), (5, 1.0)]);
    p.mezcla[3].efectos[1] = efecto(E::Distorsion, &[(1, 8.0), (2, 3200.0), (3, 0.4), (4, -2.0)]);
    p.mezcla[4].efectos[0] = efecto(E::Fase, &[(0, 0.25), (3, 0.4)]);
    p.mezcla[5].efectos[0] = efecto(E::Coro, &[(3, 0.3)]);
    p.mezcla[6].efectos[0] = efecto(E::Distorsion, &[(1, 10.0), (2, 7000.0), (3, 0.5), (4, -2.0)]);
    p.mezcla[6].efectos[1] = efecto(E::Fase, &[(0, 0.6), (2, 0.55), (3, 0.35)]);
    p.mezcla[6].efectos[2] = efecto(E::Ecualizador, &[(0, -6.0), (1, 220.0), (4, 3.0), (5, 2600.0)]);
    // Todo el grupo pasa por un filtro que se abre y por un compresor que el bombo empuja.
    p.mezcla[12].efectos[0] = efecto(E::Filtro, &[(1, 15000.0), (2, 0.3)]);
    p.mezcla[12].efectos[1] = efecto(E::Compresor, &[(0, -32.0), (1, 6.0), (2, 1.0), (3, 210.0), (4, 3.0), (5, 1.0)]);
    p.mezcla[12].efectos[2] = efecto(E::Estereo, &[(0, 1.3), (1, 180.0)]);
    p.mezcla[15].efectos[0] = efecto(E::Reverberacion, &[(0, 0.55), (4, 1.0)]);
    p.mezcla[16].efectos[0] = efecto(E::Retardo, &[(0, 3.0), (1, 0.4), (2, 3500.0), (4, 1.0)]);
    p.mezcla[16].volumen = 0.6;
    for t in [4, 5, 7, 8] {
        p.mezcla[t].salida = 12;
    }
    for (t, d, n) in [(2, 15, 0.10), (4, 15, 0.12), (5, 15, 0.15), (6, 15, 0.16), (6, 16, 0.24), (7, 16, 0.25), (8, 15, 0.3), (9, 15, 0.3)] {
        p.mezcla[t].envios.push(Envio { destino: d, nivel: n });
    }

    for (pista, c, n, pat) in [
        (0, 0, 24, p_bombo), (0, 32, 16, p_bombo),
        (1, 4, 20, p_platos), (1, 32, 14, p_platos),
        (2, 8, 16, p_palmas), (2, 32, 12, p_palmas),
        (3, 8, 16, p_bajo), (3, 32, 12, p_bajo),
        (4, 0, 48, p_golpe),
        (5, 12, 12, p_piano), (5, 24, 20, p_piano),
        (6, 24, 20, p_colch),
        (7, 16, 8, p_voz_a), (7, 24, 8, p_voz_a), (7, 32, 12, p_voz_b),
        (8, 20, 4, p_pulso), (8, 36, 8, p_pulso),
        (9, 7, 1, p_redoble), (9, 15, 1, p_redoble), (9, 31, 1, p_redoble),
        (10, 6, 2, p_subida), (10, 30, 2, p_subida),
    ] {
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion: n * COMPAS, desfase: 0, contenido: Contenido::Patron(pat) });
    }
    let corte = Destino::EfectoParam(12, 0, 1);
    let maestra = Destino::PistaVolumen(0);
    for (nombre, destino, pista, c, puntos) in [
        ("Filtro: entrada", corte, 11, 0, vec![(0, 0.36), (6 * COMPAS, 0.68), (8 * COMPAS, 0.96)]),
        ("Filtro: puente", corte, 11, 24, vec![(0, 0.90), (COMPAS, 0.45), (5 * COMPAS, 0.60), (8 * COMPAS, 0.97)]),
        ("Bajar en el puente", Destino::PistaVolumen(12), 13, 24, vec![(0, 0.5), (6 * COMPAS, 0.5), (8 * COMPAS, 0.64)]),
        ("Filtro: salida", corte, 11, 44, vec![(0, 0.95), (4 * COMPAS, 0.34)]),
        ("Volumen inicial", maestra, 12, 0, vec![(0, 0.64), (COMPAS, 0.64)]),
        ("Cierre", maestra, 12, 46, vec![(0, 0.64), (2 * COMPAS, 0.0)]),
    ] {
        let i = p.automatizaciones.len();
        let duracion = puntos.last().map_or(COMPAS, |x| x.0);
        p.automatizaciones.push(Automatizacion { nombre: nombre.into(), destino, puntos });
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion, desfase: 0, contenido: Contenido::Automatizacion(i) });
    }
    p.normalizar();
    p
}

/// Canciones del menú Archivo → Ejemplos: (nombre, estilo, quién la arma).
/// Basta agregar una línea aquí para que aparezca en el menú, la línea de comandos y las pruebas.
pub const EJEMPLOS: &[(&str, &str, fn() -> Proyecto)] =
    &[("Río de madrugada", "Cumbia electrónica", cancion), ("Neón en la Oriental", "House", neon), ("Páramo a 174", "Drum and bass", paramo), ("Despacio se suelta", "Pop", soltar), ("Marea magenta", "Synthwave de tráiler", marea), ("Niebla en el embalse", "Cumbia · Surge XT · 96 ppm", niebla), ("Estepa de neón", "Canto de garganta · El Leito Lama", estepa), ("Gato de lata", "House · Leito Robot", lata)];

/// «Páramo a 174»: drum and bass atmosférico, compuesto para este programa.
pub fn paramo() -> Proyecto {
    use crate::parametros::sin::*;
    let mut p = Proyecto::vacio();
    p.nombre = "Páramo a 174".into();
    p.tempo = 174.0;
    p.patrones.clear();
    type Ajustes = &'static [(usize, f32)];
    // (sonido, volumen, paneo, pista del mezclador, ajustes)
    let canales: [(&str, f32, f32, usize, Ajustes); 15] = [
        ("Bombo seco", 0.92, 0.0, 1, &[(1, 1.0), (2, 0.6)]),
        ("Caja firme", 1.0, 0.0, 2, &[(1, 2.0), (3, 0.6), (4, 0.75)]),
        ("Caja abierta", 0.50, 0.1, 2, &[(1, 4.0), (2, 0.6)]),
        ("Charles cerrado", 0.78, 0.15, 3, &[]),
        ("Charles abierto", 0.66, -0.15, 3, &[]),
        ("Maraca", 0.46, -0.35, 3, &[]),
        ("Conga seca", 0.44, 0.4, 3, &[]),
        ("Platillo", 0.50, 0.0, 3, &[]),
        ("Subgrave", 0.74, 0.0, 4, &[(DESLIZ, 0.03)]),
        // Sierras muy desafinadas entre sí: el batido lento es el carácter de este bajo.
        ("Bajo ancho", 0.60, 0.0, 5, &[(SUB, 0.0), (VOCES, 4.0), (DESAFINAR, 34.0), (FINO2, -16.0), (CORTE, 800.0), (RESON, 0.3), (LFO_VEL, 0.73), (LFO_CANT, 0.35), (R, 0.08)]),
        ("Piano eléctrico", 0.62, -0.15, 6, &[]),
        ("Bruma", 0.50, 0.0, 7, &[(A, 0.4), (R, 1.6)]),
        ("Flauta de caña", 0.66, 0.1, 8, &[]),
        ("Campanas", 0.42, 0.3, 9, &[]),
        ("Subida de ruido", 0.42, 0.0, 10, &[]),
    ];
    for (i, (n, v, pan, t, aj)) in canales.iter().enumerate() {
        let mut c = buscar(n).canal(color_de(i));
        (c.volumen, c.paneo, c.pista) = (*v, *pan, *t);
        for (k, x) in *aj {
            c.p[*k] = *x;
        }
        p.agregar_canal(c);
    }
    let [bombo, caja, fantasma, ch, cha, maraca, conga, plat, sub, bajo, piano, bruma, flauta, camp, subida] = std::array::from_fn(|i| i);
    let nuevo = |p: &mut Proyecto, nombre: &str, compases: u32, partes: Vec<(usize, Vec<Nota>)>| {
        let i = p.nuevo_patron();
        p.patrones[i].nombre = nombre.into();
        p.patrones[i].compases = compases;
        for (c, n) in partes {
            p.patrones[i].notas[c].extend(n);
        }
        i
    };
    // Varios compases distintos seguidos.
    let compases = |dibujos: &[&str]| -> Vec<Nota> {
        dibujos.iter().enumerate().flat_map(|(k, d)| golpes(d, 60, 1).into_iter().map(move |n| Nota { inicio: n.inicio + k as u32 * COMPAS, ..n })).collect()
    };

    let p_ritmo = nuevo(
        &mut p,
        "Ritmo partido",
        4,
        vec![
            (bombo, compases(&["X.........X.....", "X.....x...X.....", "X.........X..x..", "X..x......X....."])),
            (caja, compases(&["....X.......X...", "....X.......X...", "....X.......X...", "....X.......X..X"])),
            (fantasma, compases(&[".......x.x.....x", ".x.....x.x......", ".......x.x....x.", ".x.....x..x...x."])),
        ],
    );
    let p_platos = nuevo(&mut p, "Platos", 2, vec![(ch, compases(&["X.x.X.x.X.x.X.x.", "X.x.X.xxX.x.X..."])), (cha, compases(&["................", "..............X."])), (maraca, golpes("x.xxx.xxx.xxx.xx", 60, 2))]);
    let p_conga = nuevo(&mut p, "Congas", 2, vec![(conga, compases(&["...X..x....X..x.", "..x..X....x..X.x"]))]);
    let p_redoble = nuevo(&mut p, "Redoble", 1, vec![(caja, golpes("x...x...x.x.xxXX", 60, 1))]);
    let p_plat = nuevo(&mut p, "Platillo", 1, vec![(plat, golpes("X...............", 60, 1))]);
    let p_subida = nuevo(&mut p, "Subida", 2, vec![(subida, linea(&[(0, 32, 60)], 0.8))]);

    // Dos compases por acorde: Mi menor 9, Do mayor 7, La menor 9, Si menor 7.
    let acordes: [(u8, [u8; 4]); 4] = [(28, [55, 59, 62, 66]), (36, [55, 59, 60, 64]), (33, [55, 59, 60, 64]), (35, [54, 57, 62, 66])];
    let (mut ns, mut nb, mut np, mut na, mut nc) = (vec![], vec![], vec![], vec![], vec![]);
    for (i, (r, voces)) in acordes.iter().enumerate() {
        let c = i as u32 * 32;
        let alto = if *r < 30 { r + 12 } else { *r };
        ns.extend(linea(&[(c, 9, *r), (c + 10, 5, *r), (c + 16, 9, *r), (c + 26, 6, *r)], 0.9));
        nb.extend(linea(&[(c, 6, alto), (c + 7, 2, alto + 12), (c + 10, 5, alto), (c + 16, 4, alto), (c + 21, 3, alto + 10), (c + 26, 3, alto + 7), (c + 29, 3, alto + 3)], 0.88));
        for (k, v) in voces.iter().enumerate() {
            // El piano rasguea un poco cada acorde.
            np.extend(linea(&[(c, 7, *v), (c + 11, 5, *v), (c + 22, 8, *v)], 0.66).into_iter().map(|n| Nota { inicio: n.inicio + k as u32 * 3, ..n }));
            na.extend(linea(&[(c, 32, *v)], 0.6));
        }
        for (k, g) in [0, 2, 3, 1, 2, 3, 1, 2, 0, 3].iter().enumerate() {
            nc.extend(linea(&[(c + k as u32 * 3, 2, voces[*g] + 12)], 0.62));
        }
    }
    let p_sub = nuevo(&mut p, "Subgrave", 8, vec![(sub, ns)]);
    let p_bajo = nuevo(&mut p, "Bajo rugoso", 8, vec![(bajo, nb)]);
    let p_piano = nuevo(&mut p, "Piano", 8, vec![(piano, np)]);
    let p_bruma = nuevo(&mut p, "Bruma", 8, vec![(bruma, na)]);
    let p_camp = nuevo(&mut p, "Campanas", 8, vec![(camp, nc)]);
    let flauta_a = linea(
        &[
            (4, 6, 71), (12, 4, 74), (18, 10, 78), (36, 6, 76), (44, 4, 79), (50, 4, 78), (56, 7, 74),
            (68, 6, 72), (76, 4, 76), (82, 10, 79), (98, 4, 78), (104, 4, 74), (110, 12, 71),
        ],
        0.78,
    );
    let flauta_b = linea(
        &[
            (0, 4, 83), (6, 4, 81), (12, 8, 78), (22, 4, 76), (28, 4, 78), (34, 4, 79), (40, 6, 76), (48, 10, 71),
            (64, 4, 84), (70, 4, 83), (76, 8, 79), (86, 4, 76), (92, 4, 79), (96, 6, 78), (104, 6, 81), (112, 14, 74),
        ],
        0.86,
    );
    let p_flauta_a = nuevo(&mut p, "Flauta lejana", 8, vec![(flauta, flauta_a)]);
    let p_flauta_b = nuevo(&mut p, "Flauta en la cima", 8, vec![(flauta, flauta_b)]);

    for (i, n) in
        [(1, "Bombo"), (2, "Caja"), (3, "Platos"), (4, "Subgrave"), (5, "Bajo"), (6, "Piano"), (7, "Bruma"), (8, "Flauta"), (9, "Campanas"), (10, "Subidas"), (12, "Grupo batería"), (13, "Grupo armonía"), (15, "Montaña"), (16, "Eco")]
    {
        p.mezcla[i].nombre = n.into();
    }
    p.mezcla[0].efectos[0] = efecto(E::Ecualizador, &[(0, 0.5), (1, 60.0), (2, -3.5), (3, 280.0), (4, 2.5), (5, 3500.0), (6, 3.0), (7, 9000.0)]);
    p.mezcla[0].efectos[1] = efecto(E::Compresor, &[(0, -13.0), (1, 2.0), (2, 20.0), (3, 110.0), (4, 1.5)]);
    p.mezcla[0].efectos[2] = efecto(E::Limitador, &[(0, 2.5), (1, -0.5), (2, 80.0)]);
    p.mezcla[2].efectos[0] = efecto(E::Ecualizador, &[(0, 1.0), (1, 200.0), (4, 5.0), (5, 3800.0)]);
    p.mezcla[4].efectos[0] = efecto(E::Compresor, &[(0, -26.0), (1, 6.0), (2, 0.5), (3, 90.0), (5, 1.0)]);
    // El subgrave ya cubre lo más bajo: aquí se corta para que no se estorben.
    p.mezcla[5].efectos[0] = efecto(E::Filtro, &[(0, 2.0), (1, 110.0), (2, 0.0)]);
    p.mezcla[5].efectos[1] = efecto(E::Distorsion, &[(1, 16.0), (2, 7000.0), (3, 0.65), (4, -5.0)]);
    p.mezcla[5].efectos[2] = efecto(E::Filtro, &[(1, 2600.0), (2, 0.3)]);
    p.mezcla[5].efectos[3] = efecto(E::Compresor, &[(0, -24.0), (1, 5.0), (2, 0.5), (3, 100.0), (5, 1.0)]);
    p.mezcla[6].efectos[0] = efecto(E::Coro, &[(3, 0.35)]);
    p.mezcla[12].efectos[0] = efecto(E::Compresor, &[(0, -18.0), (1, 3.0), (2, 12.0), (3, 80.0), (4, 2.5)]);
    p.mezcla[12].efectos[1] = efecto(E::Distorsion, &[(1, 5.0), (2, 14000.0), (3, 0.3), (4, -1.0)]);
    p.mezcla[13].efectos[0] = efecto(E::Ecualizador, &[(0, -6.0), (1, 180.0), (6, 2.0)]);
    p.mezcla[13].efectos[1] = efecto(E::Compresor, &[(0, -26.0), (1, 3.0), (2, 1.0), (3, 130.0), (5, 1.0)]);
    p.mezcla[13].efectos[2] = efecto(E::Estereo, &[(0, 1.35), (1, 200.0)]);
    p.mezcla[15].efectos[0] = efecto(E::Reverberacion, &[(0, 0.82), (2, 25.0), (3, 260.0), (4, 1.0)]);
    p.mezcla[16].efectos[0] = efecto(E::Retardo, &[(0, 3.0), (1, 0.45), (2, 3800.0), (4, 1.0)]);
    p.mezcla[16].volumen = 0.6;
    for t in [1, 2, 3] {
        p.mezcla[t].salida = 12;
    }
    for t in [6, 7, 9] {
        p.mezcla[t].salida = 13;
    }
    for (t, d, n) in [(2, 15, 0.10), (3, 15, 0.06), (6, 15, 0.25), (6, 16, 0.15), (7, 15, 0.35), (8, 15, 0.35), (8, 16, 0.28), (9, 15, 0.3), (9, 16, 0.3), (10, 15, 0.3)] {
        p.mezcla[t].envios.push(Envio { destino: d, nivel: n });
    }

    for (pista, c, n, pat) in [
        (0, 16, 24, p_ritmo), (0, 48, 20, p_ritmo),
        (1, 8, 32, p_platos), (1, 48, 20, p_platos),
        (2, 24, 16, p_conga), (2, 48, 16, p_conga),
        (3, 16, 24, p_sub), (3, 48, 16, p_sub),
        (4, 16, 24, p_bajo), (4, 48, 16, p_bajo),
        (5, 0, 16, p_piano), (5, 24, 48, p_piano),
        (6, 0, 72, p_bruma),
        (7, 8, 8, p_flauta_a), (7, 24, 16, p_flauta_a), (7, 40, 8, p_flauta_a), (7, 48, 16, p_flauta_b),
        (8, 32, 8, p_camp), (8, 40, 24, p_camp),
        (9, 15, 1, p_redoble), (9, 47, 1, p_redoble),
        (10, 14, 2, p_subida), (10, 46, 2, p_subida),
        (11, 16, 1, p_plat), (11, 32, 1, p_plat), (11, 48, 1, p_plat), (11, 56, 1, p_plat), (11, 64, 1, p_plat),
    ] {
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion: n * COMPAS, desfase: 0, contenido: Contenido::Patron(pat) });
    }
    let corte = Destino::EfectoParam(5, 2, 1);
    let maestra = Destino::PistaVolumen(0);
    let armonia = Destino::PistaVolumen(13);
    for (nombre, destino, pista, c, puntos) in [
        ("Bajo: se abre", corte, 12, 16, vec![(0, 0.52), (16 * COMPAS, 0.70), (24 * COMPAS, 0.80)]),
        ("Bajo: final", corte, 12, 48, vec![(0, 0.62), (4 * COMPAS, 0.80), (8 * COMPAS, 0.66), (12 * COMPAS, 0.84), (16 * COMPAS, 0.72)]),
        ("Volumen inicial", maestra, 13, 0, vec![(0, 0.64), (COMPAS, 0.64)]),
        ("Armonía: inicio", armonia, 14, 0, vec![(0, 0.64), (COMPAS, 0.64)]),
        ("Cierre", maestra, 13, 69, vec![(0, 0.64), (3 * COMPAS, 0.0)]),
    ] {
        let i = p.automatizaciones.len();
        let duracion = puntos.last().map_or(COMPAS, |x| x.0);
        p.automatizaciones.push(Automatizacion { nombre: nombre.into(), destino, puntos });
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion, desfase: 0, contenido: Contenido::Automatizacion(i) });
    }
    p.normalizar();
    p
}

/// Un verso de cuatro compases: la letra partida en sílabas y sus notas (corchea, corcheas que dura, tono).
/// El guion y el espacio separan sílabas; `_` une dos vocales que se cantan juntas.
pub type Verso = (&'static str, &'static [(u32, u32, u8)]);

pub const SOLTAR_ESTROFA_1: &[Verso] = &[
    ("Dos ta-zas frí-as en la co-ci-na", &[(2, 2, 62), (4, 2, 64), (6, 2, 62), (8, 3, 66), (11, 1, 64), (12, 2, 62), (14, 2, 64), (16, 2, 61), (18, 4, 64), (22, 4, 61)]),
    ("y_un si-len-cio que ya sa-be_ha-blar", &[(2, 2, 62), (4, 2, 62), (6, 3, 67), (9, 1, 66), (10, 2, 62), (12, 3, 64), (16, 2, 61), (18, 2, 64), (20, 7, 64)]),
    ("Nos da-mos la ra-zón por cos-tum-bre", &[(2, 2, 62), (4, 2, 64), (6, 2, 62), (8, 2, 66), (10, 2, 66), (12, 4, 69), (16, 2, 66), (18, 2, 64), (20, 4, 64), (24, 4, 61)]),
    ("y na-die quie-re vol-ver a_em-pe-zar", &[(2, 2, 62), (4, 3, 67), (7, 1, 66), (8, 3, 67), (11, 1, 66), (12, 2, 64), (14, 2, 62), (16, 2, 64), (18, 2, 66), (20, 8, 69)]),
];
pub const SOLTAR_ESTROFA_2: &[Verso] = &[
    ("Tu_a-bri-go si-gue de-trás de la puer-ta", &[(2, 2, 62), (4, 2, 64), (6, 2, 62), (8, 2, 66), (10, 1, 64), (11, 1, 62), (12, 3, 66), (15, 1, 64), (16, 2, 61), (18, 4, 64), (22, 4, 61)]),
    ("yo ya_a-pren-dí_a pa-sar sin mi-rar", &[(2, 2, 62), (4, 2, 62), (6, 2, 64), (8, 3, 67), (11, 1, 66), (12, 3, 62), (16, 2, 61), (18, 2, 64), (20, 7, 64)]),
    ("Fui-mos ve-ra-no_y tam-bién go-te-ra", &[(2, 2, 62), (4, 2, 64), (6, 2, 62), (8, 3, 66), (11, 1, 64), (12, 2, 66), (14, 2, 69), (16, 2, 66), (18, 4, 64), (22, 4, 61)]),
    ("las dos co-sas las voy a guar-dar", &[(2, 2, 62), (4, 2, 64), (6, 3, 67), (9, 1, 66), (10, 2, 64), (12, 3, 67), (16, 2, 64), (18, 2, 66), (20, 8, 69)]),
];
pub const SOLTAR_ANTES: &[Verso] = &[
    ("No_hay cul-pa-bles en es-ta_ha-bi-ta-ción", &[(2, 2, 67), (4, 2, 67), (6, 2, 67), (8, 2, 66), (10, 2, 64), (12, 2, 66), (14, 2, 67), (16, 2, 69), (18, 2, 66), (20, 8, 69)]),
    ("so-lo dos lu-ces que ba-jan la voz", &[(2, 2, 67), (4, 2, 69), (6, 2, 71), (8, 3, 71), (11, 1, 69), (12, 2, 67), (16, 2, 69), (18, 2, 71), (20, 2, 69), (22, 8, 73)]),
];
pub const SOLTAR_CORO: &[Verso] = &[
    ("Suel-ta des-pa-cio, que no se rom-pa", &[(0, 3, 74), (3, 3, 71), (6, 2, 69), (8, 4, 71), (12, 2, 67), (16, 2, 69), (18, 2, 71), (20, 2, 73), (22, 4, 76), (26, 4, 73)]),
    ("lo que_al-gu-na vez nos hi-zo bien", &[(0, 2, 73), (2, 2, 73), (4, 3, 76), (7, 1, 74), (8, 5, 73), (14, 2, 71), (16, 3, 74), (19, 3, 71), (22, 8, 66)]),
    ("A-bro la ma-no, no_es u-na de-rro-ta", &[(0, 3, 74), (3, 3, 71), (6, 2, 69), (8, 4, 71), (12, 2, 67), (14, 2, 69), (16, 2, 71), (18, 2, 73), (20, 2, 74), (22, 4, 76), (26, 4, 73)]),
    ("es de-jar que_el rí-o si-ga tam-bién", &[(0, 2, 74), (2, 2, 73), (4, 4, 74), (8, 2, 76), (10, 3, 78), (13, 1, 76), (14, 3, 74), (17, 1, 71), (18, 2, 69), (20, 10, 74)]),
];
pub const SOLTAR_PUENTE: &[Verso] = &[
    ("Que-da la mú-si-ca ba-ji-ta", &[(0, 4, 71), (4, 2, 69), (6, 2, 67), (8, 4, 71), (12, 2, 69), (14, 2, 67), (16, 2, 66), (18, 4, 69), (22, 6, 66)]),
    ("que-da_un a-diós sin por-ta-zo", &[(0, 4, 71), (4, 2, 69), (6, 2, 71), (8, 6, 74), (16, 2, 74), (18, 2, 71), (20, 4, 69), (24, 6, 66)]),
    ("Si_al-gún dí-a nos cru-za-mos", &[(0, 3, 71), (3, 3, 71), (6, 4, 74), (10, 2, 71), (14, 2, 69), (16, 2, 71), (18, 4, 74), (22, 6, 71)]),
    ("que nos que-de_el a-bra-zo", &[(0, 2, 69), (2, 2, 69), (4, 4, 73), (8, 2, 71), (10, 2, 73), (12, 8, 76), (20, 10, 73)]),
];

fn cantar(versos: &[Verso], fuerza: f32) -> Vec<Nota> {
    let corridas: Vec<_> = versos.iter().enumerate().flat_map(|(i, v)| v.1.iter().map(move |&(p, d, t)| (p + i as u32 * 32, d, t))).collect();
    lento(linea(&corridas, fuerza))
}

/// Al doble de largo: la voz y los acordes van a la mitad de la velocidad de la batería.
fn lento(notas: Vec<Nota>) -> Vec<Nota> {
    notas.into_iter().map(|n| Nota { inicio: n.inicio * 2, duracion: n.duracion * 2, ..n }).collect()
}

/// «Despacio se suelta»: pop con nu-disco, new wave y pop rock, compuesto para este programa.
/// El canal «Voz guía» lleva la melodía que se canta.
pub fn soltar() -> Proyecto {
    use crate::parametros::sin::*;
    let mut p = Proyecto::vacio();
    p.nombre = "Despacio se suelta".into();
    p.tempo = 160.0;
    p.patrones.clear();
    type Ajustes = &'static [(usize, f32)];
    // (sonido, volumen, paneo, pista del mezclador, ajustes)
    let canales: [(&str, f32, f32, usize, Ajustes); 15] = [
        ("Bombo redondo", 1.0, 0.0, 1, &[(2, 0.65)]),
        ("Caja abierta", 0.80, 0.0, 2, &[(1, 0.0), (2, 0.9)]),
        ("Aplauso", 0.46, 0.0, 2, &[]),
        ("Charles cerrado", 0.56, 0.15, 3, &[]),
        ("Charles abierto", 0.56, -0.12, 3, &[]),
        ("Tom", 0.62, -0.2, 2, &[]),
        ("Platillo", 0.46, 0.0, 3, &[]),
        ("Bajo de cuerda", 1.0, 0.0, 4, &[(0, 0.6), (1, 1.6)]),
        ("Tiple", 0.78, -0.45, 5, &[]),
        ("Guitarra de nailon", 0.60, 0.4, 6, &[(0, 0.9), (1, 2.2)]),
        ("Pulso corto", 0.44, 0.35, 7, &[]),
        ("Colchón cálido", 0.52, 0.0, 8, &[(CORTE, 2000.0), (A, 0.15), (R, 0.6)]),
        ("Flauta de caña", 0.78, 0.0, 9, &[(ONDA2, 0.0), (OCT2, 0.0), (VOL2, 0.32), (RUIDO, 0.03), (CORTE, 2600.0), (ENVF, 0.15), (A, 0.02), (LFO_CANT, 0.06), (DESLIZ, 0.04), (MONO, 1.0)]),
        ("Líder brillante", 0.72, -0.1, 10, &[]),
        ("Piano eléctrico", 0.56, 0.15, 11, &[]),
    ];
    for (i, (n, v, pan, t, aj)) in canales.iter().enumerate() {
        let mut c = buscar(n).canal(color_de(i));
        (c.volumen, c.paneo, c.pista) = (*v, *pan, *t);
        for (k, x) in *aj {
            c.p[*k] = *x;
        }
        p.agregar_canal(c);
    }
    let [bombo, caja, palma, ch, cha, tom, plat, bajo, limpia, rock, pulso, colch, voz, gancho, piano] = std::array::from_fn(|i| i);
    p.canales[voz].nombre = "Voz guía".into();
    p.canales[limpia].nombre = "Guitarra limpia".into();
    p.canales[rock].nombre = "Guitarra rock".into();
    let nuevo = |p: &mut Proyecto, nombre: &str, compases: u32, partes: Vec<(usize, Vec<Nota>)>| {
        let i = p.nuevo_patron();
        p.patrones[i].nombre = nombre.into();
        p.patrones[i].compases = compases;
        for (c, n) in partes {
            p.patrones[i].notas[c].extend(n);
        }
        i
    };

    // Batería: empuje recto de new wave en la estrofa, de pista de baile en el coro.
    let b_estrofa = nuevo(&mut p, "Batería estrofa", 2, vec![
        (bombo, linea(&[(0, 1, 60), (8, 1, 60), (10, 1, 60), (16, 1, 60), (22, 1, 60), (24, 1, 60)], 0.88)),
        (caja, golpes("....X.......X...", 60, 2)),
        (ch, golpes("X.x.X.x.X.x.X.x.", 60, 2)),
    ]);
    let b_coro = nuevo(&mut p, "Batería coro", 1, vec![
        (bombo, golpes("X...X...X...X...", 60, 1)),
        (caja, golpes("....X.......X...", 60, 1)),
        (palma, golpes("....X.......X...", 60, 1)),
        (ch, golpes("x...x...x...x...", 60, 1)),
        (cha, golpes("..X...X...X...X.", 60, 1)),
    ]);
    // A la mitad: la caja cae una sola vez por compás.
    let b_puente = nuevo(&mut p, "Batería puente", 2, vec![(bombo, golpes("X...............", 60, 2)), (palma, golpes("........x.......", 60, 2)), (ch, golpes("....x.......x...", 60, 2))]);
    let b_remate = nuevo(&mut p, "Remate de toms", 1, vec![(tom, linea(&[(8, 1, 67), (9, 1, 67), (10, 1, 64), (12, 1, 60), (13, 1, 60), (14, 2, 55)], 0.95))]);
    let b_plat = nuevo(&mut p, "Platillo", 1, vec![(plat, golpes("X...............", 60, 1))]);

    // (nota del bajo, voces del acorde)
    type Acorde = (u8, [u8; 4]);
    const SIM: Acorde = (35, [57, 59, 62, 66]);
    const FAM: Acorde = (42, [57, 61, 64, 66]);
    const SOL: Acorde = (43, [59, 62, 66, 67]);
    const LA: Acorde = (45, [57, 61, 64, 69]);
    const RE: Acorde = (38, [57, 62, 66, 69]);
    const MIM: Acorde = (40, [55, 59, 62, 64]);
    let estrofa = [SIM, FAM, SOL, LA];
    let antes = [MIM, FAM, SOL, LA];
    let coro = [SOL, LA, FAM, SIM, SOL, LA, RE, RE];
    let puente = [MIM, SIM, SOL, RE, MIM, SIM, LA, LA];
    let coda = [SOL, LA, RE, RE];

    // Cada acorde dura dos compases. `armar` repite el dibujo en ambos; `largo` lo escribe una vez, estirado.
    type Estilo<'a> = &'a dyn Fn(u32, &Acorde) -> Vec<Nota>;
    let armar = |acordes: &[Acorde], f: Estilo| -> Vec<Nota> { acordes.iter().flat_map(|a| [a, a]).enumerate().flat_map(|(i, a)| f(i as u32 * 16, a)).collect() };
    let largo = |acordes: &[Acorde], f: Estilo| -> Vec<Nota> { lento(acordes.iter().enumerate().flat_map(|(i, a)| f(i as u32 * 16, a)).collect()) };
    let corcheas = |c: u32, a: &Acorde| linea(&(0..8).map(|k| (c + k * 2, 2, if k == 7 { a.0 + 7 } else { a.0 })).collect::<Vec<_>>(), 0.78);
    let octavas = |c: u32, a: &Acorde| linea(&(0..8).map(|k| (c + k * 2, if k % 2 == 0 { 2 } else { 1 }, a.0 + [0, 12, 0, 12, 0, 12, 7, 12][k as usize])).collect::<Vec<_>>(), 0.95);
    let largas = |c: u32, a: &Acorde| linea(&[(c, 14, a.0)], 0.8);
    let sostenido = |c: u32, a: &Acorde| a.1.iter().flat_map(|t| linea(&[(c, 16, *t)], 0.62)).collect::<Vec<_>>();
    let punteo = |c: u32, a: &Acorde| linea(&[0, 2, 1, 3, 2, 1, 3, 2].iter().enumerate().map(|(k, g)| (c + k as u32 * 2, 3, a.1[*g] + 12)).collect::<Vec<_>>(), 0.68);
    let rasgueo = |c: u32, a: &Acorde| a.1.iter().skip(1).flat_map(|t| linea(&[(c + 2, 1, t + 12), (c + 6, 1, t + 12), (c + 7, 1, t + 12), (c + 10, 1, t + 12), (c + 14, 1, t + 12)], 0.8)).collect::<Vec<_>>();
    let quintas = |c: u32, a: &Acorde| [0, 7, 12].iter().flat_map(|d| linea(&(0..8).map(|k| (c + k * 2, 2, a.0 + d)).collect::<Vec<_>>(), 0.8)).collect::<Vec<_>>();
    let teclas = |c: u32, a: &Acorde| a.1.iter().flat_map(|t| linea(&[(c, 5, *t), (c + 6, 9, *t)], 0.62)).collect::<Vec<_>>();
    let gotas = |c: u32, a: &Acorde| linea(&(0..8).map(|k| (c + k * 2 + 1, 1, a.1[(k as usize * 3) % 4] + 12)).collect::<Vec<_>>(), 0.66);

    let e_bajo = nuevo(&mut p, "Bajo estrofa", 8, vec![(bajo, armar(&estrofa, &corcheas))]);
    let e_limpia = nuevo(&mut p, "Punteo estrofa", 8, vec![(limpia, armar(&estrofa, &punteo))]);
    let e_colch = nuevo(&mut p, "Colchón estrofa", 8, vec![(colch, largo(&estrofa, &sostenido))]);
    let a_todo = nuevo(&mut p, "Antes del coro", 8, vec![(bajo, armar(&antes, &corcheas)), (limpia, armar(&antes, &punteo)), (colch, largo(&antes, &sostenido)), (piano, largo(&antes, &teclas))]);
    let c_bajo = nuevo(&mut p, "Bajo coro", 16, vec![(bajo, armar(&coro, &octavas))]);
    let c_limpia = nuevo(&mut p, "Rasgueo disco", 16, vec![(limpia, armar(&coro, &rasgueo))]);
    let c_rock = nuevo(&mut p, "Quintas rock", 16, vec![(rock, armar(&coro, &quintas))]);
    let c_colch = nuevo(&mut p, "Colchón coro", 16, vec![(colch, largo(&coro, &sostenido))]);
    let c_gotas = nuevo(&mut p, "Pulsos coro", 16, vec![(pulso, armar(&coro, &gotas))]);
    let u_todo = nuevo(&mut p, "Puente", 16, vec![(bajo, largo(&puente, &largas)), (piano, largo(&puente, &teclas)), (colch, largo(&puente, &sostenido))]);
    // Al final queda sonando un solo acorde de Re: nada se corta de golpe.
    let f_todo = nuevo(&mut p, "Coda", 8, vec![
        (bajo, largo(&coda[..3], &largas)),
        (piano, largo(&coda[..3], &teclas)),
        (limpia, armar(&coda[..2], &punteo)),
        (colch, [largo(&coda[..2], &sostenido), lento(RE.1.iter().flat_map(|t| linea(&[(32, 30, *t)], 0.62)).collect())].concat()),
    ]);
    let riff = &[(0, 3, 78), (3, 3, 76), (6, 4, 74), (12, 2, 73), (14, 2, 74), (16, 6, 76), (24, 2, 73), (26, 4, 69), (32, 3, 74), (35, 3, 76), (38, 4, 78), (44, 2, 76), (46, 2, 74), (48, 8, 73), (58, 2, 69), (60, 3, 71)];
    let g_riff = nuevo(&mut p, "Gancho", 8, vec![(gancho, lento(linea(riff, 0.82)))]);
    let g_contra = nuevo(&mut p, "Respuesta del coro", 16, vec![(gancho, lento(linea(&[(28, 2, 81), (30, 2, 78), (32, 8, 76), (60, 2, 78), (62, 2, 76), (64, 8, 74), (92, 2, 81), (94, 2, 83), (96, 14, 81), (120, 2, 78), (122, 2, 76), (124, 4, 74)], 0.66)))]);

    let v1 = nuevo(&mut p, "Voz: estrofa 1", 16, vec![(voz, cantar(SOLTAR_ESTROFA_1, 0.8))]);
    let v2 = nuevo(&mut p, "Voz: estrofa 2", 16, vec![(voz, cantar(SOLTAR_ESTROFA_2, 0.8))]);
    let va = nuevo(&mut p, "Voz: antes del coro", 8, vec![(voz, cantar(SOLTAR_ANTES, 0.84))]);
    let vc = nuevo(&mut p, "Voz: coro", 16, vec![(voz, cantar(SOLTAR_CORO, 0.92))]);
    let vp = nuevo(&mut p, "Voz: puente", 16, vec![(voz, cantar(SOLTAR_PUENTE, 0.76))]);
    let vf = nuevo(&mut p, "Voz: despedida", 8, vec![(voz, lento(linea(&[(0, 3, 74), (3, 3, 71), (6, 2, 69), (8, 4, 71), (12, 4, 69), (32, 20, 66)], 0.7)))]);

    for (i, n) in [(1, "Bombo"), (2, "Caja"), (3, "Platos"), (4, "Bajo"), (5, "Guit. limpia"), (6, "Guit. rock"), (7, "Pulsos"), (8, "Colchón"), (9, "Voz"), (10, "Gancho"), (11, "Piano"), (12, "Grupo música"), (15, "Sala"), (16, "Eco")] {
        p.mezcla[i].nombre = n.into();
    }
    p.mezcla[0].efectos[0] = efecto(E::Ecualizador, &[(0, 3.0), (1, 80.0), (2, -2.5), (3, 320.0), (4, 1.5), (5, 3200.0), (6, 3.0), (7, 9000.0)]);
    p.mezcla[0].efectos[1] = efecto(E::Compresor, &[(0, -14.0), (1, 2.0), (2, 25.0), (3, 150.0), (4, 1.5)]);
    p.mezcla[0].efectos[2] = efecto(E::Limitador, &[(0, 1.5), (1, -0.5)]);
    p.mezcla[4].efectos[0] = efecto(E::Compresor, &[(0, -22.0), (1, 4.0), (2, 2.0), (3, 120.0), (4, 2.0), (5, 1.0)]);
    p.mezcla[4].efectos[1] = efecto(E::Distorsion, &[(1, 6.0), (2, 3000.0), (3, 0.35), (4, -1.0)]);
    p.mezcla[5].efectos[0] = efecto(E::Coro, &[(0, 0.9), (1, 0.6), (3, 0.5)]);
    p.mezcla[5].efectos[1] = efecto(E::Ecualizador, &[(0, -6.0), (1, 200.0), (6, 2.0)]);
    p.mezcla[6].efectos[0] = efecto(E::Distorsion, &[(0, 1.0), (1, 24.0), (2, 4200.0), (3, 0.9), (4, -10.0)]);
    p.mezcla[6].efectos[1] = efecto(E::Ecualizador, &[(0, -8.0), (1, 160.0), (4, 2.0), (5, 2200.0)]);
    p.mezcla[9].efectos[0] = efecto(E::Compresor, &[(0, -20.0), (1, 3.0), (2, 8.0), (3, 140.0), (4, 3.0)]);
    p.mezcla[9].efectos[1] = efecto(E::Ecualizador, &[(0, -4.0), (1, 180.0), (4, 3.0), (5, 2800.0)]);
    p.mezcla[10].efectos[0] = efecto(E::Fase, &[(0, 0.3), (3, 0.35)]);
    // La música se aparta un poco cuando entra la voz.
    p.mezcla[12].efectos[0] = efecto(E::Compresor, &[(0, -26.0), (1, 2.0), (2, 10.0), (3, 180.0), (5, 9.0)]);
    p.mezcla[12].efectos[1] = efecto(E::Estereo, &[(0, 1.3), (1, 180.0)]);
    p.mezcla[15].efectos[0] = efecto(E::Reverberacion, &[(0, 0.6), (2, 20.0), (4, 1.0)]);
    p.mezcla[16].efectos[0] = efecto(E::Retardo, &[(0, 3.0), (1, 0.38), (2, 3600.0), (4, 1.0)]);
    p.mezcla[16].volumen = 0.55;
    // El 9 debe quedar antes que el 12 para poder mandar sobre su compresor.
    for t in [5, 6, 7, 8, 10, 11] {
        p.mezcla[t].salida = 12;
    }
    for (t, d, n) in [(2, 15, 0.24), (5, 15, 0.15), (5, 16, 0.12), (6, 15, 0.12), (7, 16, 0.25), (8, 15, 0.25), (9, 15, 0.24), (9, 16, 0.18), (10, 15, 0.25), (10, 16, 0.2), (11, 15, 0.25)] {
        p.mezcla[t].envios.push(Envio { destino: d, nivel: n });
    }

    for (pista, c, n, pat) in [
        (0, 4, 27, b_estrofa), (0, 32, 16, b_coro), (0, 48, 23, b_estrofa), (0, 72, 16, b_coro), (0, 92, 11, b_puente), (0, 104, 16, b_coro),
        (1, 7, 1, b_remate), (1, 31, 1, b_remate), (1, 71, 1, b_remate), (1, 103, 1, b_remate),
        (2, 8, 1, b_plat), (2, 32, 1, b_plat), (2, 72, 1, b_plat), (2, 104, 1, b_plat), (2, 120, 1, b_plat),
        (3, 8, 16, e_bajo), (3, 48, 16, e_bajo),
        (4, 0, 24, e_limpia), (4, 48, 16, e_limpia),
        (5, 16, 8, e_colch), (5, 48, 16, e_colch),
        (6, 24, 8, a_todo), (6, 64, 8, a_todo), (6, 88, 16, u_todo), (6, 120, 8, f_todo),
        (7, 32, 16, c_bajo), (7, 72, 16, c_bajo), (7, 104, 16, c_bajo),
        (8, 32, 16, c_limpia), (8, 72, 16, c_limpia), (8, 104, 16, c_limpia),
        (9, 72, 16, c_rock), (9, 104, 16, c_rock),
        (10, 32, 16, c_colch), (10, 72, 16, c_colch), (10, 104, 16, c_colch),
        (11, 32, 16, c_gotas), (11, 72, 16, c_gotas), (11, 104, 16, c_gotas),
        (12, 0, 8, g_riff), (12, 72, 16, g_contra), (12, 104, 16, g_contra),
        (13, 8, 16, v1), (13, 24, 8, va), (13, 32, 16, vc), (13, 48, 16, v2), (13, 64, 8, va), (13, 72, 16, vc), (13, 88, 16, vp), (13, 104, 16, vc), (13, 120, 8, vf),
    ] {
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion: n * COMPAS, desfase: 0, contenido: Contenido::Patron(pat) });
    }
    let maestra = Destino::PistaVolumen(0);
    for (nombre, c, puntos) in [(
            // Las estrofas van un poco por debajo para que cada coro se abra.
            "Dinámica",
            0,
            vec![(0, 0.64), (7 * COMPAS, 0.64), (8 * COMPAS, 0.57), (30 * COMPAS, 0.57), (32 * COMPAS, 0.64), (47 * COMPAS, 0.64), (48 * COMPAS, 0.57), (70 * COMPAS, 0.57), (72 * COMPAS, 0.64)],
        ), ("Cierre", 124, vec![(0, 0.64), (4 * COMPAS, 0.0)])] {
        let i = p.automatizaciones.len();
        let duracion = puntos.last().map_or(COMPAS, |x| x.0);
        p.automatizaciones.push(Automatizacion { nombre: nombre.into(), destino: maestra, puntos });
        p.clips.push(Clip { pista: 14, inicio: c * COMPAS, duracion, desfase: 0, contenido: Contenido::Automatizacion(i) });
    }
    p.normalizar();
    p
}

/// «Marea magenta»: synthwave para un tráiler de acción, compuesto para este programa.
pub fn marea() -> Proyecto {
    use crate::parametros::sin::*;
    let mut p = Proyecto::vacio();
    p.nombre = "Marea magenta".into();
    p.tempo = 108.0;
    p.patrones.clear();
    type Ajustes = &'static [(usize, f32)];
    // (sonido, volumen, paneo, pista del mezclador, ajustes)
    let canales: [(&str, f32, f32, usize, Ajustes); 17] = [
        ("Bombo seco", 1.0, 0.0, 1, &[(1, -1.0), (2, 0.9)]),
        ("Caja abierta", 0.92, 0.0, 2, &[(1, -1.0), (2, 1.2)]),
        ("Charles cerrado", 0.78, 0.15, 3, &[]),
        ("Charles abierto", 0.74, -0.15, 3, &[]),
        ("Platillo", 0.62, 0.0, 3, &[(2, 2.0)]),
        ("Tom", 0.80, 0.0, 4, &[(2, 1.4)]),
        ("Caja firme", 0.62, 0.0, 4, &[]),
        ("Bombo largo", 0.74, 0.0, 5, &[(1, -7.0)]),
        ("Bajo de sierra", 0.84, 0.0, 6, &[(CORTE, 600.0), (FD, 0.11), (D, 0.2), (S, 0.35), (R, 0.05)]),
        ("Bajo ancho", 0.50, 0.0, 7, &[(SUB, 0.2), (CORTE, 650.0), (A, 0.03), (R, 0.8)]),
        ("Pulso corto", 0.72, 0.3, 8, &[]),
        ("Colchón cálido", 0.60, 0.0, 9, &[(CORTE, 2600.0), (A, 0.12), (R, 0.8)]),
        ("Líder brillante", 0.72, 0.0, 10, &[(CORTE, 6500.0), (S, 0.85), (LFO_VEL, 5.2), (LFO_CANT, 0.05), (R, 0.35)]),
        ("Líder cuadrado", 0.40, 0.0, 10, &[(OCT1, 1.0)]),
        ("Guitarra de nailon", 0.62, -0.3, 11, &[(0, 0.9), (1, 2.6)]),
        ("Subida de ruido", 0.50, 0.0, 13, &[]),
        ("Campanas", 0.46, -0.25, 14, &[]),
    ];
    for (i, (n, v, pan, t, aj)) in canales.iter().enumerate() {
        let mut c = buscar(n).canal(color_de(i));
        (c.volumen, c.paneo, c.pista) = (*v, *pan, *t);
        for (k, x) in *aj {
            c.p[*k] = *x;
        }
        p.agregar_canal(c);
    }
    let [bombo, caja, ch, cha, plat, tom, redob, impacto, bajo, ancho, pulso, colch, lider, octava, guit, subida, camp] = std::array::from_fn(|i| i);
    let nuevo = |p: &mut Proyecto, nombre: &str, compases: u32, partes: Vec<(usize, Vec<Nota>)>| {
        let i = p.nuevo_patron();
        p.patrones[i].nombre = nombre.into();
        p.patrones[i].compases = compases;
        for (c, n) in partes {
            p.patrones[i].notas[c].extend(n);
        }
        i
    };

    let golpe = nuevo(&mut p, "Impacto", 2, vec![(impacto, linea(&[(0, 8, 60)], 1.0)), (plat, linea(&[(0, 1, 60)], 0.9)), (tom, linea(&[(0, 2, 48)], 1.0)), (ancho, linea(&[(0, 24, 38)], 0.7))]);
    let latido = nuevo(&mut p, "Latido", 1, vec![(impacto, linea(&[(0, 2, 60), (3, 2, 60)], 0.7))]);
    let bateria = nuevo(&mut p, "Batería", 2, vec![
        (bombo, linea(&[(0, 1, 60), (6, 1, 60), (8, 1, 60), (16, 1, 60), (22, 1, 60), (24, 1, 60), (30, 1, 60)], 0.95)),
        (caja, golpes("....X.......X...", 60, 2)),
        (ch, golpes("x.xxx.xxx.xxx.xx", 60, 2)),
    ]);
    let bateria_final = nuevo(&mut p, "Batería final", 1, vec![(bombo, golpes("X...X...X...X.x.", 60, 1)), (caja, golpes("....X.......X...", 60, 1)), (ch, golpes("xxxxxxxxxxxxxxxx", 60, 1)), (cha, golpes("..X...X...X...X.", 60, 1))]);
    let toms = nuevo(&mut p, "Remate de toms", 1, vec![(tom, linea(&[(8, 1, 67), (9, 1, 67), (10, 1, 64), (11, 1, 64), (12, 1, 60), (13, 1, 60), (14, 2, 53)], 1.0))]);
    // Cada compás tiene el doble de golpes; el último se corta a la mitad y queda en silencio.
    let redoble = {
        let mut v = vec![];
        for (c, cada, hasta) in [(0u32, 8u32, 16u32), (1, 4, 16), (2, 2, 16), (3, 1, 8)] {
            for k in (0..hasta).step_by(cada as usize) {
                v.push(Nota { inicio: (c * 16 + k) * PASO, duracion: PASO, tono: 60, fuerza: 0.45 + 0.5 * (c * 16 + k) as f32 / 56.0 });
            }
        }
        nuevo(&mut p, "Redoble", 4, vec![(redob, v.clone()), (tom, v.into_iter().map(|n| Nota { tono: 53, ..n }).collect())])
    };
    let sube2 = nuevo(&mut p, "Subida", 2, vec![(subida, linea(&[(0, 32, 60)], 0.85))]);
    let platillo = nuevo(&mut p, "Platillo", 1, vec![(plat, golpes("X...............", 60, 1))]);

    type Acorde = (u8, [u8; 4]);
    const REM: Acorde = (38, [57, 62, 65, 69]);
    const SIB: Acorde = (34, [58, 62, 65, 70]);
    const SOLM: Acorde = (31, [58, 62, 67, 70]);
    const LA: Acorde = (33, [57, 61, 64, 69]);
    const DO: Acorde = (36, [55, 60, 64, 67]);
    const FA: Acorde = (29, [57, 60, 65, 69]);
    let tema = [REM, SIB, SOLM, LA];
    let cierre = [SIB, DO, REM, LA, SIB, DO, FA, LA];
    let quieto = [REM; 4];
    let armar = |acordes: &[Acorde], f: &dyn Fn(u32, &Acorde) -> Vec<Nota>| -> Vec<Nota> { acordes.iter().enumerate().flat_map(|(i, a)| f(i as u32 * 16, a)).collect() };
    // Semicorcheas con octavas: el motor de todo el tema.
    let motor = |c: u32, a: &Acorde| linea(&(0..16).map(|k| (c + k, 1, a.0 + if matches!(k, 3 | 7 | 11 | 14) { 12 } else { 0 })).collect::<Vec<_>>(), 0.9);
    let arpegio = |c: u32, a: &Acorde| linea(&(0..16).map(|k| (c + k, 1, a.1[[0, 1, 2, 3, 2, 1, 3, 2][k as usize % 8]] + if k >= 8 { 12 } else { 0 })).collect::<Vec<_>>(), 0.72);
    let sostenido = |c: u32, a: &Acorde| a.1.iter().flat_map(|t| linea(&[(c, 16, *t)], 0.7)).collect::<Vec<_>>();
    let pedal = |c: u32, a: &Acorde| linea(&[(c, 16, if a.0 < 34 { a.0 + 12 } else { a.0 })], 0.75);
    let quintas = |c: u32, a: &Acorde| [12, 19, 24].iter().flat_map(|d| linea(&[(c, 6, a.0 + d), (c + 6, 6, a.0 + d), (c + 12, 4, a.0 + d)], 0.85)).collect::<Vec<_>>();

    let q_arp = nuevo(&mut p, "Arpegio quieto", 4, vec![(pulso, armar(&quieto, &arpegio))]);
    let q_pedal = nuevo(&mut p, "Pedal", 4, vec![(ancho, armar(&quieto[..1], &|c, a| linea(&[(c, 62, a.0)], 0.7)))]);
    let q_camp = nuevo(&mut p, "Campanas", 4, vec![(camp, linea(&[(4, 8, 74), (14, 8, 77), (28, 8, 76), (36, 8, 74), (46, 12, 69)], 0.7))]);
    let t_bajo = nuevo(&mut p, "Bajo motor", 4, vec![(bajo, armar(&tema, &motor))]);
    let t_arp = nuevo(&mut p, "Arpegio", 4, vec![(pulso, armar(&tema, &arpegio))]);
    let t_colch = nuevo(&mut p, "Colchón", 4, vec![(colch, armar(&tema, &sostenido))]);
    let t_ancho = nuevo(&mut p, "Bajo ancho", 4, vec![(ancho, armar(&tema, &pedal))]);
    let t_guit = nuevo(&mut p, "Guitarra", 4, vec![(guit, armar(&tema, &quintas))]);
    let m_quieto: Vec<Nota> = armar(&quieto, &motor).into_iter().filter(|n| n.inicio < 56 * PASO).collect();
    let m_tension = nuevo(&mut p, "Tensión", 4, vec![(bajo, m_quieto), (colch, linea(&[(0, 16, 62), (0, 56, 57), (16, 16, 63), (32, 16, 65), (48, 8, 68)], 0.75))]);
    let f_todo = nuevo(&mut p, "Armonía final", 8, vec![(bajo, armar(&cierre, &motor)), (pulso, armar(&cierre, &arpegio)), (colch, armar(&cierre, &sostenido)), (ancho, armar(&cierre, &pedal)), (guit, armar(&cierre, &quintas))]);
    let mel_tema = linea(
        &[
            (0, 6, 74), (6, 2, 77), (8, 6, 76), (14, 2, 74), (16, 10, 70), (26, 2, 72), (28, 4, 74), (32, 6, 79), (38, 2, 77), (40, 4, 74), (44, 4, 70), (48, 8, 73), (56, 4, 76), (60, 4, 69),
            (64, 4, 81), (68, 4, 77), (72, 6, 74), (78, 2, 76), (80, 6, 77), (86, 6, 74), (92, 4, 70), (96, 4, 74), (100, 4, 79), (104, 6, 82), (110, 2, 81), (112, 10, 81), (122, 2, 79), (124, 4, 76),
        ],
        0.88,
    );
    let mel_final = linea(
        &[
            (0, 6, 77), (6, 6, 74), (12, 4, 70), (16, 6, 76), (22, 6, 79), (28, 4, 76), (32, 8, 81), (40, 4, 77), (44, 4, 74), (48, 10, 76), (58, 2, 73), (60, 4, 69),
            (64, 6, 82), (70, 6, 81), (76, 4, 77), (80, 6, 79), (86, 6, 76), (92, 4, 72), (96, 6, 77), (102, 4, 81), (106, 6, 84), (112, 12, 85), (124, 4, 81),
        ],
        0.95,
    );
    let l_tema = nuevo(&mut p, "Tema", 8, vec![(lider, mel_tema)]);
    let l_final = nuevo(&mut p, "Tema final", 8, vec![(lider, mel_final.clone()), (octava, mel_final)]);
    let ultimo = nuevo(&mut p, "Último golpe", 4, vec![
        (impacto, linea(&[(0, 8, 60)], 1.0)),
        (plat, linea(&[(0, 1, 60)], 1.0)),
        (ancho, linea(&[(0, 40, 26), (0, 40, 38)], 0.7)),
        (colch, [57, 62, 65, 69].iter().flat_map(|t| linea(&[(0, 36, *t)], 0.7)).collect()),
        (camp, linea(&[(16, 8, 74), (22, 8, 77), (28, 20, 69)], 0.6)),
    ]);

    for (i, n) in [(1, "Bombo"), (2, "Caja ochentera"), (3, "Platos"), (4, "Toms"), (5, "Impactos"), (6, "Bajo motor"), (7, "Bajo ancho"), (8, "Arpegio"), (9, "Colchón"), (10, "Líder"), (11, "Guitarra"), (12, "Grupo synth"), (13, "Subidas"), (14, "Campanas"), (15, "Sala grande"), (16, "Eco")] {
        p.mezcla[i].nombre = n.into();
    }
    p.mezcla[0].efectos[0] = efecto(E::Ecualizador, &[(0, 1.0), (1, 60.0), (2, -3.0), (3, 280.0), (4, 1.5), (5, 3200.0), (6, 4.5), (7, 8000.0)]);
    p.mezcla[0].efectos[1] = efecto(E::Compresor, &[(0, -13.0), (1, 2.0), (2, 25.0), (3, 140.0), (4, 1.5)]);
    p.mezcla[0].efectos[2] = efecto(E::Limitador, &[(0, 2.5), (1, -0.5)]);
    // Mucha sala y una compuerta al tempo: la cola se corta en seco antes del golpe siguiente.
    p.mezcla[2].efectos[0] = efecto(E::Reverberacion, &[(0, 0.85), (1, 0.2), (2, 0.0), (4, 0.45)]);
    p.mezcla[2].efectos[1] = efecto(E::Compuerta, &[(0, 4.0), (1, 0.7), (2, 0.25), (3, 1.0)]);
    p.mezcla[2].efectos[2] = efecto(E::Ecualizador, &[(0, 2.0), (1, 180.0), (4, 3.0), (5, 3500.0)]);
    p.mezcla[5].efectos[0] = efecto(E::Distorsion, &[(1, 8.0), (2, 3000.0), (3, 0.4), (4, -2.0)]);
    p.mezcla[6].efectos[0] = efecto(E::Compresor, &[(0, -26.0), (1, 6.0), (2, 0.5), (3, 110.0), (4, 2.0), (5, 1.0)]);
    p.mezcla[6].efectos[1] = efecto(E::Distorsion, &[(1, 9.0), (2, 4500.0), (3, 0.45), (4, -2.0)]);
    p.mezcla[7].efectos[0] = efecto(E::Compresor, &[(0, -26.0), (1, 4.0), (2, 1.0), (3, 160.0), (5, 1.0)]);
    p.mezcla[8].efectos[0] = efecto(E::Filtro, &[(1, 9000.0), (2, 0.3)]);
    p.mezcla[9].efectos[0] = efecto(E::Coro, &[(0, 0.6), (1, 0.6), (3, 0.5)]);
    p.mezcla[10].efectos[0] = efecto(E::Coro, &[(3, 0.3)]);
    p.mezcla[10].efectos[1] = efecto(E::Ecualizador, &[(0, -5.0), (1, 200.0), (4, 2.0), (5, 2800.0)]);
    p.mezcla[11].efectos[0] = efecto(E::Distorsion, &[(0, 1.0), (1, 26.0), (2, 4200.0), (3, 0.9), (4, -10.0)]);
    p.mezcla[11].efectos[1] = efecto(E::Ecualizador, &[(0, -8.0), (1, 150.0), (4, 2.0), (5, 2200.0)]);
    p.mezcla[12].efectos[0] = efecto(E::Compresor, &[(0, -28.0), (1, 4.0), (2, 1.0), (3, 190.0), (4, 1.0), (5, 1.0)]);
    p.mezcla[12].efectos[1] = efecto(E::Estereo, &[(0, 1.4), (1, 180.0)]);
    p.mezcla[15].efectos[0] = efecto(E::Reverberacion, &[(0, 0.88), (2, 30.0), (3, 160.0), (4, 1.0)]);
    p.mezcla[16].efectos[0] = efecto(E::Retardo, &[(0, 3.0), (1, 0.42), (2, 4200.0), (4, 1.0)]);
    p.mezcla[16].volumen = 0.6;
    for t in [8, 9, 11] {
        p.mezcla[t].salida = 12;
    }
    for (t, d, n) in [(4, 15, 0.22), (5, 15, 0.30), (8, 15, 0.12), (8, 16, 0.22), (9, 15, 0.25), (10, 15, 0.25), (10, 16, 0.25), (11, 15, 0.12), (13, 15, 0.3), (14, 15, 0.4), (14, 16, 0.3)] {
        p.mezcla[t].envios.push(Envio { destino: d, nivel: n });
    }

    for (pista, c, n, pat) in [
        (0, 0, 2, golpe), (0, 4, 2, golpe), (0, 8, 2, golpe), (0, 20, 2, golpe), (0, 28, 2, golpe), (0, 32, 2, golpe), (0, 40, 4, ultimo),
        (1, 1, 3, latido), (1, 6, 1, latido), (1, 30, 2, latido),
        (2, 8, 8, bateria), (2, 20, 8, bateria), (2, 32, 8, bateria_final),
        (3, 7, 1, toms), (3, 15, 1, toms), (3, 27, 1, toms), (3, 31, 1, toms), (3, 39, 1, toms),
        (4, 16, 4, redoble), (4, 24, 1, platillo), (4, 36, 1, platillo),
        (5, 6, 2, sube2), (5, 18, 1, sube2), (5, 30, 2, sube2),
        (6, 0, 4, q_camp), (6, 28, 4, q_camp),
        (7, 1, 3, q_pedal), (7, 28, 4, q_pedal),
        (8, 4, 4, q_arp), (8, 8, 8, t_arp), (8, 16, 3, q_arp), (8, 20, 8, t_arp),
        (9, 8, 8, t_bajo), (9, 16, 4, m_tension), (9, 20, 8, t_bajo), (9, 32, 8, f_todo),
        (10, 12, 4, t_colch), (10, 20, 8, t_colch),
        (11, 20, 8, t_ancho), (12, 24, 4, t_guit),
        (13, 20, 8, l_tema), (13, 32, 8, l_final),
    ] {
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion: n * COMPAS, desfase: 0, contenido: Contenido::Patron(pat) });
    }
    let corte = 19 * COMPAS + 8 * PASO;
    for (nombre, destino, pista, puntos) in [
        // Silencio total de medio compás justo antes del estallido.
        ("Corte a negro", Destino::PistaVolumen(0), 14, vec![(0, 0.60), (4 * COMPAS, 0.55), (7 * COMPAS, 0.57), (8 * COMPAS, 0.61), (16 * COMPAS, 0.61), (16 * COMPAS + 6, 0.55), (corte, 0.62), (corte + 6, 0.0), (20 * COMPAS - 2, 0.0), (20 * COMPAS - 1, 0.64), (28 * COMPAS, 0.64), (28 * COMPAS + PPN, 0.56), (31 * COMPAS, 0.58), (32 * COMPAS - 1, 0.64), (41 * COMPAS, 0.64), (44 * COMPAS, 0.0)]),
        ("Arpegio: se abre", Destino::EfectoParam(8, 0, 1), 15, vec![(0, 0.40), (4 * COMPAS, 0.40), (12 * COMPAS, 0.80), (16 * COMPAS, 0.55), (19 * COMPAS, 0.95), (44 * COMPAS, 0.95)]),
    ] {
        let i = p.automatizaciones.len();
        let duracion = puntos.last().map_or(COMPAS, |x| x.0);
        p.automatizaciones.push(Automatizacion { nombre: nombre.into(), destino, puntos });
        p.clips.push(Clip { pista, inicio: 0, duracion, desfase: 0, contenido: Contenido::Automatizacion(i) });
    }
    p.normalizar();
    p
}

/// Dónde está instalado Surge XT, si está.
pub fn surge() -> Option<std::path::PathBuf> {
    let v = |n: &str| std::env::var_os(n).map(std::path::PathBuf::from);
    let comunes = [
        v("USERPROFILE").map(|p| p.join("Documents").join("Plugins VST").join("Surge Synth Team")),
        v("CommonProgramFiles").map(|p| p.join("VST3").join("Surge Synth Team")),
        v("CommonProgramFiles").map(|p| p.join("VST3")),
        v("HOME").map(|p| p.join(".vst3")),
        Some("/usr/lib/vst3".into()),
        Some("/usr/local/lib/vst3".into()),
    ];
    let buscadas = crate::vst::buscar::Catalogo::leer().fichas().into_iter().filter(|f| f.nombre == "Surge XT" && f.formato == Formato::Vst3).map(|f| f.ruta.into());
    comunes.into_iter().flatten().map(|p| p.join("Surge XT.vst3")).chain(buscadas).find(|p| p.exists())
}

/// Un canal con Surge XT y uno de los sonidos que trae. Sin Surge instalado queda el canal, callado.
fn canal_surge(nombre: &str, sonido: &str, color: [u8; 3]) -> Canal {
    let ruta = surge().unwrap_or_else(|| "Surge XT.vst3".into());
    let mut c = Canal::de_plugin(
        Ficha { nombre: "Surge XT".into(), fabricante: "Surge Synth Team".into(), formato: Formato::Vst3, ruta: ruta.to_string_lossy().into(), clase: SURGE_CLASE.into(), instrumento: true },
        color,
    );
    c.nombre = nombre.into();
    // Los sonidos están junto al plugin en la versión portátil, y en una carpeta común en la instalada.
    let datos = ruta.parent().map(|p| p.join("SurgeXTData")).into_iter().chain(["C:/ProgramData/Surge XT", "/usr/share/surge-xt", "/usr/local/share/surge-xt"].map(std::path::PathBuf::from));
    let archivo = datos.map(|d| d.join("patches_factory").join(format!("{sonido}.fxp"))).find_map(|r| std::fs::read(r).ok());
    if let (Some(d), Some(p)) = (archivo.as_ref().and_then(|a| a.get(60..)), &mut c.plugin) {
        // Un .fxp son 60 bytes de encabezado y el mismo bloque que Surge guarda como estado.
        let mut e = (d.len() as u32).to_le_bytes().to_vec();
        e.extend(d);
        p.estado = Estado(e.into());
    }
    c
}

pub const SURGE_CLASE: &str = "01EFCDAB8291EBFA566D624153675854";

/// «Niebla en el embalse»: cumbia electrónica lenta. Bajo, acordes y melodías son de Surge XT;
/// la percusión, de este programa.
pub fn niebla() -> Proyecto {
    let mut p = Proyecto::vacio();
    p.nombre = "Niebla en el embalse".into();
    p.tempo = 96.0;
    p.balanceo = 0.14;
    p.patrones.clear();
    for (i, (n, s, v, pan, t)) in [
        ("Bajo de caucho", "Basses/Rubber Bass", 0.75, 0.0, 1),
        ("Colchón", "Pads/Pad 5", 0.68, 0.0, 2),
        ("Coro", "Pads/Choir Pad Thing", 0.80, 0.0, 2),
        ("Órgano a contratiempo", "Keys/Organ 3", 0.88, -0.25, 3),
        ("Madera", "Plucks/Woody", 1.05, 0.35, 4),
        ("Campana", "Plucks/Fantasy Bell", 0.66, -0.2, 4),
        ("Gaita", "Winds/Fake Ethno", 0.70, 0.08, 5),
        ("Flauta", "Winds/Dreamy Flute", 0.79, -0.12, 6),
    ]
    .into_iter()
    .enumerate()
    {
        let mut c = canal_surge(n, s, color_de(i));
        (c.volumen, c.paneo, c.pista) = (v, pan, t);
        p.agregar_canal(c);
    }
    for (n, v, pan, t) in [
        ("Bombo redondo", 0.86, 0.0, 7),
        ("Aplauso", 0.92, 0.0, 8),
        ("Charles cerrado", 0.98, 0.2, 9),
        ("Guacharaca", 0.76, -0.3, 9),
        ("Tambora", 0.74, -0.1, 8),
        ("Conga abierta", 0.76, 0.35, 8),
        ("Conga seca", 0.80, 0.35, 8),
        ("Platillo", 0.80, 0.0, 9),
        ("Subida de ruido", 0.34, 0.0, 10),
    ] {
        let mut c = buscar(n).canal(color_de(p.canales.len()));
        (c.volumen, c.paneo, c.pista) = (v, pan, t);
        p.agregar_canal(c);
    }
    let [bajo, colch, coro, org, madera, camp, gaita, flauta, bombo, aplauso, ch, guach, tambora, conga, seca, plat, subida] = std::array::from_fn(|i| i);

    type Acorde = (u8, [u8; 3]);
    const LAM: Acorde = (33, [57, 60, 64]);
    const SOL: Acorde = (31, [55, 59, 62]);
    const FA: Acorde = (29, [57, 60, 65]);
    const MIM: Acorde = (28, [55, 59, 64]);
    const MI: Acorde = (28, [56, 59, 64]);
    const REM: Acorde = (38, [57, 62, 65]);
    let vuelta_a = [LAM, SOL, FA, MIM, REM, FA, MI, LAM];
    let vuelta_b = [FA, SOL, LAM, LAM, FA, SOL, MI, MI];
    let armar = |acordes: &[Acorde], f: &dyn Fn(u32, &Acorde) -> Vec<Nota>| -> Vec<Nota> { acordes.iter().enumerate().flat_map(|(i, a)| f(i as u32 * 16, a)).collect() };
    // El bajo de cumbia: fundamental larga, quinta y octava.
    let tumbao = |c: u32, a: &Acorde| linea(&[(c, 6, a.0), (c + 8, 3, a.0 + 7), (c + 12, 3, a.0 + 12)], 0.9);
    let contratiempo = |c: u32, a: &Acorde| [2, 6, 10, 14].iter().flat_map(|k| a.1.iter().flat_map(move |t| linea(&[(c + k, 1, *t)], 0.75))).collect::<Vec<_>>();
    let sostenido = |c: u32, a: &Acorde| a.1.iter().flat_map(|t| linea(&[(c, 16, *t)], 0.75)).collect::<Vec<_>>();
    // Tres, tres, dos: el mismo pulso de la tambora.
    let punteo = |c: u32, a: &Acorde| linea(&[(c, 2, a.1[0] + 12), (c + 3, 2, a.1[1] + 12), (c + 6, 2, a.1[2] + 12), (c + 8, 2, a.1[1] + 12), (c + 11, 2, a.1[2] + 12), (c + 14, 2, a.1[0] + 24)], 0.75);

    let tema = linea(
        &[
            (0, 3, 76), (3, 1, 74), (4, 4, 72), (8, 3, 74), (11, 1, 72), (12, 4, 69), (16, 3, 71), (19, 1, 72), (20, 4, 74), (24, 7, 67),
            (32, 3, 72), (35, 1, 74), (36, 4, 76), (40, 3, 77), (43, 1, 76), (44, 4, 72), (48, 6, 71), (54, 2, 69), (56, 7, 64),
            (64, 3, 74), (67, 1, 76), (68, 4, 77), (72, 3, 81), (75, 1, 79), (76, 4, 77), (80, 3, 76), (83, 1, 77), (84, 4, 76), (88, 6, 72), (94, 2, 74),
            (96, 4, 76), (100, 2, 74), (102, 2, 72), (104, 4, 71), (108, 4, 68), (112, 11, 69),
        ],
        0.85,
    );
    // Una tercera por debajo; sobre el Mi mayor sigue las notas del acorde.
    let segunda = linea(
        &[
            (0, 3, 72), (3, 1, 71), (4, 4, 69), (8, 3, 71), (11, 1, 69), (12, 4, 64), (16, 3, 67), (19, 1, 69), (20, 4, 71), (24, 7, 62),
            (32, 3, 69), (35, 1, 71), (36, 4, 72), (40, 3, 74), (43, 1, 72), (44, 4, 69), (48, 6, 67), (54, 2, 65), (56, 7, 59),
            (64, 3, 71), (67, 1, 72), (68, 4, 74), (72, 3, 77), (75, 1, 76), (76, 4, 74), (80, 3, 72), (83, 1, 74), (84, 4, 72), (88, 6, 69), (94, 2, 71),
            (96, 8, 71), (104, 4, 68), (108, 4, 64), (112, 11, 64),
        ],
        0.75,
    );
    let respuesta = linea(
        &[
            (0, 6, 81), (6, 2, 79), (8, 4, 77), (12, 4, 76), (16, 6, 79), (22, 2, 77), (24, 8, 74), (32, 6, 76), (38, 2, 74), (40, 4, 72), (44, 4, 76), (48, 14, 81),
            (64, 6, 84), (70, 2, 83), (72, 4, 81), (76, 4, 77), (80, 6, 83), (86, 2, 81), (88, 8, 79), (96, 6, 80), (102, 2, 83), (104, 8, 80), (112, 8, 76), (120, 4, 71), (124, 4, 74),
        ],
        0.82,
    );
    let contesta = linea(&[(52, 2, 76), (54, 2, 74), (56, 6, 72), (116, 2, 76), (118, 2, 74), (120, 2, 71), (122, 6, 68)], 0.7);

    let nuevo = |p: &mut Proyecto, nombre: &str, compases: u32, partes: Vec<(usize, Vec<Nota>)>| {
        let i = p.nuevo_patron();
        p.patrones[i].nombre = nombre.into();
        p.patrones[i].compases = compases;
        for (c, n) in partes {
            p.patrones[i].notas[c].extend(n);
        }
        i
    };
    let bruma = nuevo(&mut p, "Bruma", 4, vec![(colch, armar(&[LAM, LAM, FA, MIM], &sostenido)), (camp, linea(&[(4, 6, 76), (14, 6, 81), (28, 4, 79), (36, 6, 77), (46, 6, 72), (56, 8, 71)], 0.65))]);
    let raspa = nuevo(&mut p, "Guacharaca", 1, vec![(guach, golpes("X.xxX.xxX.xxX.xx", 60, 1))]);
    let ritmo = nuevo(&mut p, "Cumbia", 2, vec![
        (bombo, golpes("X.......X.......", 60, 2)),
        (tambora, golpes("......x.....x.x.", 60, 2)),
        (conga, linea(&[(4, 1, 60), (12, 1, 60), (14, 1, 60), (20, 1, 60), (28, 1, 60), (30, 1, 62)], 0.8)),
        (seca, golpes("..x...x...x.....", 60, 2)),
        (ch, golpes("..x...x...x...x.", 60, 2)),
    ]);
    let ritmo_final = nuevo(&mut p, "Cumbia final", 1, vec![(bombo, golpes("X...X...X...X...", 60, 1)), (aplauso, golpes("....X.......X...", 60, 1))]);
    let llamada = nuevo(&mut p, "Llamada", 1, vec![(tambora, linea(&[(8, 1, 60), (10, 1, 60), (11, 1, 62), (12, 1, 64), (14, 1, 64), (15, 1, 67)], 0.9))]);
    let sube = nuevo(&mut p, "Subida", 2, vec![(subida, linea(&[(0, 32, 60)], 0.8))]);
    let golpe = nuevo(&mut p, "Platillo", 1, vec![(plat, golpes("X...............", 60, 1))]);
    let base_a = nuevo(&mut p, "Bajo y órgano", 8, vec![(bajo, armar(&vuelta_a, &tumbao)), (org, armar(&vuelta_a, &contratiempo))]);
    let base_b = nuevo(&mut p, "Bajo y órgano B", 8, vec![(bajo, armar(&vuelta_b, &tumbao)), (org, armar(&vuelta_b, &contratiempo))]);
    let aire_a = nuevo(&mut p, "Colchón A", 8, vec![(colch, armar(&vuelta_a, &sostenido))]);
    let aire_b = nuevo(&mut p, "Colchón B", 8, vec![(colch, armar(&vuelta_b, &sostenido))]);
    let mad_a = nuevo(&mut p, "Madera A", 8, vec![(madera, armar(&vuelta_a, &punteo))]);
    let mad_b = nuevo(&mut p, "Madera B", 8, vec![(madera, armar(&vuelta_b, &punteo))]);
    let m_gaita = nuevo(&mut p, "Gaita", 8, vec![(gaita, tema)]);
    let m_segunda = nuevo(&mut p, "Flauta segunda", 8, vec![(flauta, segunda)]);
    let m_flauta = nuevo(&mut p, "Flauta y respuesta", 8, vec![(flauta, respuesta), (gaita, contesta)]);
    let calma = nuevo(&mut p, "Calma", 4, vec![(coro, armar(&[FA, SOL, LAM, MI], &sostenido)), (colch, armar(&[FA, SOL, LAM, MI], &sostenido)), (flauta, linea(&[(8, 8, 72), (24, 8, 71), (32, 12, 69), (48, 6, 68), (54, 8, 64)], 0.65))]);
    let coros = nuevo(&mut p, "Coro", 8, vec![(coro, armar(&vuelta_a, &sostenido))]);
    let adios = nuevo(&mut p, "Se levanta la niebla", 4, vec![
        (bajo, linea(&[(0, 30, 33)], 0.85)),
        (colch, armar(&[LAM, LAM, FA], &sostenido).into_iter().chain(LAM.1.iter().flat_map(|t| linea(&[(48, 10, *t)], 0.65))).collect()),
        (camp, linea(&[(4, 6, 76), (14, 6, 81), (28, 4, 79), (36, 6, 77), (48, 10, 69)], 0.6)),
    ]);

    for (i, n) in [(1, "Bajo"), (2, "Ambiente"), (3, "Órgano"), (4, "Punteos"), (5, "Gaita"), (6, "Flauta"), (7, "Bombo"), (8, "Tambores"), (9, "Raspa y platos"), (10, "Subidas"), (15, "Sala"), (16, "Eco")] {
        p.mezcla[i].nombre = n.into();
    }
    p.mezcla[0].efectos[0] = efecto(E::Ecualizador, &[(0, -0.5), (1, 70.0), (2, -2.0), (3, 320.0), (4, 1.0), (5, 3000.0), (6, 2.5), (7, 9000.0)]);
    p.mezcla[0].efectos[1] = efecto(E::Compresor, &[(0, -14.0), (1, 2.0), (2, 25.0), (3, 150.0), (4, 2.0)]);
    p.mezcla[0].efectos[2] = efecto(E::Limitador, &[(0, 0.5), (1, -0.6)]);
    p.mezcla[1].efectos[0] = efecto(E::Compresor, &[(0, -24.0), (1, 4.0), (2, 2.0), (3, 120.0), (4, 1.0), (5, 7.0)]);
    p.mezcla[2].efectos[0] = efecto(E::Filtro, &[(1, 6000.0)]);
    p.mezcla[2].efectos[1] = efecto(E::Compresor, &[(0, -30.0), (1, 3.0), (2, 2.0), (3, 220.0), (5, 7.0)]);
    p.mezcla[2].efectos[2] = efecto(E::Ecualizador, &[(0, -5.0), (1, 180.0)]);
    p.mezcla[3].efectos[0] = efecto(E::Ecualizador, &[(0, -6.0), (1, 200.0), (4, 1.5), (5, 2200.0)]);
    p.mezcla[4].efectos[0] = efecto(E::Ecualizador, &[(0, -4.0), (1, 200.0), (6, 2.0)]);
    p.mezcla[15].efectos[0] = efecto(E::Reverberacion, &[(0, 0.82), (2, 25.0), (3, 220.0), (4, 1.0)]);
    p.mezcla[16].efectos[0] = efecto(E::Retardo, &[(0, 3.0), (1, 0.40), (2, 3800.0), (4, 1.0)]);
    p.mezcla[16].volumen = 0.6;
    for (t, d, n) in [(2, 15, 0.20), (3, 15, 0.08), (4, 15, 0.20), (4, 16, 0.22), (5, 15, 0.16), (5, 16, 0.16), (6, 15, 0.16), (6, 16, 0.14), (8, 15, 0.14), (9, 15, 0.06), (10, 15, 0.3)] {
        p.mezcla[t].envios.push(Envio { destino: d, nivel: n });
    }

    for (pista, c, n, pat) in [
        (0, 0, 4, bruma), (0, 4, 8, aire_a), (0, 12, 8, aire_a), (0, 20, 8, aire_b), (0, 28, 4, calma), (0, 32, 8, aire_a), (0, 40, 4, adios),
        (1, 2, 26, raspa), (1, 31, 11, raspa),
        (2, 4, 24, ritmo), (2, 32, 8, ritmo), (3, 32, 8, ritmo_final),
        (4, 3, 1, llamada), (4, 11, 1, llamada), (4, 19, 1, llamada), (4, 31, 1, llamada), (4, 39, 1, llamada),
        (5, 12, 1, golpe), (5, 20, 1, golpe), (5, 32, 1, golpe), (5, 40, 1, golpe), (6, 18, 2, sube), (6, 30, 2, sube),
        (7, 4, 8, base_a), (7, 12, 8, base_a), (7, 20, 8, base_b), (7, 32, 8, base_a),
        (8, 8, 4, mad_a), (8, 20, 8, mad_b), (8, 32, 8, mad_a),
        (9, 12, 8, m_gaita), (9, 20, 8, m_flauta), (9, 32, 8, m_gaita), (10, 32, 8, m_segunda), (11, 32, 8, coros),
    ] {
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion: n * COMPAS, desfase: 0, contenido: Contenido::Patron(pat) });
    }
    // La niebla: el ambiente empieza tapado, se abre con el ritmo y se vuelve a cerrar al final.
    let i = p.automatizaciones.len();
    p.automatizaciones.push(Automatizacion { nombre: "La niebla se abre".into(), destino: Destino::EfectoParam(2, 0, 1), puntos: vec![(0, 0.45), (4 * COMPAS, 0.65), (12 * COMPAS, 0.80), (28 * COMPAS, 0.70), (32 * COMPAS, 0.95), (40 * COMPAS, 0.95), (44 * COMPAS, 0.40)] });
    p.clips.push(Clip { pista: 12, inicio: 0, duracion: 44 * COMPAS, desfase: 0, contenido: Contenido::Automatizacion(i) });
    p.normalizar();
    p
}

/// Un canal con El Leito Lama. `ajustes` van como los guarda el plugin.
fn canal_lama(nombre: &str, ajustes: &[(&str, f32)], color: [u8; 3]) -> Canal {
    canal_propio(crate::vst::buscar::ficha_lama(), nombre, ajustes, color)
}

/// Un canal con uno de los plugins que vienen con el programa.
fn canal_propio(ficha: Ficha, nombre: &str, ajustes: &[(&str, f32)], color: [u8; 3]) -> Canal {
    let mut c = Canal::de_plugin(ficha, color);
    c.nombre = nombre.into();
    let t = format!(r#"{{"version":"1.0.0","params":{{{}}},"fields":{{}}}}"#, ajustes.iter().map(|(n, v)| if *n == "palabra" { format!(r#""{n}":{{"i32":{v}}}"#) } else { format!(r#""{n}":{{"f32":{v:?}}}"#) }).collect::<Vec<_>>().join(","));
    let mut e = (t.len() as u32).to_le_bytes().to_vec();
    e.extend(t.into_bytes());
    if let Some(p) = &mut c.plugin {
        p.estado = Estado(e.into());
    }
    c
}

/// El número con que los plugins propios conocen un parámetro.
fn param_lama(id: &str) -> usize {
    (id.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) & 0x7fff_ffff) as usize
}

/// «Estepa de neón»: tecno a galope con canto de garganta. Todas las voces son de El Leito Lama.
pub fn estepa() -> Proyecto {
    let mut p = Proyecto::vacio();
    p.nombre = "Estepa de neón".into();
    p.tempo = 124.0;
    p.patrones.clear();
    let voces: [(&str, f32, f32, usize, &[(&str, f32)]); 5] = [
        ("Garganta grave", 0.90, 0.0, 1, &[("garganta", 0.7), ("silabas", 0.0), ("vocal", 0.2), ("cabeza", 0.32), ("vibrato", 0.1), ("deslizar", 0.3), ("eco", 0.1), ("volumen", 0.7)]),
        ("Silbo de armónicos", 0.60, 0.1, 2, &[("garganta", 1.0), ("silabas", 0.0), ("vocal", 0.2), ("cabeza", 0.55), ("vibrato", 0.15), ("deslizar", 0.2), ("eco", 0.3), ("volumen", 0.7)]),
        ("Canto largo", 0.62, 0.0, 3, &[("garganta", 0.0), ("silabas", 0.5), ("vocal", 0.5), ("cabeza", 0.52), ("vibrato", 0.75), ("deslizar", 0.42), ("eco", 0.35), ("volumen", 0.7)]),
        ("Coro izquierdo", 0.80, -0.5, 4, &[("garganta", 0.55), ("silabas", 0.45), ("vocal", 0.42), ("cabeza", 0.30), ("vibrato", 0.0), ("deslizar", 0.12), ("eco", 0.0), ("volumen", 0.7)]),
        ("Coro derecho", 0.80, 0.5, 4, &[("garganta", 0.35), ("silabas", 0.35), ("vocal", 0.46), ("cabeza", 0.42), ("vibrato", 0.1), ("deslizar", 0.2), ("eco", 0.0), ("volumen", 0.7)]),
    ];
    for (n, v, pan, t, ajustes) in voces {
        let mut c = canal_lama(n, ajustes, color_de(p.canales.len()));
        (c.volumen, c.paneo, c.pista) = (v, pan, t);
        p.agregar_canal(c);
    }
    for (n, v, pan, t) in [
        ("Subgrave", 0.76, 0.0, 5), ("Bajo de sierra", 0.95, 0.0, 5), ("Tiple", 0.95, 0.25, 6), ("Líder brillante", 0.62, -0.1, 6), ("Bruma", 0.45, 0.0, 7), ("Colchón cálido", 0.50, 0.0, 7),
        ("Bombo redondo", 0.86, 0.0, 8), ("Aplauso", 1.0, 0.0, 9), ("Tambora", 0.56, -0.2, 9), ("Tom", 0.66, 0.25, 9), ("Charles abierto", 0.62, 0.15, 10), ("Maraca", 0.92, -0.3, 10),
        ("Platillo", 1.05, 0.0, 10), ("Subida de ruido", 0.50, 0.0, 11), ("Caja firme", 1.05, 0.0, 9),
    ] {
        let mut c = buscar(n).canal(color_de(p.canales.len()));
        (c.volumen, c.paneo, c.pista) = (v, pan, t);
        p.agregar_canal(c);
    }
    let [grave, silbo, canto, coro_i, coro_d, sub, sierra, tiple, lider, bruma, colch, bombo, aplauso, tambora, tom, abierto, maraca, plat, subida, caja] = std::array::from_fn(|i| i);

    // Escala de cinco notas de Re: Re, Mi, Fa sostenido, La y Si.
    const RAICES: [u8; 8] = [38, 38, 35, 35, 33, 35, 38, 38];
    const ACORDES: [[u8; 3]; 8] = [[57, 62, 66], [57, 62, 66], [59, 62, 66], [59, 62, 66], [57, 61, 64], [59, 62, 66], [57, 62, 66], [57, 62, 64]];
    let por_compas = |f: &dyn Fn(u32, usize) -> Vec<Nota>| (0..8).flat_map(|i| f(i as u32 * 16, i)).collect::<Vec<_>>();
    let largos = |n: usize| (0..n).flat_map(|i| ACORDES[i % 8].iter().flat_map(move |t| linea(&[(i as u32 * 16, 16, *t)], 0.72))).collect::<Vec<_>>();
    // Dos golpes y silencio, como los cascos.
    let galope = |c: u32, i: usize| (0..4).flat_map(|k| linea(&[(c + k * 4 + 2, 1, RAICES[i]), (c + k * 4 + 3, 1, RAICES[i] + if k == 3 { 12 } else { 0 })], 0.9)).collect::<Vec<_>>();
    let cuerdas = |c: u32, i: usize| {
        let a = ACORDES[i];
        [(0, 0), (2, 0), (3, 1), (4, 2), (6, 1), (7, 2), (8, 0), (10, 0), (11, 1), (12, 2), (14, 1), (15, 0)].iter().flat_map(|&(k, n)| linea(&[(c + k, 1, a[n] + 12)], 0.78)).collect::<Vec<_>>()
    };
    let grito = [(0, 2, 50), (2, 1, 50), (3, 1, 50), (4, 3, 52), (8, 2, 50), (10, 1, 50), (11, 1, 50), (12, 3, 47), (16, 2, 50), (18, 1, 50), (19, 1, 50), (20, 3, 54), (24, 2, 52), (26, 1, 52), (27, 1, 50), (28, 3, 45)];
    let mudar = |n: &[(u32, u32, u8)], f: &dyn Fn(u8) -> u8| n.iter().map(|x| (x.0, x.1, f(x.2))).collect::<Vec<_>>();
    // El segundo coro canta la quinta de abajo, o lo que quede más cerca en la escala.
    let quinta = |t: u8| match t { 50 => 57, 52 => 59, 54 => 62, 47 => 54, _ => 52 };
    let urtiin = [
        (0, 10, 62), (10, 1, 64), (11, 1, 66), (12, 8, 69), (20, 2, 66), (22, 2, 64), (24, 9, 66), (36, 8, 71), (44, 2, 69), (46, 2, 71), (48, 12, 69), (61, 1, 66), (62, 2, 66),
        (64, 8, 64), (72, 1, 66), (73, 1, 64), (74, 5, 61), (80, 6, 62), (88, 6, 59), (96, 12, 62), (108, 2, 64), (110, 2, 66), (112, 14, 62),
    ];

    let nuevo = |p: &mut Proyecto, nombre: &str, compases: u32, partes: Vec<(usize, Vec<Nota>)>| {
        let i = p.nuevo_patron();
        (p.patrones[i].nombre, p.patrones[i].compases) = (nombre.into(), compases);
        partes.into_iter().for_each(|(c, n)| p.patrones[i].notas[c].extend(n));
        i
    };
    let bordon = nuevo(&mut p, "Garganta", 4, vec![(grave, linea(&[(0, 30, 50), (32, 14, 47), (48, 15, 50)], 0.95))]);
    let armonicos = nuevo(&mut p, "Silbo", 4, vec![(silbo, linea(&[(0, 62, 50)], 0.95))]);
    let estepa = nuevo(&mut p, "Canto largo", 8, vec![(canto, linea(&urtiin, 0.9))]);
    let coro = nuevo(&mut p, "Coro", 2, vec![(coro_i, linea(&grito, 0.95)), (coro_d, linea(&mudar(&grito, &quinta), 0.85))]);
    let hu = nuevo(&mut p, "¡Hu!", 1, vec![(coro_i, linea(&[(0, 2, 50), (8, 2, 50)], 1.0)), (coro_d, linea(&[(0, 2, 57), (8, 2, 57)], 0.9))]);
    let aire = nuevo(&mut p, "Viento", 8, vec![(bruma, largos(8))]);
    let colchon = nuevo(&mut p, "Colchón", 8, vec![(colch, largos(8))]);
    let cascos = nuevo(&mut p, "Cascos", 1, vec![(tambora, golpes("X.xxX.xxX.xxX.xx", 60, 1)), (tom, golpes("......x.......x.", 60, 1))]);
    let baile = nuevo(&mut p, "Bombo", 1, vec![(bombo, golpes("X...X...X...X...", 60, 1)), (abierto, golpes("..X...X...X...X.", 60, 1))]);
    let palmas = nuevo(&mut p, "Palmas y maraca", 1, vec![(aplauso, golpes("....X.......X...", 60, 1)), (maraca, golpes("x.xXx.xXx.xXx.xX", 60, 1))]);
    let bajo = nuevo(&mut p, "Bajo a galope", 8, vec![(sub, por_compas(&galope)), (sierra, por_compas(&|c, i| galope(c, i).into_iter().map(|n| Nota { tono: n.tono + 12, ..n }).collect()))]);
    let hondo = nuevo(&mut p, "Bajo quieto", 8, vec![(sub, por_compas(&|c, i| linea(&[(c, 15, RAICES[i])], 0.32)))]);
    let punteo = nuevo(&mut p, "Tiple a galope", 8, vec![(tiple, por_compas(&cuerdas))]);
    let arriba = nuevo(&mut p, "Líder", 2, vec![(lider, linea(&mudar(&grito, &|t| t + 24), 0.8))]);
    let platillo = nuevo(&mut p, "Platillo", 1, vec![(plat, golpes("X...............", 60, 1))]);
    let sube = nuevo(&mut p, "Subida", 4, vec![(subida, linea(&[(0, 64, 60)], 0.85))]);
    let redoble = nuevo(&mut p, "Redoble", 4, vec![(caja, (0..64u32).filter(|i| if *i < 32 { i % 4 == 0 } else if *i < 48 { i % 2 == 0 } else { *i < 62 }).map(|i| Nota { inicio: i * S, duracion: S, tono: 60, fuerza: 0.35 + 0.6 * i as f32 / 64.0 }).collect())]);

    for (i, n) in [(1, "Garganta"), (2, "Silbo"), (3, "Canto largo"), (4, "Coro"), (5, "Bajos"), (6, "Cuerdas"), (7, "Ambiente"), (8, "Bombo"), (9, "Tambores"), (10, "Platos"), (11, "Subidas"), (15, "Sala"), (16, "Eco")] {
        p.mezcla[i].nombre = n.into();
    }
    p.mezcla[0].efectos[0] = efecto(E::Ecualizador, &[(0, -0.5), (1, 50.0), (2, -1.5), (3, 320.0), (4, 0.8), (5, 3000.0), (6, 2.0), (7, 9000.0)]);
    p.mezcla[0].efectos[1] = efecto(E::Compresor, &[(0, -12.0), (1, 1.8), (2, 25.0), (3, 140.0), (4, 2.0)]);
    p.mezcla[0].efectos[2] = efecto(E::Limitador, &[(0, 0.5), (1, -0.6)]);
    p.mezcla[1].efectos[0] = efecto(E::Compresor, &[(0, -22.0), (1, 3.0), (2, 8.0), (3, 140.0), (4, 3.0)]);
    p.mezcla[1].efectos[1] = efecto(E::Ecualizador, &[(2, 2.0), (3, 400.0), (4, -9.0), (5, 1250.0), (6, -5.0), (7, 3000.0)]);
    // Al silbo se le quita el cuerpo, que ya lo pone la voz grave.
    p.mezcla[2].efectos[0] = efecto(E::Ecualizador, &[(0, -14.0), (1, 420.0), (4, 3.0), (5, 1500.0)]);
    p.mezcla[3].efectos[0] = efecto(E::Ecualizador, &[(0, -5.0), (1, 160.0), (4, 2.5), (5, 2600.0), (6, 2.0), (7, 8000.0)]);
    p.mezcla[3].efectos[1] = efecto(E::Compresor, &[(0, -22.0), (1, 3.0), (2, 6.0), (3, 140.0), (4, 3.0)]);
    p.mezcla[4].efectos[0] = efecto(E::Compresor, &[(0, -22.0), (1, 4.0), (2, 4.0), (3, 90.0), (4, 4.0)]);
    p.mezcla[4].efectos[1] = efecto(E::Ecualizador, &[(0, -2.0), (1, 110.0), (4, 3.0), (5, 1900.0)]);
    p.mezcla[5].efectos[0] = efecto(E::Compresor, &[(0, -24.0), (1, 4.0), (2, 2.0), (3, 110.0), (4, 1.0), (5, 8.0)]);
    p.mezcla[6].efectos[0] = efecto(E::Ecualizador, &[(0, -6.0), (1, 220.0)]);
    p.mezcla[7].efectos[0] = efecto(E::Filtro, &[(1, 6000.0)]);
    p.mezcla[7].efectos[1] = efecto(E::Compresor, &[(0, -30.0), (1, 4.0), (2, 2.0), (3, 200.0), (5, 8.0)]);
    p.mezcla[7].efectos[2] = efecto(E::Ecualizador, &[(0, -6.0), (1, 200.0)]);
    p.mezcla[15].efectos[0] = efecto(E::Reverberacion, &[(0, 0.88), (2, 30.0), (3, 240.0), (4, 1.0)]);
    p.mezcla[16].efectos[0] = efecto(E::Retardo, &[(0, 3.0), (1, 0.42), (2, 3600.0), (4, 1.0)]);
    p.mezcla[16].volumen = 0.6;
    for (t, d, n) in [(1, 15, 0.12), (2, 15, 0.35), (2, 16, 0.2), (3, 15, 0.28), (3, 16, 0.14), (4, 15, 0.12), (6, 15, 0.14), (6, 16, 0.16), (7, 15, 0.2), (9, 15, 0.14), (10, 15, 0.06), (11, 15, 0.3)] {
        p.mezcla[t].envios.push(Envio { destino: d, nivel: n });
    }

    for (pista, c, n, pat) in [
        (0, 0, 32, bordon), (0, 40, 24, bordon), (1, 4, 12, armonicos), (1, 32, 12, armonicos), (1, 52, 14, armonicos),
        (2, 24, 8, estepa), (2, 32, 8, estepa), (2, 52, 8, estepa),
        (3, 12, 4, hu), (3, 16, 8, coro), (3, 40, 4, hu), (3, 44, 16, coro),
        (4, 0, 8, aire), (4, 32, 8, aire), (4, 60, 6, aire), (5, 24, 8, colchon), (5, 40, 4, colchon), (5, 44, 16, colchon),
        (6, 8, 23, cascos), (6, 40, 3, cascos), (6, 44, 18, cascos), (7, 16, 15, baile), (7, 44, 16, baile), (8, 20, 11, palmas), (8, 44, 16, palmas),
        (9, 8, 8, hondo), (9, 16, 16, bajo), (9, 32, 8, hondo), (9, 44, 16, bajo),
        (10, 24, 8, punteo), (10, 36, 4, punteo), (10, 44, 16, punteo), (11, 44, 8, arriba),
        (12, 8, 1, platillo), (12, 16, 1, platillo), (12, 24, 1, platillo), (12, 32, 1, platillo), (12, 44, 1, platillo), (12, 52, 1, platillo), (12, 60, 1, platillo),
        (13, 12, 4, sube), (13, 40, 4, sube), (14, 40, 4, redoble),
    ] {
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion: n * COMPAS, desfase: 0, contenido: Contenido::Patron(pat) });
    }

    let total = 66 * COMPAS;
    let curva = |p: &mut Proyecto, nombre: &str, destino: Destino, pista: usize, inicio: u32, duracion: u32, puntos: Vec<(u32, f32)>| {
        let i = p.automatizaciones.len();
        p.automatizaciones.push(Automatizacion { nombre: nombre.into(), destino, puntos });
        p.clips.push(Clip { pista, inicio: inicio * COMPAS, duracion: duracion * COMPAS, desfase: 0, contenido: Contenido::Automatizacion(i) });
    };
    // La melodía del silbo no está en las notas: es la vocal, que escoge el armónico. Va por escalones.
    let saltos = [(0, 1), (8, 2), (12, 3), (16, 4), (26, 3), (28, 2), (32, 3), (40, 2), (44, 1), (48, 2), (52, 0), (56, 1)];
    let melodia = |desde: u32, n: u32| {
        let mut v: Vec<(u32, f32)> = vec![];
        for (k, (s, a)) in (0..n / 4).flat_map(|k| saltos.map(|x| (k, x))) {
            // En cada segunda vuelta sube hasta el armónico más agudo.
            let a = if k % 2 == 1 && s == 16 { 5 } else { a };
            let t = (desde + k * 4) * COMPAS + s * S;
            if let Some(u) = v.last().copied() {
                v.push((t - 1, u.1));
            }
            v.push((t, a as f32 / 5.0));
        }
        v
    };
    let puntos = [(4, 12), (32, 12), (52, 14u32)].into_iter().flat_map(|(d, n)| melodia(d, n.div_ceil(4) * 4)).filter(|x| x.0 < total).collect();
    curva(&mut p, "Melodía del silbo", Destino::CanalParam(silbo, param_lama("vocal")), 15, 0, 66, puntos);
    curva(&mut p, "El viento se abre", Destino::EfectoParam(7, 0, 1), 16, 0, 66, [(0, 0.40), (8, 0.62), (24, 0.85), (32, 0.60), (44, 0.95), (60, 0.95), (66, 0.35)].map(|x| (x.0 * COMPAS, x.1)).into());
    curva(&mut p, "Canto largo", Destino::PistaVolumen(3), 18, 0, 66, [(0, 0.60), (31, 0.60), (32, 0.50), (40, 0.50), (52, 0.66), (66, 0.66)].map(|x| (x.0 * COMPAS, x.1)).into());
    curva(&mut p, "Garganta grave", Destino::PistaVolumen(1), 17, 0, 66, [(0, 0.64), (8, 0.62), (16, 0.52), (40, 0.52), (60, 0.54), (62, 0.64), (66, 0.5)].map(|x| (x.0 * COMPAS, x.1)).into());
    p.normalizar();
    p
}

/// «Gato de lata»: house con voces de robot, compuesta para este programa. Todas las voces son de Leito Robot.
pub fn lata() -> Proyecto {
    let mut p = Proyecto::vacio();
    p.nombre = "Gato de lata".into();
    p.tempo = 122.0;
    p.balanceo = 0.08;
    p.patrones.clear();
    let voces: [(&str, f32, f32, usize, &[(&str, f32)]); 4] = [
        ("Robot", 1.22, 0.0, 1, &[("deslizar", 0.06), ("grosor", 0.3), ("aire", 0.6), ("brillo", 0.6), ("volumen", 0.7)]),
        ("Robot grave", 0.62, 0.0, 2, &[("deslizar", 0.0), ("grosor", 0.2), ("cabeza", 0.3), ("brillo", 0.5), ("volumen", 0.7)]),
        // Siempre la segunda palabra, «au», que se abre y se queda.
        ("Coro de robots", 0.62, 0.0, 3, &[("palabra", 2.0), ("deslizar", 0.0), ("grosor", 0.8), ("velocidad", 0.2), ("volumen", 0.7)]),
        ("Robot solista", 0.95, 0.0, 4, &[("deslizar", 0.3), ("grosor", 0.55), ("cabeza", 0.62), ("brillo", 0.62), ("aire", 0.4), ("volumen", 0.7)]),
    ];
    for (n, v, pan, t, ajustes) in voces {
        let mut c = canal_propio(crate::vst::buscar::ficha_robot(), n, ajustes, color_de(p.canales.len()));
        (c.volumen, c.paneo, c.pista) = (v, pan, t);
        p.agregar_canal(c);
    }
    for (n, v, pan, t) in [
        ("Bajo redondo", 0.95, 0.0, 5), ("Piano eléctrico", 0.60, -0.2, 6), ("Guitarra de nailon", 1.15, 0.35, 6), ("Colchón cálido", 0.50, 0.0, 7),
        ("Bombo redondo", 0.90, 0.0, 8), ("Aplauso", 1.25, 0.0, 9), ("Charles cerrado", 1.20, 0.2, 10), ("Charles abierto", 0.95, 0.15, 10), ("Maraca", 1.0, -0.3, 10),
        ("Platillo", 1.1, 0.0, 10), ("Subida de ruido", 0.48, 0.0, 11), ("Caja firme", 1.25, 0.0, 9),
    ] {
        let mut c = buscar(n).canal(color_de(p.canales.len()));
        (c.volumen, c.paneo, c.pista) = (v, pan, t);
        p.agregar_canal(c);
    }
    let [robot, grave, coro, solista, bajo, piano, guitarra, colch, bombo, aplauso, cerrado, abierto, maraca, plat, subida, caja] = std::array::from_fn(|i| i);

    // Sol menor, dos compases por acorde: Sol m, Mi bemol, Do m y Re con séptima.
    const RAICES: [u8; 8] = [43, 43, 39, 39, 36, 36, 38, 38];
    const ACORDES: [[u8; 4]; 8] = [[58, 62, 65, 69], [58, 62, 65, 69], [58, 62, 65, 67], [58, 62, 65, 67], [58, 60, 63, 67], [58, 60, 63, 67], [57, 60, 62, 66], [57, 60, 62, 66]];
    let por_compas = |f: &dyn Fn(u32, usize) -> Vec<Nota>| (0..8).flat_map(|i| f(i as u32 * 16, i)).collect::<Vec<_>>();
    let acorde = |c: u32, i: usize, donde: &[(u32, u32)], fuerza: f32| ACORDES[i].iter().flat_map(|t| linea(&donde.iter().map(|d| (c + d.0, d.1, *t)).collect::<Vec<_>>(), fuerza)).collect::<Vec<_>>();
    // Ocho sílabas por compás: cada vuelta dice la voz completa.
    let tema = [
        (0, 1, 67), (2, 1, 67), (3, 2, 70), (6, 1, 67), (8, 1, 65), (10, 1, 62), (11, 2, 65), (14, 2, 62), (16, 1, 67), (18, 1, 67), (19, 2, 74), (22, 1, 70), (24, 1, 72), (26, 1, 70), (27, 2, 67), (30, 2, 65),
        (32, 1, 67), (34, 1, 67), (35, 2, 70), (38, 1, 67), (40, 1, 65), (42, 1, 63), (43, 2, 65), (46, 2, 58), (48, 1, 63), (50, 1, 63), (51, 2, 70), (54, 1, 67), (56, 1, 65), (58, 1, 67), (59, 2, 70), (62, 2, 72),
        (64, 1, 72), (66, 1, 72), (67, 2, 75), (70, 1, 72), (72, 1, 70), (74, 1, 67), (75, 2, 70), (78, 2, 67), (80, 1, 72), (82, 1, 72), (83, 2, 79), (86, 1, 75), (88, 1, 74), (90, 1, 72), (91, 2, 70), (94, 2, 67),
        (96, 1, 66), (98, 1, 66), (99, 2, 69), (102, 1, 72), (104, 1, 69), (106, 1, 66), (107, 2, 62), (110, 2, 66), (112, 2, 69), (114, 2, 72), (116, 2, 74), (118, 2, 72), (120, 2, 69), (122, 2, 66), (124, 2, 62), (126, 2, 66),
    ];
    let solo = [
        (0, 3, 74), (3, 3, 70), (6, 2, 67), (8, 6, 70), (14, 1, 72), (15, 1, 74), (16, 2, 77), (18, 2, 74), (20, 2, 70), (22, 2, 74), (24, 7, 72),
        (32, 3, 75), (35, 3, 74), (38, 2, 70), (40, 6, 67), (46, 1, 70), (47, 1, 72), (48, 1, 74), (49, 1, 72), (50, 1, 70), (51, 1, 67), (52, 1, 74), (53, 1, 72), (54, 1, 70), (55, 1, 67), (56, 8, 75),
        (64, 3, 79), (67, 3, 75), (70, 2, 72), (72, 4, 75), (76, 2, 74), (78, 2, 72), (80, 1, 72), (81, 1, 75), (82, 1, 79), (83, 1, 75), (84, 1, 72), (85, 1, 75), (86, 1, 79), (87, 1, 82), (88, 7, 79),
        (96, 3, 78), (99, 3, 74), (102, 2, 72), (104, 4, 69), (108, 2, 72), (110, 2, 74), (112, 2, 78), (114, 2, 81), (116, 2, 78), (118, 2, 74), (120, 8, 74),
    ];

    let nuevo = |p: &mut Proyecto, nombre: &str, compases: u32, partes: Vec<(usize, Vec<Nota>)>| {
        let i = p.nuevo_patron();
        (p.patrones[i].nombre, p.patrones[i].compases) = (nombre.into(), compases);
        partes.into_iter().for_each(|(c, n)| p.patrones[i].notas[c].extend(n));
        i
    };
    let canta = nuevo(&mut p, "Robot", 8, vec![(robot, linea(&tema, 0.92))]);
    let abajo = nuevo(&mut p, "Robot grave", 8, vec![(grave, linea(&tema.map(|x| (x.0, x.1, x.2 - 12)), 0.85))]);
    let coros = nuevo(&mut p, "Coro de robots", 8, vec![(coro, por_compas(&|c, i| if i % 2 == 0 { acorde(c, i, &[(0, 26)], 0.8) } else { vec![] }))]);
    let solista_ = nuevo(&mut p, "Solo", 8, vec![(solista, linea(&solo, 0.95))]);
    let funk = nuevo(&mut p, "Bajo funk", 8, vec![(bajo, por_compas(&|c, i| {
        let r = RAICES[i];
        let sube = if i % 2 == 1 { RAICES[(i + 1) % 8] + 11 } else { r + 10 };
        linea(&[(c, 2, r), (c + 3, 1, r), (c + 4, 1, r + 12), (c + 6, 2, r), (c + 9, 1, r + 12), (c + 10, 2, r + 7), (c + 13, 1, r), (c + 14, 1, sube), (c + 15, 1, r + 12)], 0.92)
    }))]);
    let teclas = nuevo(&mut p, "Piano cortado", 8, vec![(piano, por_compas(&|c, i| acorde(c, i, &[(2, 1), (5, 1), (8, 2), (11, 1), (14, 1)], 0.72)))]);
    let rasgueo = nuevo(&mut p, "Guitarra cortada", 8, vec![(guitarra, por_compas(&|c, i| {
        [0, 3, 4, 7, 10, 11, 14, 15].iter().enumerate().flat_map(|(k, s)| linea(&[(c + s, 1, ACORDES[i][k % 2 + 1] + 12), (c + s, 1, ACORDES[i][k % 2 + 2] + 12)], 0.62)).collect()
    }))]);
    let colchon = nuevo(&mut p, "Colchón", 8, vec![(colch, por_compas(&|c, i| if i % 2 == 0 { acorde(c, i, &[(0, 32)], 0.6) } else { vec![] }))]);
    let cuatro = nuevo(&mut p, "Bombo", 1, vec![(bombo, golpes("X...X...X...X...", 60, 1))]);
    let palmas = nuevo(&mut p, "Palmas", 1, vec![(aplauso, golpes("....X.......X...", 60, 1))]);
    let platos = nuevo(&mut p, "Platos", 1, vec![(cerrado, golpes("x.x.x.xxx.x.x.xx", 60, 1)), (abierto, golpes("..X...X...X...X.", 60, 1)), (maraca, golpes("xxXxxxXxxxXxxxXx", 60, 1))]);
    let platillo = nuevo(&mut p, "Platillo", 1, vec![(plat, golpes("X...............", 60, 1))]);
    let sube = nuevo(&mut p, "Subida", 4, vec![(subida, linea(&[(0, 64, 60)], 0.85))]);
    let redoble = nuevo(&mut p, "Redoble", 2, vec![(caja, (0..32u32).filter(|i| if *i < 16 { i % 2 == 0 } else { *i < 30 }).map(|i| Nota { inicio: i * S, duracion: S, tono: 60, fuerza: 0.3 + 0.6 * i as f32 / 32.0 }).collect())]);

    for (i, n) in [(1, "Robot"), (2, "Robot grave"), (3, "Coro"), (4, "Solo"), (5, "Bajo"), (6, "Teclas"), (7, "Colchón"), (8, "Bombo"), (9, "Palmas"), (10, "Platos"), (11, "Subidas"), (15, "Sala"), (16, "Eco")] {
        p.mezcla[i].nombre = n.into();
    }
    p.mezcla[0].efectos[0] = efecto(E::Ecualizador, &[(0, 0.5), (1, 60.0), (2, -1.5), (3, 350.0), (6, 1.5), (7, 9000.0)]);
    p.mezcla[0].efectos[1] = efecto(E::Compresor, &[(0, -12.0), (1, 1.8), (2, 25.0), (3, 140.0), (4, 2.0)]);
    p.mezcla[0].efectos[2] = efecto(E::Limitador, &[(0, 0.5), (1, -0.6)]);
    p.mezcla[1].efectos[0] = efecto(E::Compresor, &[(0, -20.0), (1, 3.0), (2, 5.0), (3, 90.0), (4, 3.0)]);
    p.mezcla[1].efectos[1] = efecto(E::Ecualizador, &[(0, -4.0), (1, 160.0), (4, 2.0), (5, 2400.0)]);
    p.mezcla[3].efectos[0] = efecto(E::Compresor, &[(0, -28.0), (1, 4.0), (2, 2.0), (3, 180.0), (5, 8.0)]);
    p.mezcla[4].efectos[0] = efecto(E::Compresor, &[(0, -20.0), (1, 3.0), (2, 5.0), (3, 90.0), (4, 3.0)]);
    p.mezcla[5].efectos[0] = efecto(E::Compresor, &[(0, -22.0), (1, 4.0), (2, 2.0), (3, 100.0), (4, 2.0), (5, 8.0)]);
    p.mezcla[6].efectos[0] = efecto(E::Filtro, &[(1, 9000.0)]);
    p.mezcla[6].efectos[1] = efecto(E::Compresor, &[(0, -28.0), (1, 4.0), (2, 2.0), (3, 160.0), (5, 8.0)]);
    p.mezcla[7].efectos[0] = efecto(E::Compresor, &[(0, -30.0), (1, 5.0), (2, 2.0), (3, 200.0), (5, 8.0)]);
    p.mezcla[10].volumen = 1.1;
    p.mezcla[15].efectos[0] = efecto(E::Reverberacion, &[(0, 0.72), (2, 20.0), (3, 260.0), (4, 1.0)]);
    p.mezcla[16].efectos[0] = efecto(E::Retardo, &[(0, 3.0), (1, 0.38), (2, 4200.0), (4, 1.0)]);
    for (t, d, n) in [(1, 15, 0.08), (1, 16, 0.10), (3, 15, 0.3), (4, 15, 0.16), (4, 16, 0.24), (6, 15, 0.12), (7, 15, 0.2), (9, 15, 0.12), (11, 15, 0.3)] {
        p.mezcla[t].envios.push(Envio { destino: d, nivel: n });
    }

    for (pista, c, n, pat) in [
        (0, 4, 4, canta), (0, 8, 16, canta), (0, 32, 4, canta), (0, 40, 16, canta), (0, 60, 4, canta), (1, 16, 8, abajo), (1, 40, 16, abajo),
        (2, 24, 8, coros), (2, 32, 8, coros), (2, 48, 16, coros), (3, 24, 8, solista_), (3, 48, 8, solista_),
        (4, 8, 16, funk), (4, 24, 8, funk), (4, 40, 20, funk), (5, 0, 24, teclas), (5, 40, 20, teclas), (6, 16, 8, rasgueo), (6, 40, 16, rasgueo), (7, 24, 16, colchon), (7, 48, 16, colchon),
        (8, 4, 27, cuatro), (8, 40, 20, cuatro), (9, 8, 23, palmas), (9, 40, 20, palmas), (10, 8, 24, platos), (10, 36, 24, platos),
        (11, 8, 1, platillo), (11, 16, 1, platillo), (11, 24, 1, platillo), (11, 40, 1, platillo), (11, 48, 1, platillo), (11, 60, 1, platillo), (12, 4, 4, sube), (12, 36, 4, sube), (13, 38, 2, redoble),
    ] {
        p.clips.push(Clip { pista, inicio: c * COMPAS, duracion: n * COMPAS, desfase: 0, contenido: Contenido::Patron(pat) });
    }
    // El filtro que se abre poco a poco, como manda el house.
    let i = p.automatizaciones.len();
    let puntos = [(0, 0.38), (8, 0.92), (32, 0.92), (33, 0.45), (40, 0.95), (58, 0.95), (64, 0.35)].map(|x| (x.0 * COMPAS, x.1)).into();
    p.automatizaciones.push(Automatizacion { nombre: "Las teclas se abren".into(), destino: Destino::EfectoParam(6, 0, 1), puntos });
    p.clips.push(Clip { pista: 14, inicio: 0, duracion: 64 * COMPAS, desfase: 0, contenido: Contenido::Automatizacion(i) });
    for (nombre, t, pista, puntos) in [("El robot baja la voz", 1, 15, vec![(0, 0.60), (31, 0.60), (32, 0.34), (36, 0.34), (40, 0.60), (64, 0.60)]), ("El coro se aleja", 3, 16, vec![(0, 0.56), (32, 0.56), (33, 0.36), (39, 0.36), (40, 0.54), (60, 0.54), (64, 0.3)])] {
        let i = p.automatizaciones.len();
        p.automatizaciones.push(Automatizacion { nombre: nombre.into(), destino: Destino::PistaVolumen(t), puntos: puntos.into_iter().map(|x| (x.0 * COMPAS, x.1)).collect() });
        p.clips.push(Clip { pista, inicio: 0, duracion: 64 * COMPAS, desfase: 0, contenido: Contenido::Automatizacion(i) });
    }
    p.normalizar();
    p
}
