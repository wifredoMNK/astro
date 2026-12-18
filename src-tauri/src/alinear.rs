//! Alinear fotos emparejando sus estrellas: traslación + giro + escala (semejanza).
use rayon::prelude::*;

use crate::imagen::Imagen;

/// x' = a·x − b·y + tx ;  y' = b·x + a·y + ty
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Trans {
    pub a: f64,
    pub b: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Trans {
    pub fn aplicar(&self, p: [f32; 2]) -> [f64; 2] {
        let (x, y) = (p[0] as f64, p[1] as f64);
        [self.a * x - self.b * y + self.tx, self.b * x + self.a * y + self.ty]
    }
    pub fn inversa(&self) -> Trans {
        let d = self.a * self.a + self.b * self.b;
        let (ia, ib) = (self.a / d, -self.b / d);
        Trans { a: ia, b: ib, tx: -(ia * self.tx - ib * self.ty), ty: -(ib * self.tx + ia * self.ty) }
    }
    pub fn giro_grados(&self) -> f64 {
        self.b.atan2(self.a).to_degrees()
    }
}

/// Ajuste por mínimos cuadrados de la semejanza que lleva `p` sobre `q`.
fn ajustar(p: &[[f32; 2]], q: &[[f32; 2]]) -> Option<Trans> {
    let n = p.len() as f64;
    if p.len() < 2 {
        return None;
    }
    let (mut mpx, mut mpy, mut mqx, mut mqy) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..p.len() {
        mpx += p[i][0] as f64;
        mpy += p[i][1] as f64;
        mqx += q[i][0] as f64;
        mqy += q[i][1] as f64;
    }
    mpx /= n;
    mpy /= n;
    mqx /= n;
    mqy /= n;
    let (mut sxx, mut sab, mut sba) = (0.0, 0.0, 0.0);
    for i in 0..p.len() {
        let (px, py) = (p[i][0] as f64 - mpx, p[i][1] as f64 - mpy);
        let (qx, qy) = (q[i][0] as f64 - mqx, q[i][1] as f64 - mqy);
        sxx += px * px + py * py;
        sab += px * qx + py * qy;
        sba += px * qy - py * qx;
    }
    if sxx <= 0.0 {
        return None;
    }
    let a = sab / sxx;
    let b = sba / sxx;
    Some(Trans { a, b, tx: mqx - (a * mpx - b * mpy), ty: mqy - (b * mpx + a * mpy) })
}

fn ransac(p: &[[f32; 2]], q: &[[f32; 2]], umbral: f64) -> Option<(Trans, Vec<usize>)> {
    let n = p.len();
    if n < 3 {
        return ajustar(p, q).map(|t| (t, (0..n).collect()));
    }
    let mut semilla: u64 = 0x9E3779B97F4A7C15;
    let mut azar = || {
        semilla ^= semilla << 13;
        semilla ^= semilla >> 7;
        semilla ^= semilla << 17;
        semilla
    };
    let mut mejor: Option<(Trans, Vec<usize>)> = None;
    for _ in 0..300 {
        let i = (azar() % n as u64) as usize;
        let j = (azar() % n as u64) as usize;
        if i == j {
            continue;
        }
        let Some(t) = ajustar(&[p[i], p[j]], &[q[i], q[j]]) else { continue };
        let s = (t.a * t.a + t.b * t.b).sqrt();
        if !(0.9..1.1).contains(&s) {
            continue;
        }
        let dentro: Vec<usize> = (0..n)
            .filter(|&k| {
                let m = t.aplicar(p[k]);
                ((m[0] - q[k][0] as f64).powi(2) + (m[1] - q[k][1] as f64).powi(2)).sqrt() < umbral
            })
            .collect();
        if mejor.as_ref().map_or(true, |(_, d)| dentro.len() > d.len()) {
            mejor = Some((t, dentro));
        }
    }
    let (_, dentro) = mejor?;
    let pp: Vec<[f32; 2]> = dentro.iter().map(|&k| p[k]).collect();
    let qq: Vec<[f32; 2]> = dentro.iter().map(|&k| q[k]).collect();
    ajustar(&pp, &qq).map(|t| (t, dentro))
}

fn vecino(m: [f64; 2], refe: &[[f32; 2]]) -> (usize, f64) {
    let mut mejor = (0, f64::INFINITY);
    for (k, r) in refe.iter().enumerate() {
        let d = (m[0] - r[0] as f64).powi(2) + (m[1] - r[1] as f64).powi(2);
        if d < mejor.1 {
            mejor = (k, d);
        }
    }
    (mejor.0, mejor.1.sqrt())
}

/// Transformación que lleva las estrellas `pts` sobre las de referencia. Devuelve (trans, emparejadas, error medio).
pub fn emparejar(refe: &[[f32; 2]], pts: &[[f32; 2]]) -> Option<(Trans, usize, f64)> {
    if refe.len() < 6 || pts.len() < 6 {
        return None;
    }
    // 1) votación del desplazamiento con las 80 más brillantes de cada lado
    let (na, nb) = (refe.len().min(80), pts.len().min(80));
    let (lim, paso) = (800.0f32, 4.0f32);
    let nbin = (2.0 * lim / paso) as usize;
    let mut hist = vec![0u32; nbin * nbin];
    for a in &refe[..na] {
        for b in &pts[..nb] {
            let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
            if dx.abs() < lim && dy.abs() < lim {
                let i = ((dx + lim) / paso) as usize;
                let j = ((dy + lim) / paso) as usize;
                if i < nbin && j < nbin {
                    hist[j * nbin + i] += 1;
                }
            }
        }
    }
    let (imax, _) = hist.iter().enumerate().max_by_key(|(_, v)| **v)?;
    let tx = (imax % nbin) as f64 * paso as f64 - lim as f64 + paso as f64 / 2.0;
    let ty = (imax / nbin) as f64 * paso as f64 - lim as f64 + paso as f64 / 2.0;
    let mut t = Trans { a: 1.0, b: 0.0, tx, ty };
    // 2) emparejar por cercanía cada vez más estricta y ajustar
    for tol in [20.0, 6.0, 2.0] {
        let mut p = Vec::new();
        let mut q = Vec::new();
        for s in pts {
            let (k, d) = vecino(t.aplicar(*s), refe);
            if d < tol {
                p.push(*s);
                q.push(refe[k]);
            }
        }
        if p.len() < 6 {
            return None;
        }
        t = ransac(&p, &q, 1.5)?.0;
    }
    let mut n = 0;
    let mut err = 0.0;
    for s in pts {
        let (_, d) = vecino(t.aplicar(*s), refe);
        if d < 1.5 {
            n += 1;
            err += d * d;
        }
    }
    if n == 0 {
        return None;
    }
    Some((t, n, (err / n as f64).sqrt()))
}

fn cubica(t: f32) -> [f32; 4] {
    // núcleo de Keys (a = −0,5), el «bicúbico» habitual
    let a = -0.5f32;
    let f = |x: f32| {
        let x = x.abs();
        if x <= 1.0 {
            (a + 2.0) * x * x * x - (a + 3.0) * x * x + 1.0
        } else if x < 2.0 {
            a * x * x * x - 5.0 * a * x * x + 8.0 * a * x - 4.0 * a
        } else {
            0.0
        }
    };
    [f(t + 1.0), f(t), f(1.0 - t), f(2.0 - t)]
}

/// Lleva una imagen a la posición de la referencia. Lo que queda fuera es NaN.
pub fn deformar(img: &Imagen, t: &Trans) -> Imagen {
    // para cada píxel de destino se busca de dónde viene: la inversa
    let inv = t.inversa();
    let (w, h, c) = (img.w, img.h, img.c);
    let mut out = Imagen::nueva(w, h, c);
    out.d.par_chunks_mut(w * c).enumerate().for_each(|(y, fila)| {
        for x in 0..w {
            let s = inv.aplicar([x as f32, y as f32]);
            let (sx, sy) = (s[0] as f32, s[1] as f32);
            let (x0, y0) = (sx.floor() as isize, sy.floor() as isize);
            if x0 < 1 || y0 < 1 || x0 + 2 >= w as isize || y0 + 2 >= h as isize {
                for k in 0..c {
                    fila[x * c + k] = f32::NAN;
                }
                continue;
            }
            let kx = cubica(sx - x0 as f32);
            let ky = cubica(sy - y0 as f32);
            for k in 0..c {
                let mut acc = 0.0;
                for j in 0..4 {
                    let base = ((y0 - 1 + j as isize) as usize * w) * c;
                    let mut fil = 0.0;
                    for i in 0..4 {
                        fil += kx[i] * img.d[base + (x0 - 1 + i as isize) as usize * c + k];
                    }
                    acc += ky[j] * fil;
                }
                fila[x * c + k] = acc;
            }
        }
    });
    out
}
