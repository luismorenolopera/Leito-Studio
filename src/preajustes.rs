//! Sonidos listos para usar. Todos salen de los instrumentos propios: no hay archivos de audio.

use crate::modelo::Canal;
use crate::parametros::{TipoInstrumento as T, sin::*};

pub struct Preajuste {
    pub nombre: &'static str,
    pub categoria: &'static str,
    pub tipo: T,
    pub valores: &'static [(usize, f32)],
}

impl Preajuste {
    pub fn aplicar(&self, c: &mut Canal) {
        let mut n = Canal::nuevo(self.nombre, self.tipo, c.color);
        for (i, v) in self.valores {
            n.p[*i] = *v;
        }
        c.nombre = n.nombre;
        c.tipo = n.tipo;
        c.p = n.p;
        c.grupo_corte = if self.nombre.starts_with("Charles") { 1 } else { 0 };
    }

    pub fn canal(&self, color: [u8; 3]) -> Canal {
        let mut c = Canal::nuevo(self.nombre, self.tipo, color);
        self.aplicar(&mut c);
        c
    }
}

pub fn buscar(nombre: &str) -> &'static Preajuste {
    LISTA.iter().find(|p| p.nombre == nombre).unwrap_or(&LISTA[0])
}

pub const CATEGORIAS: &[&str] = &["Batería", "Percusión latina", "Bajos", "Melodías", "Teclas", "Cuerdas", "Ambientes"];

const fn p(nombre: &'static str, categoria: &'static str, tipo: T, valores: &'static [(usize, f32)]) -> Preajuste {
    Preajuste { nombre, categoria, tipo, valores }
}

