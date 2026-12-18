//! Encontrar estrellas y medir la calidad de una foto.
use rayon::prelude::*;

use crate::imagen::{gauss, mediana, redimensionar, reducir_area};

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Medida {
    pub pts: Vec<[f32; 2]>,
    pub flujo: Vec<f32>,
    pub fwhm: f32,
    pub cielo: f32,
    pub ruido: f32,
}

/// Modelo suave del fondo: medias de bloques de 16, filtro de mediana 5×5 y vuelta al tamaño.
pub fn fondo_suave(lum: &[f32], w: usize, h: usize, bloque: usize) -> Vec<f32> {
    let (gw, gh) = ((w / bloque).max(1), (h / bloque).max(1));
    let peq = reducir_area(lum, w, h, gw, gh);
    let mut med = vec![0.0f32; gw * gh];
    med.par_chunks_mut(gw).enumerate().for_each(|(y, fila)| {
        let mut caja = Vec::with_capacity(25);
        for x in 0..gw {
            caja.clear();
            for dy in -2isize..=2 {
                for dx in -2isize..=2 {
                    let yy = (y as isize + dy).clamp(0, gh as isize - 1) as usize;
                    let xx = (x as isize + dx).clamp(0, gw as isize - 1) as usize;
                    caja.push(peq[yy * gw + xx]);
                }
            }
            fila[x] = mediana(&mut caja);
        }
    });
    redimensionar(&med, gw, gh, w, h)
}

/// Busca estrellas en una luminancia. `escala` convierte sus coordenadas a las de la foto completa.
pub fn detectar(lum: &[f32], w: usize, h: usize, escala: f32, maximo: usize, saturado: f32) -> Medida {
    let fondo = fondo_suave(lum, w, h, 16);
    let res: Vec<f32> = lum.par_iter().zip(fondo.par_iter()).map(|(a, b)| a - b).collect();
    let mut muestra: Vec<f32> = (0..h).step_by(4).flat_map(|y| (0..w).step_by(4).map(move |x| (y, x))).map(|(y, x)| res[y * w + x]).collect();
    let m = mediana(&mut muestra);
    let mut dev: Vec<f32> = muestra.iter().map(|v| (v - m).abs()).collect();
    let ruido = 1.4826 * mediana(&mut dev);
    let mut fo: Vec<f32> = (0..h).step_by(8).flat_map(|y| (0..w).step_by(8).map(move |x| (y, x))).map(|(y, x)| fondo[y * w + x]).collect();
    let cielo = mediana(&mut fo);
    let suave = gauss(&res, w, h, 1.0);
    let umbral = 6.0 * ruido.max(1e-9);
    let borde = 12usize;
    // máximos locales en una ventana de 7×7
    let mut picos: Vec<(f32, usize, usize)> = (borde..h.saturating_sub(borde))
        .into_par_iter()
        .flat_map_iter(|y| {
            let suave = &suave;
            (borde..w.saturating_sub(borde)).filter_map(move |x| {
                let v = suave[y * w + x];
                if v <= umbral {
                    return None;
                }
                for dy in -3isize..=3 {
                    for dx in -3isize..=3 {
                        if (dy != 0 || dx != 0) && suave[(y as isize + dy) as usize * w + (x as isize + dx) as usize] > v {
                            return None;
                        }
                    }
                }
                Some((v, x, y))
            })
        })
        .collect();
    picos.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    picos.truncate(maximo);
    let r = 4isize;
    let mut pts = Vec::new();
    let mut flujo = Vec::new();
    let mut sig = Vec::new();
    for &(_, x, y) in &picos {
        let (mut s, mut sx, mut sy, mut maxl) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for dy in -r..=r {
            for dx in -r..=r {
                let i = (y as isize + dy) as usize * w + (x as isize + dx) as usize;
                let v = res[i].max(0.0);
                s += v;
                sx += v * dx as f32;
                sy += v * dy as f32;
                maxl = maxl.max(lum[i]);
            }
        }
        if s <= 0.0 || maxl > saturado {
            continue;
        }
        let (cx, cy) = (sx / s, sy / s);
        let mut var = 0.0;
        for dy in -r..=r {
            for dx in -r..=r {
                let v = res[(y as isize + dy) as usize * w + (x as isize + dx) as usize].max(0.0);
                var += v * ((dx as f32 - cx).powi(2) + (dy as f32 - cy).powi(2));
            }
        }
        let desplaz = (escala - 1.0) / 2.0;
        pts.push([(x as f32 + cx) * escala + desplaz, (y as f32 + cy) * escala + desplaz]);
        flujo.push(s);
        sig.push((var / s / 2.0).sqrt());
    }
    let fwhm = if sig.is_empty() { f32::NAN } else { mediana(&mut sig.clone()) * 2.355 * escala };
    Medida { pts, flujo, fwhm, cielo, ruido }
}
