//! Procesado clásico (sin IA): fondo, color, estirado, ajustes y estrellas.
use rayon::prelude::*;

use crate::estrellas::{detectar, fondo_suave};
use crate::imagen::{mediana, Imagen};

// ------------------------------------------------------------------ fondo clásico
fn resolver(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for i in 0..n {
        let p = (i..n).max_by(|&x, &y| a[x][i].abs().partial_cmp(&a[y][i].abs()).unwrap())?;
        if a[p][i].abs() < 1e-14 {
            return None;
        }
        a.swap(i, p);
        b.swap(i, p);
        for j in i + 1..n {
            let f = a[j][i] / a[i][i];
            for k in i..n {
                a[j][k] -= f * a[i][k];
            }
            b[j] -= f * b[i];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| a[i][k] * x[k]).sum();
        x[i] = (b[i] - s) / a[i][i];
    }
    Some(x)
}

fn terminos(x: f64, y: f64, grado: usize) -> Vec<f64> {
    let mut t = Vec::new();
    for g in 0..=grado {
        for i in 0..=g {
            t.push(x.powi((g - i) as i32) * y.powi(i as i32));
        }
    }
    t
}

fn ajustar_poli(pts: &[(f64, f64, f64)], grado: usize) -> Option<Vec<f64>> {
    let n = terminos(0.0, 0.0, grado).len();
    let mut a = vec![vec![0.0; n]; n];
    let mut b = vec![0.0; n];
    for &(x, y, v) in pts {
        let t = terminos(x, y, grado);
        for i in 0..n {
            b[i] += t[i] * v;
            for j in 0..n {
                a[i][j] += t[i] * t[j];
            }
        }
    }
    resolver(a, b)
}

/// Fondo con un polinomio ajustado a las zonas de cielo (se apartan las estrellas y el objeto).
pub fn modelo_fondo(img: &Imagen, grado: usize, celda: usize) -> Imagen {
    let (w, h, c) = (img.w, img.h, img.c);
    let (gw, gh) = (w / celda, h / celda);
    // mediana de cada celda y color
    let celdas: Vec<(f64, f64, Vec<f32>)> = (0..gw * gh)
        .into_par_iter()
        .map(|i| {
            let (cx, cy) = (i % gw, i / gw);
            let mut meds = Vec::with_capacity(c);
            for k in 0..c {
                let mut v = Vec::with_capacity(celda * celda / 4);
                for y in (cy * celda..(cy + 1) * celda).step_by(2) {
                    for x in (cx * celda..(cx + 1) * celda).step_by(2) {
                        v.push(img.d[(y * w + x) * c + k]);
                    }
                }
                meds.push(mediana(&mut v));
            }
            let x = ((cx as f64 + 0.5) * celda as f64 / w as f64) * 2.0 - 1.0;
            let y = ((cy as f64 + 0.5) * celda as f64 / h as f64) * 2.0 - 1.0;
            (x, y, meds)
        })
        .collect();
    // apartar celdas con objeto: varias vueltas quitando las que quedan muy por encima del ajuste
    let lum = |m: &Vec<f32>| m.iter().sum::<f32>() as f64 / c as f64;
    let mut vivas: Vec<bool> = vec![true; celdas.len()];
    {
        let mut ls: Vec<f32> = celdas.iter().map(|(_, _, m)| lum(m) as f32).collect();
        let med = mediana(&mut ls.clone());
        let mut d: Vec<f32> = ls.iter_mut().map(|v| (*v - med).abs()).collect();
        let mad = 1.4826 * mediana(&mut d);
        for (i, (_, _, m)) in celdas.iter().enumerate() {
            if lum(m) as f32 > med + 3.0 * mad.max(1e-6) {
                vivas[i] = false;
            }
        }
    }
    for _ in 0..6 {
        let pts: Vec<(f64, f64, f64)> = celdas.iter().zip(&vivas).filter(|(_, v)| **v).map(|((x, y, m), _)| (*x, *y, lum(m))).collect();
        let Some(coef) = ajustar_poli(&pts, grado) else { break };
        let res: Vec<f64> = celdas
            .iter()
            .map(|(x, y, m)| lum(m) - terminos(*x, *y, grado).iter().zip(&coef).map(|(a, b)| a * b).sum::<f64>())
            .collect();
        let mut rv: Vec<f32> = res.iter().zip(&vivas).filter(|(_, v)| **v).map(|(r, _)| *r as f32).collect();
        let mut ab: Vec<f32> = rv.iter_mut().map(|r| r.abs()).collect();
        let sig = 1.4826 * mediana(&mut ab) as f64;
        let mut cambio = false;
        for (i, r) in res.iter().enumerate() {
            let viva = *r < 2.0 * sig.max(1e-9);
            if vivas[i] && !viva {
                vivas[i] = false;
                cambio = true;
            }
        }
        if !cambio {
            break;
        }
    }
    let mut fondo = Imagen::nueva(w, h, c);
    for k in 0..c {
        let pts: Vec<(f64, f64, f64)> = celdas.iter().zip(&vivas).filter(|(_, v)| **v).map(|((x, y, m), _)| (*x, *y, m[k] as f64)).collect();
        let coef = ajustar_poli(&pts, grado).unwrap_or_else(|| {
            let mut v: Vec<f32> = pts.iter().map(|p| p.2 as f32).collect();
            let mut z = vec![0.0; terminos(0.0, 0.0, grado).len()];
            z[0] = mediana(&mut v) as f64;
            z
        });
        fondo.d.par_chunks_mut(w * c).enumerate().for_each(|(y, fila)| {
            let yy = ((y as f64 + 0.5) / h as f64) * 2.0 - 1.0;
            for x in 0..w {
                let xx = ((x as f64 + 0.5) / w as f64) * 2.0 - 1.0;
                fila[x * c + k] = terminos(xx, yy, grado).iter().zip(&coef).map(|(a, b)| a * b).sum::<f64>() as f32;
            }
        });
    }
    fondo
}

