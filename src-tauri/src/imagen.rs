//! Imagen en memoria: píxeles en coma flotante, colores intercalados (R, G, B, R, G, B…).
use rayon::prelude::*;

#[derive(Clone)]
pub struct Imagen {
    pub w: usize,
    pub h: usize,
    pub c: usize,
    pub d: Vec<f32>,
}

impl Imagen {
    pub fn nueva(w: usize, h: usize, c: usize) -> Self {
        Imagen { w, h, c, d: vec![0.0; w * h * c] }
    }

    /// Desde planos separados (como vienen en un FIT de 3 planos).
    pub fn desde_planos(w: usize, h: usize, c: usize, planos: &[f32]) -> Self {
        let mut img = Imagen::nueva(w, h, c);
        let n = w * h;
        img.d.par_chunks_mut(c).enumerate().for_each(|(i, px)| {
            for k in 0..c {
                px[k] = planos[k * n + i];
            }
        });
        img
    }

    pub fn a_planos(&self) -> Vec<f32> {
        let n = self.w * self.h;
        let mut out = vec![0.0f32; n * self.c];
        for k in 0..self.c {
            let plano = &mut out[k * n..(k + 1) * n];
            plano.par_iter_mut().enumerate().for_each(|(i, v)| *v = self.d[i * self.c + k]);
        }
        out
    }

    /// Luminancia sencilla (media de los colores).
    pub fn luminancia(&self) -> Vec<f32> {
        let c = self.c;
        self.d.par_chunks(c).map(|p| p.iter().sum::<f32>() / c as f32).collect()
    }

    /// Mediana de cada color tomando un píxel de cada `paso` en cada dirección.
    pub fn medianas(&self, paso: usize) -> Vec<f32> {
        (0..self.c)
            .map(|k| {
                let mut v = muestra_canal(self, k, paso);
                mediana(&mut v)
            })
            .collect()
    }

    /// Mediana y desviación absoluta mediana (MAD, sin el factor 1,4826) de cada color.
    pub fn mediana_mad(&self, paso: usize) -> Vec<(f32, f32)> {
        (0..self.c)
            .map(|k| {
                let mut v = muestra_canal(self, k, paso);
                let m = mediana(&mut v);
                let mut dv: Vec<f32> = v.iter().map(|x| (x - m).abs()).collect();
                (m, mediana(&mut dv))
            })
            .collect()
    }

    pub fn recortar(&self, x0: usize, y0: usize, w: usize, h: usize) -> Imagen {
        let mut out = Imagen::nueva(w, h, self.c);
        let c = self.c;
        out.d.par_chunks_mut(w * c).enumerate().for_each(|(y, fila)| {
            let ini = ((y0 + y) * self.w + x0) * c;
            fila.copy_from_slice(&self.d[ini..ini + w * c]);
        });
        out
    }

    /// Reduce de tamaño promediando bloques (para la vista previa).
    pub fn reducir(&self, max_lado: usize) -> Imagen {
        let f = ((self.w.max(self.h) as f32) / max_lado as f32).ceil().max(1.0) as usize;
        if f <= 1 {
            return self.clone();
        }
        let (w, h, c) = (self.w / f, self.h / f, self.c);
        let mut out = Imagen::nueva(w, h, c);
        out.d.par_chunks_mut(w * c).enumerate().for_each(|(y, fila)| {
            for x in 0..w {
                for k in 0..c {
                    let mut s = 0.0;
                    for dy in 0..f {
                        let base = ((y * f + dy) * self.w + x * f) * c + k;
                        for dx in 0..f {
                            s += self.d[base + dx * c];
                        }
                    }
                    fila[x * c + k] = s / (f * f) as f32;
                }
            }
        });
        out
    }

    pub fn recortar_valores(&mut self) {
        self.d.par_iter_mut().for_each(|v| *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 });
    }
}

pub fn muestra_canal(img: &Imagen, k: usize, paso: usize) -> Vec<f32> {
    let mut v = Vec::with_capacity((img.w / paso + 1) * (img.h / paso + 1));
    for y in (0..img.h).step_by(paso) {
        for x in (0..img.w).step_by(paso) {
            let a = img.d[(y * img.w + x) * img.c + k];
            if a.is_finite() {
                v.push(a);
            }
        }
    }
    v
}

pub fn mediana(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let m = v.len() / 2;
    v.select_nth_unstable_by(m, |a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[m]
}

pub fn percentil(v: &mut [f32], p: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let i = ((v.len() - 1) as f32 * p / 100.0).round() as usize;
    v.select_nth_unstable_by(i, |a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[i]
}

/// Desenfoque gaussiano separable de un plano.
pub fn gauss(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 0.0 {
        return src.to_vec();
    }
    let r = (sigma * 3.0).ceil() as isize;
    let k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let s: f32 = k.iter().sum();
    let k: Vec<f32> = k.iter().map(|v| v / s).collect();
    let mut tmp = vec![0.0f32; w * h];
    tmp.par_chunks_mut(w).enumerate().for_each(|(y, fila)| {
        for x in 0..w {
            let mut a = 0.0;
            for (j, kv) in k.iter().enumerate() {
                let xx = (x as isize + j as isize - r).clamp(0, w as isize - 1) as usize;
                a += kv * src[y * w + xx];
            }
            fila[x] = a;
        }
    });
    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, fila)| {
        for x in 0..w {
            let mut a = 0.0;
            for (j, kv) in k.iter().enumerate() {
                let yy = (y as isize + j as isize - r).clamp(0, h as isize - 1) as usize;
                a += kv * tmp[yy * w + x];
            }
            fila[x] = a;
        }
    });
    out
}

/// Redimensiona un plano con interpolación bilineal.
pub fn redimensionar(src: &[f32], w: usize, h: usize, nw: usize, nh: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; nw * nh];
    let sx = w as f32 / nw as f32;
    let sy = h as f32 / nh as f32;
    out.par_chunks_mut(nw).enumerate().for_each(|(y, fila)| {
        let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (h - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(h - 1);
        let ty = fy - y0 as f32;
        for x in 0..nw {
            let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (w - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(w - 1);
            let tx = fx - x0 as f32;
            let a = src[y0 * w + x0] * (1.0 - tx) + src[y0 * w + x1] * tx;
            let b = src[y1 * w + x0] * (1.0 - tx) + src[y1 * w + x1] * tx;
            fila[x] = a * (1.0 - ty) + b * ty;
        }
    });
    out
}

/// Reduce un plano promediando áreas (como INTER_AREA).
pub fn reducir_area(src: &[f32], w: usize, h: usize, nw: usize, nh: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; nw * nh];
    out.par_chunks_mut(nw).enumerate().for_each(|(y, fila)| {
        let y0 = y * h / nh;
        let y1 = ((y + 1) * h / nh).max(y0 + 1);
        for x in 0..nw {
            let x0 = x * w / nw;
            let x1 = ((x + 1) * w / nw).max(x0 + 1);
            let mut s = 0.0f64;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    s += src[yy * w + xx] as f64;
                }
            }
            fila[x] = (s / ((y1 - y0) * (x1 - x0)) as f64) as f32;
        }
    });
    out
}
