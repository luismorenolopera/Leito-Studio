//! Archivos MIDI: importar como patrón y exportar la canción.

use crate::modelo::*;
use crate::parametros::TipoInstrumento;

fn numero(d: &[u8], i: &mut usize) -> Option<u32> {
    let mut v = 0u32;
    for _ in 0..4 {
        let b = *d.get(*i)?;
        *i += 1;
        v = v << 7 | (b & 0x7f) as u32;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// Lo que trae un archivo: tempo (si lo dice) y notas de cada canal MIDI.
pub struct Importado {
    pub tempo: Option<f32>,
    pub partes: Vec<(u8, Vec<Nota>)>,
}

pub fn leer(d: &[u8]) -> Result<Importado, String> {
    const MALO: &str = "El archivo MIDI está dañado";
    if d.get(..4) != Some(b"MThd") || d.len() < 14 {
        return Err("No es un archivo MIDI".into());
    }
    let division = u16::from_be_bytes([d[12], d[13]]);
    if division & 0x8000 != 0 || division == 0 {
        return Err("Este MIDI usa tiempo SMPTE, que no se admite".into());
    }
    let escala = |t: u64| (t * PPN as u64 / division as u64) as u32;
    let mut res = Importado { tempo: None, partes: vec![] };
    let mut i = 8 + u32::from_be_bytes([d[4], d[5], d[6], d[7]]) as usize;
    while let Some(cab) = d.get(i..i + 8) {
        let largo = u32::from_be_bytes([cab[4], cab[5], cab[6], cab[7]]) as usize;
        let es_pista = &cab[..4] == b"MTrk";
        let cuerpo = d.get(i + 8..(i + 8 + largo).min(d.len())).ok_or(MALO)?;
        i += 8 + largo;
        if !es_pista {
            continue;
        }
        let (mut j, mut t, mut estado) = (0usize, 0u64, 0u8);
        let mut abiertas: Vec<(u8, u8, u64, u8)> = vec![];
        let mut notas: Vec<(u8, Nota)> = vec![];
        while j < cuerpo.len() {
            t += numero(cuerpo, &mut j).ok_or(MALO)? as u64;
            let b = *cuerpo.get(j).ok_or(MALO)?;
            if b & 0x80 != 0 {
                estado = b;
                j += 1;
            }
            match estado {
                0xff => {
                    let tipo = *cuerpo.get(j).ok_or(MALO)?;
                    j += 1;
                    let n = numero(cuerpo, &mut j).ok_or(MALO)? as usize;
                    let datos = cuerpo.get(j..j + n).ok_or(MALO)?;
                    if tipo == 0x51 && n == 3 && res.tempo.is_none() {
                        let us = u32::from_be_bytes([0, datos[0], datos[1], datos[2]]).max(1);
                        res.tempo = Some(60_000_000.0 / us as f32);
                    }
                    j += n;
                }
                0xf0 | 0xf7 => {
                    let n = numero(cuerpo, &mut j).ok_or(MALO)? as usize;
                    j += n;
                }
                0x80..=0xef => {
                    let (tipo, canal) = (estado & 0xf0, estado & 0x0f);
                    let a = *cuerpo.get(j).ok_or(MALO)? & 0x7f;
                    let dos = !matches!(tipo, 0xc0 | 0xd0);
                    let v = if dos { *cuerpo.get(j + 1).ok_or(MALO)? & 0x7f } else { 0 };
                    j += if dos { 2 } else { 1 };
                    if tipo == 0x90 && v > 0 {
                        abiertas.push((canal, a, t, v));
                    } else if matches!(tipo, 0x80 | 0x90)
                        && let Some(k) = abiertas.iter().position(|x| x.0 == canal && x.1 == a)
                    {
                        let (_, _, ini, fuerza) = abiertas.remove(k);
                        notas.push((canal, Nota { inicio: escala(ini), duracion: escala(t - ini).max(1), tono: a, fuerza: fuerza as f32 / 127.0 }));
                    }
                }
                _ => return Err(MALO.into()),
            }
        }
        for c in 0..16u8 {
            let mias: Vec<Nota> = notas.iter().filter(|n| n.0 == c).map(|n| n.1.clone()).collect();
            if !mias.is_empty() {
                res.partes.push((c, mias));
            }
        }
    }
    if res.partes.is_empty() { Err("El MIDI no tiene notas".into()) } else { Ok(res) }
}

/// Agrega las partes como canales nuevos y un patrón con todo.
pub fn agregar(p: &mut Proyecto, m: Importado) -> usize {
    let pat = p.nuevo_patron();
    p.patrones[pat].nombre = "MIDI importado".into();
    let mut fin = COMPAS;
    for (canal, notas) in m.partes {
        fin = fin.max(notas.iter().map(|n| n.inicio + n.duracion).max().unwrap_or(0));
        let tipo = if canal == 9 { TipoInstrumento::Bateria } else { TipoInstrumento::Sinte };
        let n = p.canales.len();
        let c = p.agregar_canal(Canal::nuevo(&format!("MIDI {}", canal + 1), tipo, color_de(n)));
        p.patrones[pat].notas[c] = notas;
    }
    p.patrones[pat].compases = fin.div_ceil(COMPAS).min(64);
    pat
}

pub fn escribir(p: &Proyecto) -> Vec<u8> {
    fn var(v: u32, s: &mut Vec<u8>) {
        for k in (1..4).rev() {
            if v >> (7 * k) != 0 {
                s.push((v >> (7 * k)) as u8 & 0x7f | 0x80);
            }
        }
        s.push(v as u8 & 0x7f);
    }
    fn pista(eventos: &[u8], s: &mut Vec<u8>) {
        s.extend(b"MTrk");
        s.extend(((eventos.len() + 4) as u32).to_be_bytes());
        s.extend(eventos);
        s.extend([0, 0xff, 0x2f, 0]);
    }
    let mut pistas = Vec::new();
    let mut e = vec![0, 0xff, 0x51, 3];
    e.extend(&((60_000_000.0 / p.tempo) as u32).to_be_bytes()[1..]);
    pista(&e, &mut pistas);
    let mut cuantas = 1u16;
    for c in 0..p.canales.len() {
        // (pulso, encender, tono, fuerza): los apagados van primero si coinciden.
        let mut ev: Vec<(u32, bool, u8, u8)> = vec![];
        for k in &p.clips {
            let Contenido::Patron(i) = k.contenido else { continue };
            let pat = &p.patrones[i];
            for n in &pat.notas[c] {
                let mut t = n.inicio as i64 - k.desfase as i64;
                while t < k.duracion as i64 {
                    if t >= 0 {
                        let ini = k.inicio + t as u32;
                        let fin = (ini + n.duracion).min(k.inicio + k.duracion);
                        ev.push((ini, true, n.tono, (n.fuerza * 127.0).clamp(1.0, 127.0) as u8));
                        ev.push((fin, false, n.tono, 0));
                    }
                    t += pat.largo() as i64;
                }
            }
        }
        if ev.is_empty() {
            continue;
        }
        ev.sort();
        let bateria = p.canales[c].tipo == TipoInstrumento::Bateria;
        let canal = if bateria { 9 } else { [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15][c % 15] };
        let nombre = p.canales[c].nombre.as_bytes();
        let mut e = vec![0, 0xff, 0x03];
        var(nombre.len() as u32, &mut e);
        e.extend(nombre);
        let mut antes = 0;
        for (t, on, tono, f) in ev {
            var(t - antes, &mut e);
            e.extend([if on { 0x90 } else { 0x80 } | canal, tono, f]);
            antes = t;
        }
        pista(&e, &mut pistas);
        cuantas += 1;
    }
    let mut s = b"MThd\0\0\0\x06\0\x01".to_vec();
    s.extend(cuantas.to_be_bytes());
    s.extend((PPN as u16).to_be_bytes());
    s.extend(pistas);
    s
}