// ------------------------------------------------------------------ color
/// Iguala el fondo de los tres colores (solo desplazamiento).
pub fn neutralizar_fondo(img: &mut Imagen) {
    let meds = img.medianas(6);
    let obj = meds.iter().sum::<f32>() / meds.len() as f32;
    img.d.par_chunks_mut(3).for_each(|p| {
        for k in 0..3 {
            p[k] = (p[k] - meds[k] + obj).clamp(0.0, 1.0);
        }
    });
}

/// Ganancias de color para que la estrella media salga blanca.
pub fn balance_por_estrellas(img: &Imagen) -> [f32; 3] {
    let (w, h) = (img.w, img.h);
    let lum = img.luminancia();
    let m = detectar(&lum, w, h, 1.0, 400, 0.9);
    let fondos: Vec<Vec<f32>> = (0..3)
        .map(|k| {
            let p: Vec<f32> = img.d.iter().skip(k).step_by(3).copied().collect();
            fondo_suave(&p, w, h, 32)
        })
        .collect();
    let mut rg = Vec::new();
    let mut bg = Vec::new();
    for pt in &m.pts {
        let (x, y) = (pt[0].round() as isize, pt[1].round() as isize);
        if x < 6 || y < 6 || x >= w as isize - 6 || y >= h as isize - 6 {
            continue;
        }
        let mut s = [0.0f32; 3];
        for dy in -5..=5 {
            for dx in -5..=5 {
                let i = (y + dy) as usize * w + (x + dx) as usize;
                for k in 0..3 {
                    s[k] += (img.d[i * 3 + k] - fondos[k][i]).max(0.0);
                }
            }
        }
        if s[1] > 0.0 {
            rg.push(s[0] / s[1]);
            bg.push(s[2] / s[1]);
        }
    }
    if rg.len() < 10 {
        return [1.0, 1.0, 1.0];
    }
    let r = mediana(&mut rg).max(1e-3);
    let b = mediana(&mut bg).max(1e-3);
    let g = [1.0 / r, 1.0, 1.0 / b];
    let mx = g.iter().cloned().fold(0.0f32, f32::max);
    [g[0] / mx, g[1] / mx, g[2] / mx]
}

