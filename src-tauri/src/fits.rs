//! Lectura y escritura de FIT (el formato de los telescopios). Solo lo que hace falta:
//! imágenes de 2 dimensiones (fotos sin revelar) o de 3 planos (color).
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use crate::imagen::Imagen;

pub struct Fits {
    pub dims: Vec<usize>, // [ancho, alto, (planos)]
    pub datos: Vec<f32>,
    pub cab: HashMap<String, String>,
    pub orden_cab: Vec<String>,
}

impl Fits {
    pub fn num(&self, k: &str) -> Option<f64> {
        self.cab.get(k).and_then(|v| v.trim().parse::<f64>().ok())
    }
    pub fn txt(&self, k: &str) -> Option<String> {
        self.cab.get(k).map(|v| v.trim().to_string())
    }
    pub fn ancho(&self) -> usize {
        self.dims[0]
    }
    pub fn alto(&self) -> usize {
        self.dims[1]
    }
}

pub fn leer_cabecera(ruta: &Path) -> Result<(HashMap<String, String>, Vec<String>, usize), String> {
    let mut f = BufReader::new(File::open(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?);
    leer_cab(&mut f, ruta)
}

fn leer_cab<R: Read>(f: &mut R, ruta: &Path) -> Result<(HashMap<String, String>, Vec<String>, usize), String> {
    let mut cab = HashMap::new();
    let mut orden = Vec::new();
    let mut bloque = [0u8; 2880];
    let mut bloques = 0;
    loop {
        f.read_exact(&mut bloque).map_err(|e| format!("{}: cabecera incompleta ({e})", ruta.display()))?;
        bloques += 1;
        for i in 0..36 {
            let s: String = bloque[i * 80..i * 80 + 80].iter().map(|&b| if b < 128 { b as char } else { '?' }).collect();
            let k = s[..8].trim().to_string();
            if k == "END" {
                return Ok((cab, orden, bloques));
            }
            if &s[8..10] == "= " {
                let resto = &s[10..];
                let v = if resto.trim_start().starts_with('\'') {
                    let t = resto.trim_start();
                    let fin = t[1..].find('\'').map(|p| p + 1).unwrap_or(t.len());
                    t[1..fin].trim().to_string()
                } else {
                    resto.split('/').next().unwrap_or("").trim().to_string()
                };
                if !cab.contains_key(&k) {
                    orden.push(k.clone());
                }
                cab.insert(k, v);
            }
        }
        if bloques > 200 {
            return Err(format!("{}: no parece un FIT", ruta.display()));
        }
    }
}

pub fn leer(ruta: &Path) -> Result<Fits, String> {
    let mut f = BufReader::with_capacity(1 << 20, File::open(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?);
    let (cab, orden_cab, _) = leer_cab(&mut f, ruta)?;
    let g = |k: &str| cab.get(k).and_then(|v| v.parse::<f64>().ok());
    let bitpix = g("BITPIX").ok_or("FIT sin BITPIX")? as i32;
    let naxis = g("NAXIS").unwrap_or(0.0) as usize;
    let dims: Vec<usize> = (1..=naxis).map(|i| g(&format!("NAXIS{i}")).unwrap_or(1.0) as usize).collect();
    if dims.len() < 2 {
        return Err(format!("{}: no es una imagen", ruta.display()));
    }
    let n: usize = dims.iter().product();
    let bytes = (bitpix.unsigned_abs() as usize / 8) * n;
    let mut raw = vec![0u8; bytes];
    f.read_exact(&mut raw).map_err(|e| format!("{}: datos incompletos ({e})", ruta.display()))?;
    let bzero = g("BZERO").unwrap_or(0.0) as f32;
    let bscale = g("BSCALE").unwrap_or(1.0) as f32;
    let datos: Vec<f32> = match bitpix {
        8 => raw.iter().map(|&b| b as f32 * bscale + bzero).collect(),
        16 => raw.chunks_exact(2).map(|b| i16::from_be_bytes([b[0], b[1]]) as f32 * bscale + bzero).collect(),
        32 => raw.chunks_exact(4).map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f32 * bscale + bzero).collect(),
        -32 => raw.chunks_exact(4).map(|b| f32::from_be_bytes([b[0], b[1], b[2], b[3]]) * bscale + bzero).collect(),
        -64 => raw
            .chunks_exact(8)
            .map(|b| f64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32 * bscale + bzero)
            .collect(),
        _ => return Err(format!("{}: BITPIX {bitpix} no admitido", ruta.display())),
    };
    Ok(Fits { dims, datos, cab, orden_cab })
}

/// Lee un FIT ya apilado (color o gris) como Imagen con valores 0..1.
pub fn leer_imagen(ruta: &Path) -> Result<(Imagen, HashMap<String, String>), String> {
    let f = leer(ruta)?;
    let (w, h) = (f.ancho(), f.alto());
    let c = if f.dims.len() >= 3 { f.dims[2].min(3) } else { 1 };
    if f.dims.len() == 2 && f.cab.contains_key("BAYERPAT") {
        return Err("Es una imagen suelta sin revelar: ábrela desde «Apilar», eligiendo su carpeta.".into());
    }
    let mut img = Imagen::desde_planos(w, h, c, &f.datos[..w * h * c]);
    // a 0..1: los enteros se dividen por su máximo; los flotantes ya suelen venir así
    let bitpix = f.num("BITPIX").unwrap_or(-32.0) as i32;
    let maxv = match bitpix {
        8 => 255.0,
        16 => 65535.0,
        32 => 4294967295.0,
        _ => {
            let mut m = 0.0f32;
            for v in &img.d {
                if v.is_finite() && *v > m {
                    m = *v;
                }
            }
            if m > 1.0 { m } else { 1.0 }
        }
    };
    if maxv != 1.0 {
        img.d.iter_mut().for_each(|v| *v /= maxv);
    }
    if c == 1 {
        // se trabaja siempre en color
        let mut rgb = Imagen::nueva(w, h, 3);
        for i in 0..w * h {
            let v = img.d[i];
            rgb.d[i * 3] = v;
            rgb.d[i * 3 + 1] = v;
            rgb.d[i * 3 + 2] = v;
        }
        img = rgb;
    }
    img.recortar_valores();
    Ok((img, f.cab))
}

fn tarjeta(k: &str, v: &str, comentario: &str) -> String {
    let s = if comentario.is_empty() { format!("{:<8}= {:>20}", k, v) } else { format!("{:<8}= {:>20} / {}", k, v, comentario) };
    format!("{:<80}", &s[..s.len().min(80)])
}

pub enum Valor {
    Txt(String),
    Num(f64),
    Ent(i64),
}

/// Escribe una imagen como FIT de 32 bits en coma flotante (planos R, G, B).
pub fn escribir(ruta: &Path, img: &Imagen, extra: &[(&str, Valor)]) -> Result<(), String> {
    let mut cab = String::new();
    cab += &tarjeta("SIMPLE", "T", "");
    cab += &tarjeta("BITPIX", "-32", "");
    let ejes = if img.c > 1 { 3 } else { 2 };
    cab += &tarjeta("NAXIS", &ejes.to_string(), "");
    cab += &tarjeta("NAXIS1", &img.w.to_string(), "");
    cab += &tarjeta("NAXIS2", &img.h.to_string(), "");
    if img.c > 1 {
        cab += &tarjeta("NAXIS3", &img.c.to_string(), "");
    }
    cab += &tarjeta("ROWORDER", "'TOP-DOWN'", "");
    for (k, v) in extra {
        let s = match v {
            Valor::Txt(t) => format!("'{}'", t.replace('\'', "")),
            Valor::Num(n) => format!("{n}"),
            Valor::Ent(n) => n.to_string(),
        };
        cab += &tarjeta(k, &s, "");
    }
    cab += &format!("{:<80}", "END");
    while cab.len() % 2880 != 0 {
        cab.push(' ');
    }
    let f = File::create(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
    let mut f = BufWriter::with_capacity(1 << 20, f);
    f.write_all(cab.as_bytes()).map_err(|e| e.to_string())?;
    let planos = img.a_planos();
    let mut buf = Vec::with_capacity(planos.len() * 4);
    for v in &planos {
        buf.extend_from_slice(&v.to_be_bytes());
    }
    let relleno = (2880 - buf.len() % 2880) % 2880;
    buf.extend(std::iter::repeat(0u8).take(relleno));
    f.write_all(&buf).map_err(|e| e.to_string())?;
    f.flush().map_err(|e| e.to_string())
}
