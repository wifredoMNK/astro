//! Calibrar (restar el dark) y revelar el color de las fotos sueltas (mosaico Bayer).
use rayon::prelude::*;

use crate::imagen::Imagen;

/// Color de cada posición del mosaico: [(0,0), (0,1), (1,0), (1,1)] con R=0, G=1, B=2.
pub fn patron(nombre: &str) -> [usize; 4] {
    let col = |ch: char| match ch {
        'R' => 0,
        'B' => 2,
        _ => 1,
    };
    let s: Vec<char> = nombre.trim().to_uppercase().chars().collect();
    if s.len() >= 4 {
        [col(s[0]), col(s[1]), col(s[2]), col(s[3])]
    } else {
        [1, 0, 2, 1] // GRBG si la cabecera no dice otro
    }
}

/// Resta el dark (o el nivel base si no hay dark).
pub fn restar_dark(raw: &mut [f32], dark: Option<&[f32]>, base: f32) {
    match dark {
        Some(d) => raw.par_iter_mut().zip(d.par_iter()).for_each(|(v, k)| *v -= k),
        None => raw.par_iter_mut().for_each(|v| *v -= base),
    }
}

/// Revelado bilineal: cada color que falta es la media de los vecinos de ese color.
pub fn revelar(raw: &[f32], w: usize, h: usize, pat: [usize; 4]) -> Imagen {
    // vecinos de cada color, para cada una de las 4 posiciones del mosaico
    let mut vec: [[Vec<(isize, isize)>; 3]; 4] = Default::default();
    for py in 0..2 {
        for px in 0..2 {
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let cy = ((py as isize + dy).rem_euclid(2)) as usize;
                    let cx = ((px as isize + dx).rem_euclid(2)) as usize;
                    let col = pat[cy * 2 + cx];
                    vec[py * 2 + px][col].push((dy, dx));
                }
            }
        }
    }
    let mut img = Imagen::nueva(w, h, 3);
    img.d.par_chunks_mut(w * 3).enumerate().for_each(|(y, fila)| {
        for x in 0..w {
            let pos = (y & 1) * 2 + (x & 1);
            let propio = pat[pos];
            for c in 0..3 {
                let v = if c == propio {
                    raw[y * w + x]
                } else {
                    let lista = &vec[pos][c];
                    let mut s = 0.0;
                    for &(dy, dx) in lista {
                        // en los bordes se refleja dos píxeles para no cambiar de color
                        let mut yy = y as isize + dy;
                        let mut xx = x as isize + dx;
                        if yy < 0 {
                            yy += 2
                        }
                        if yy >= h as isize {
                            yy -= 2
                        }
                        if xx < 0 {
                            xx += 2
                        }
                        if xx >= w as isize {
                            xx -= 2
                        }
                        s += raw[yy as usize * w + xx as usize];
                    }
                    s / lista.len() as f32
                };
                fila[x * 3 + c] = v;
            }
        }
    });
    img
}

/// Luminancia a media resolución sumando cada bloque 2×2 del mosaico (sin revelar).
pub fn superpixel(raw: &[f32], w: usize, h: usize) -> (Vec<f32>, usize, usize) {
    let (w2, h2) = (w / 2, h / 2);
    let mut out = vec![0.0f32; w2 * h2];
    out.par_chunks_mut(w2).enumerate().for_each(|(y, fila)| {
        let a = &raw[(2 * y) * w..(2 * y + 1) * w];
        let b = &raw[(2 * y + 1) * w..(2 * y + 2) * w];
        for x in 0..w2 {
            fila[x] = a[2 * x] + a[2 * x + 1] + b[2 * x] + b[2 * x + 1];
        }
    });
    (out, w2, h2)
}