/// Aplica ganancias de color manteniendo el fondo donde estaba, y quita el exceso de verde.
pub fn aplicar_color(img: &mut Imagen, g: [f32; 3], verde: f32) {
    let meds = img.medianas(6);
    let fondo = meds.iter().sum::<f32>() / 3.0;
    img.d.par_chunks_mut(3).for_each(|p| {
        for k in 0..3 {
            p[k] = (fondo + (p[k] - meds[k]) * g[k]).clamp(0.0, 1.0);
        }
        if verde > 0.0 {
            let neutro = (p[0] + p[2]) / 2.0;
            if p[1] > neutro {
                p[1] -= verde * (p[1] - neutro);
            }
        }
    });
}

// ------------------------------------------------------------------ estirado
pub fn mtf(m: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    (m - 1.0) * x / ((2.0 * m - 1.0) * x - m)
}

/// Tono medio que lleva `x` a `y`.
pub fn tono_para(x: f32, y: f32) -> f32 {
    // mtf(m, x) = y  →  m = x(y−1) / (2xy − x − y)
    let d = 2.0 * x * y - x - y;
    if d.abs() < 1e-9 {
        return 0.5;
    }
    (x * (y - 1.0) / d).clamp(1e-6, 0.999999)
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct Estirado {
    /// 0 = automático puro; >0, fuerza del estirado que conserva el color (arcoseno hiperbólico)
    pub fuerza: f32,
    /// nivel del fondo del cielo al final (0,05 – 0,4)
    pub fondo: f32,
    /// recorte del negro, en desviaciones del cielo (normal 2,8)
    pub negro: f32,
    /// 0 – 1: cuánto se protegen las zonas brillantes (núcleo de galaxias)
    pub nucleo: f32,
}

pub fn estadisticas(img: &Imagen) -> (f32, f32) {
    let mm = img.mediana_mad(4);
    let med = mm.iter().map(|x| x.0).sum::<f32>() / mm.len() as f32;
    let mad = mm.iter().map(|x| x.1).sum::<f32>() / mm.len() as f32 * 1.4826;
    (med, mad)
}

fn asinh(x: f32) -> f32 {
    (x + (x * x + 1.0).sqrt()).ln()
}

/// Estirado de un píxel. `est` son la mediana y la desviación del cielo de la imagen COMPLETA,
/// para que la vista previa (reducida) y el resultado final salgan iguales.
fn preparar_estirado(e: &Estirado, est: (f32, f32), fondo_obj: f32) -> impl Fn(&mut [f32]) + Sync + Send + Clone {
    let (med, mad) = est;
    let negro = (med - e.negro * mad).max(0.0).min(0.99);
    let beta = e.fuerza.max(0.0);
    let k = if beta > 0.0 { asinh(beta) } else { 1.0 };
    let base = move |p: &mut [f32]| {
        for v in p.iter_mut() {
            *v = ((*v - negro) / (1.0 - negro)).clamp(0.0, 1.0);
        }
        if beta > 0.0 {
            let l = (p[0] + p[1] + p[2]) / 3.0;
            if l > 0.0 {
                let f = asinh(beta * l) / k / l;
                for v in p.iter_mut() {
                    *v = (*v * f).min(1.0);
                }
            }
        }
    };
    // dónde queda el cielo tras el primer paso, para llevarlo a su nivel con los tonos medios
    let mut cielo = [med, med, med];
    base(&mut cielo);
    let t = tono_para(cielo[0].max(1e-6), fondo_obj);
    move |p: &mut [f32]| {
        base(p);
        for v in p.iter_mut() {
            *v = mtf(t, *v);
        }
    }
}

pub fn estirar(img: &Imagen, e: &Estirado, est: (f32, f32)) -> Imagen {
    let fuerte = preparar_estirado(e, est, e.fondo);
    let mut out = img.clone();
    if e.nucleo <= 0.0 {
        out.d.par_chunks_mut(3).for_each(|p| fuerte(p));
        return out;
    }
    // proteger el núcleo: en lo muy brillante se mezcla con un estirado más suave
    let suave = preparar_estirado(&Estirado { fuerza: e.fuerza * 0.3, ..e.clone() }, est, e.fondo * 0.55);
    out.d.par_chunks_mut(3).for_each(|p| {
        let mut s = [p[0], p[1], p[2]];
        fuerte(p);
        suave(&mut s);
        let l = (p[0] + p[1] + p[2]) / 3.0;
        let t = ((l - 0.45) / 0.5).clamp(0.0, 1.0);
        let w = t * t * (3.0 - 2.0 * t) * e.nucleo;
        for k in 0..3 {
            p[k] = p[k] * (1.0 - w) + s[k] * w;
        }
    });
    out
}

// ------------------------------------------------------------------ ajustes finales
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct Ajustes {
    pub negro: f32,      // 0 – 0,3
    pub brillo: f32,     // −1 – 1
    pub contraste: f32,  // −1 – 1
    pub saturacion: f32, // 0 – 3 (1 = igual)
    pub verde: f32,      // 0 – 1
    /// curvas: la del conjunto (RGB) y la de cada color; puntos (x, y) de 0 a 1
    pub curvas: [Vec<(f32, f32)>; 4],
}

/// Tabla de 4096 valores de una curva que pasa por los puntos, sin ondular (cúbica monótona).
/// None si es la recta (no cambia nada).
pub fn tabla_curva(pts: &[(f32, f32)]) -> Option<Vec<f32>> {
    let mut p: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))).collect();
    p.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    p.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-4);
    if p.len() < 2 || p.iter().all(|&(x, y)| (x - y).abs() < 1e-4) {
        return None;
    }
    let n = p.len();
    let d: Vec<f32> = (0..n - 1).map(|i| (p[i + 1].1 - p[i].1) / (p[i + 1].0 - p[i].0)).collect();
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
    }
    for i in 0..n - 1 {
        if d[i].abs() < 1e-9 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[i] = t * a * d[i];
                m[i + 1] = t * b * d[i];
            }
        }
    }
    let mut out = vec![0.0f32; 4096];
    let mut k = 0;
    for (j, o) in out.iter_mut().enumerate() {
        let x = j as f32 / 4095.0;
        if x <= p[0].0 {
            *o = p[0].1;
            continue;
        }
        if x >= p[n - 1].0 {
            *o = p[n - 1].1;
            continue;
        }
        while k + 1 < n - 1 && x > p[k + 1].0 {
            k += 1;
        }
        let h = p[k + 1].0 - p[k].0;
        let t = (x - p[k].0) / h;
        let (t2, t3) = (t * t, t * t * t);
        *o = ((2.0 * t3 - 3.0 * t2 + 1.0) * p[k].1 + (t3 - 2.0 * t2 + t) * h * m[k] + (-2.0 * t3 + 3.0 * t2) * p[k + 1].1
            + (t3 - t2) * h * m[k + 1])
            .clamp(0.0, 1.0);
    }
    Some(out)
}