pub const LISTA: &[Preajuste] = &[
    p("Bombo redondo", "Batería", T::Bateria, &[(0, 0.0), (3, 0.4), (4, 0.5), (5, 0.15)]),
    p("Bombo largo", "Batería", T::Bateria, &[(0, 0.0), (1, -3.0), (2, 2.8), (3, 0.25), (4, 0.6), (5, 0.35)]),
    p("Bombo seco", "Batería", T::Bateria, &[(0, 0.0), (1, 3.0), (2, 0.5), (3, 0.8), (4, 0.8), (5, 0.3)]),
    p("Caja firme", "Batería", T::Bateria, &[(0, 1.0), (3, 0.55), (4, 0.6), (5, 0.2)]),
    p("Caja abierta", "Batería", T::Bateria, &[(0, 1.0), (1, -2.0), (2, 1.9), (3, 0.75), (5, 0.15)]),
    p("Aplauso", "Batería", T::Bateria, &[(0, 2.0)]),
    p("Charles cerrado", "Batería", T::Bateria, &[(0, 3.0), (3, 0.6)]),
    p("Charles abierto", "Batería", T::Bateria, &[(0, 4.0), (3, 0.6)]),
    p("Tom", "Batería", T::Bateria, &[(0, 5.0)]),
    p("Platillo", "Batería", T::Bateria, &[(0, 6.0), (2, 1.6)]),
    p("Guacharaca", "Percusión latina", T::Bateria, &[(0, 8.0), (3, 0.5), (4, 0.5)]),
    p("Conga abierta", "Percusión latina", T::Bateria, &[(0, 9.0), (3, 0.35)]),
    p("Conga seca", "Percusión latina", T::Bateria, &[(0, 9.0), (1, 4.0), (2, 0.4), (3, 0.9)]),
    p("Tambora", "Percusión latina", T::Bateria, &[(0, 5.0), (1, -7.0), (2, 1.3), (3, 0.6), (4, 0.3)]),
    p("Cencerro", "Percusión latina", T::Bateria, &[(0, 7.0)]),
    p("Clave", "Percusión latina", T::Bateria, &[(0, 10.0)]),
    p("Maraca", "Percusión latina", T::Bateria, &[(0, 11.0)]),
    p("Bajo redondo", "Bajos", T::Sinte, &[(ONDA1, 2.0), (VOL1, 0.9), (VOL2, 0.0), (SUB, 0.3), (CORTE, 900.0), (ENVF, 0.2), (FD, 0.15), (FS, 0.0), (D, 0.5), (S, 0.55), (R, 0.07), (MONO, 1.0)]),
    p("Bajo de sierra", "Bajos", T::Sinte, &[(ONDA2, 1.0), (VOL2, 0.4), (SUB, 0.35), (CORTE, 380.0), (RESON, 0.35), (ENVF, 0.45), (FD, 0.2), (FS, 0.1), (D, 0.4), (S, 0.6), (R, 0.08), (MONO, 1.0)]),
    p("Bajo ácido", "Bajos", T::Sinte, &[(VOL2, 0.0), (VOL1, 1.0), (CORTE, 220.0), (RESON, 0.86), (ENVF, 0.65), (FD, 0.22), (FS, 0.0), (S, 0.8), (R, 0.05), (DESLIZ, 0.06), (MONO, 1.0)]),
    p("Subgrave", "Bajos", T::Sinte, &[(ONDA1, 3.0), (VOL1, 1.0), (VOL2, 0.0), (FILTRO, 3.0), (S, 1.0), (R, 0.1), (MONO, 1.0)]),
    p("Bajo ancho", "Bajos", T::Sinte, &[(FINO2, -9.0), (VOL2, 0.7), (SUB, 0.5), (VOCES, 3.0), (DESAFINAR, 22.0), (CORTE, 700.0), (ENVF, 0.2), (LFO_DEST, 1.0), (LFO_VEL, 0.4), (LFO_CANT, 0.2), (S, 0.9)]),
    p("Acordeón de luz", "Melodías", T::Sinte, &[(ONDA1, 4.0), (VOL1, 0.6), (ONDA2, 1.0), (OCT2, 1.0), (FINO2, 9.0), (VOL2, 0.35), (VOCES, 2.0), (DESAFINAR, 11.0), (CORTE, 4200.0), (ENVF, 0.05), (A, 0.02), (S, 0.9), (R, 0.08), (LFO_VEL, 5.5), (LFO_CANT, 0.07)]),
    p("Líder brillante", "Melodías", T::Sinte, &[(VOL2, 0.6), (VOCES, 5.0), (DESAFINAR, 20.0), (ANCHO, 0.8), (CORTE, 5200.0), (ENVF, 0.2), (S, 0.8), (R, 0.25)]),
    p("Líder cuadrado", "Melodías", T::Sinte, &[(ONDA1, 1.0), (VOL2, 0.0), (CORTE, 3500.0), (LFO_VEL, 5.0), (LFO_CANT, 0.12), (DESLIZ, 0.05), (MONO, 1.0)]),
    p("Flauta de caña", "Melodías", T::Sinte, &[(ONDA1, 2.0), (VOL1, 0.8), (ONDA2, 3.0), (OCT2, 1.0), (FINO2, 0.0), (VOL2, 0.2), (RUIDO, 0.07), (CORTE, 3000.0), (ENVF, 0.0), (A, 0.05), (S, 0.9), (R, 0.12), (LFO_VEL, 5.0), (LFO_CANT, 0.1)]),
    p("Pulso corto", "Melodías", T::Sinte, &[(ONDA1, 0.0), (ONDA2, 4.0), (OCT2, 1.0), (VOL2, 0.4), (CORTE, 900.0), (RESON, 0.3), (ENVF, 0.5), (FD, 0.14), (FS, 0.0), (D, 0.2), (S, 0.0), (R, 0.15)]),
    p("Piano eléctrico", "Teclas", T::Fm, &[(0, 1.0), (1, 1.4), (2, 0.9), (3, 14.0), (4, 0.35), (5, 0.12), (8, 2.6), (10, 0.25)]),
    p("Campanas", "Teclas", T::Fm, &[(0, 3.5), (1, 2.4), (2, 1.8), (3, 1.41), (4, 0.6), (8, 3.5), (10, 1.2)]),
    p("Marimba", "Teclas", T::Fm, &[(0, 4.0), (1, 1.1), (2, 0.06), (3, 9.0), (4, 0.4), (5, 0.03), (8, 0.55), (10, 0.3)]),
    p("Órgano tropical", "Teclas", T::Organo, &[(0, 0.6), (3, 0.6), (6, 0.4), (7, 0.35)]),
    p("Órgano suave", "Teclas", T::Organo, &[(2, 0.0), (4, 0.0), (5, 0.0), (6, 0.0), (9, 0.05), (10, 0.3)]),
    p("Guitarra de nailon", "Cuerdas", T::Cuerda, &[(0, 0.45), (1, 2.6), (2, 0.25), (3, 0.6)]),
    p("Tiple", "Cuerdas", T::Cuerda, &[(0, 0.8), (1, 2.0), (2, 0.12), (3, 0.3)]),
    p("Bajo de cuerda", "Cuerdas", T::Cuerda, &[(0, 0.35), (1, 3.5), (2, 0.3), (3, 0.5), (5, -1.0)]),
    p("Colchón cálido", "Ambientes", T::Sinte, &[(FINO2, 6.0), (VOL2, 0.7), (VOCES, 5.0), (DESAFINAR, 16.0), (ANCHO, 0.9), (CORTE, 1300.0), (ENVF, 0.1), (FA, 0.8), (FS, 0.8), (A, 0.5), (S, 0.9), (R, 1.2)]),
    p("Bruma", "Ambientes", T::Sinte, &[(ONDA1, 2.0), (ONDA2, 3.0), (OCT2, 1.0), (RUIDO, 0.12), (VOCES, 4.0), (ANCHO, 1.0), (CORTE, 2200.0), (LFO_DEST, 1.0), (LFO_VEL, 0.15), (LFO_CANT, 0.5), (A, 1.2), (S, 0.9), (R, 2.5)]),
    p("Subida de ruido", "Ambientes", T::Sinte, &[(VOL1, 0.0), (VOL2, 0.0), (RUIDO, 0.7), (FILTRO, 1.0), (CORTE, 500.0), (RESON, 0.4), (ENVF, 0.8), (FA, 3.5), (FS, 1.0), (A, 3.0), (S, 1.0), (R, 0.3)]),
];