fn por_tabla(t: &[f32], v: f32) -> f32 {
    t[((v.clamp(0.0, 1.0) * 4095.0).round()) as usize]
}

pub fn ajustar(img: &Imagen, a: &Ajustes) -> Imagen {
    let mut out = img.clone();
    let m = (0.5 - a.brillo * 0.4).clamp(0.05, 0.95);
    let s = |x: f32| x * x * (3.0 - 2.0 * x);
    out.d.par_chunks_mut(3).for_each(|p| {
        for v in p.iter_mut() {
            let mut x = ((*v - a.negro) / (1.0 - a.negro)).clamp(0.0, 1.0);
            x = mtf(m, x);
            x += a.contraste * (s(x) - x);
            *v = x.clamp(0.0, 1.0);
        }
        if a.verde > 0.0 {
            let neutro = (p[0] + p[2]) / 2.0;
            if p[1] > neutro {
                p[1] -= a.verde * (p[1] - neutro);
            }
        }
        if (a.saturacion - 1.0).abs() > 1e-3 {
            let l = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            // el fondo oscuro casi no se satura, para no sacar ruido de color
            let t = ((l - 0.03) / 0.25).clamp(0.0, 1.0);
            let k = 1.0 + (a.saturacion - 1.0) * t;
            for v in p.iter_mut() {
                *v = (l + (*v - l) * k).clamp(0.0, 1.0);
            }
        }
    });
    // curvas: primero la del conjunto y luego la de cada color
    let tablas: Vec<Option<Vec<f32>>> = a.curvas.iter().map(|c| tabla_curva(c)).collect();
    if tablas.iter().any(|t| t.is_some()) {
        out.d.par_chunks_mut(3).for_each(|p| {
            for k in 0..3 {
                let mut v = p[k];
                if let Some(t) = &tablas[0] {
                    v = por_tabla(t, v);
                }
                if let Some(t) = &tablas[k + 1] {
                    v = por_tabla(t, v);
                }
                p[k] = v;
            }
        });
    }
    out
}

// ------------------------------------------------------------------ estrellas
/// Capa de estrellas a partir de la foto y la foto sin estrellas («unscreen»).
pub fn capa_estrellas(con: &Imagen, sin: &Imagen) -> Imagen {
    let mut out = con.clone();
    out.d.par_iter_mut().zip(sin.d.par_iter()).for_each(|(o, s)| {
        *o = (1.0 - (1.0 - *o) / (1.0 - s).max(1e-4)).clamp(0.0, 1.0);
    });
    out
}

/// Encoge las estrellas (mínimo en un disco de radio r) y las mezcla con su original.
fn encoger(capa: &Imagen, r: f32) -> Imagen {
    if r <= 0.0 {
        return capa.clone();
    }
    let ri = r.ceil() as isize;
    let disco: Vec<(isize, isize)> = (-ri..=ri).flat_map(|y| (-ri..=ri).map(move |x| (y, x))).filter(|(y, x)| ((y * y + x * x) as f32) <= r * r + 0.5).collect();
    let (w, h, c) = (capa.w, capa.h, capa.c);
    let mut out = capa.clone();
    out.d.par_chunks_mut(w * c).enumerate().for_each(|(y, fila)| {
        for x in 0..w {
            for k in 0..c {
                let mut m = f32::INFINITY;
                for &(dy, dx) in &disco {
                    let yy = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                    let xx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                    m = m.min(capa.d[(yy * w + xx) * c + k]);
                }
                fila[x * c + k] = m;
            }
        }
    });
    let frac = r - r.floor();
    if frac > 0.0 && r >= 1.0 {
        let menos = encoger(capa, r.floor());
        out.d.par_iter_mut().zip(menos.d.par_iter()).for_each(|(o, m)| *o = *m * (1.0 - frac) + *o * frac);
    }
    out
}

/// Vuelve a juntar la foto sin estrellas con las estrellas (más pequeñas y suaves si se pide).
pub fn juntar(sin: &Imagen, estrellas: &Imagen, tamano: f32, intensidad: f32) -> Imagen {
    let capa = encoger(estrellas, tamano);
    let mut out = sin.clone();
    out.d.par_iter_mut().zip(capa.d.par_iter()).for_each(|(o, s)| {
        *o = (1.0 - (1.0 - *o) * (1.0 - (s * intensidad).clamp(0.0, 1.0))).clamp(0.0, 1.0);
    });
    out
}

/// Vista estirada automática para mirar una imagen lineal (no cambia los datos).
pub fn vista_automatica(img: &Imagen, est: (f32, f32)) -> Imagen {
    estirar(img, &Estirado { fuerza: 0.0, fondo: 0.25, negro: 2.8, nucleo: 0.0 }, est)
}
