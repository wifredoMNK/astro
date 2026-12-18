//! Las IA de GraXpert (modelos ONNX, licencia CC BY-NC-SA 4.0 del equipo de GraXpert):
//! quitar degradados del fondo, quitar ruido y dar nitidez (deconvolución).
//! Se ejecutan aquí mismo con ONNX Runtime; en Windows, por la tarjeta gráfica (DirectML) si se puede.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use ort::session::Session;
use rayon::prelude::*;

use crate::imagen::{gauss, mediana, redimensionar, Imagen};

#[derive(Clone, Copy, PartialEq)]
pub enum Modelo {
    Fondo,
    Ruido,
    NitidezObjeto,
    NitidezEstrellas,
}

impl Modelo {
    fn prefijo(&self) -> &'static str {
        match self {
            Modelo::Fondo => "graxpert-background-",
            Modelo::Ruido => "graxpert-denoise-",
            Modelo::NitidezObjeto => "graxpert-deconv-object-",
            Modelo::NitidezEstrellas => "graxpert-deconv-stellar-",
        }
    }
    fn carpeta_graxpert(&self) -> &'static str {
        match self {
            Modelo::Fondo => "bge-ai-models",
            Modelo::Ruido => "denoise-ai-models",
            Modelo::NitidezObjeto => "deconvolution-object-ai-models",
            Modelo::NitidezEstrellas => "deconvolution-stars-ai-models",
        }
    }
}

fn version_de(nombre: &str) -> Vec<u32> {
    nombre.trim_end_matches(".onnx").rsplit('-').next().unwrap_or("0").split('.').filter_map(|p| p.parse().ok()).collect()
}

impl Modelo {
    pub fn de_nombre(n: &str) -> Option<Modelo> {
        match n {
            "fondo" => Some(Modelo::Fondo),
            "ruido" => Some(Modelo::Ruido),
            "nitidez_objeto" => Some(Modelo::NitidezObjeto),
            "nitidez_estrellas" => Some(Modelo::NitidezEstrellas),
            _ => None,
        }
    }
    /// Fichero, huella SHA-256 y tamaño del modelo que se descarga si falta.
    fn descarga(&self) -> (&'static str, &'static str, u64) {
        match self {
            Modelo::Fondo => ("graxpert-background-1.0.1.onnx", "4ed3ef68c9f44e821ea4e47572770bb9d4d5df447feae3e758d4c0480fca1f03", 217_663_463),
            Modelo::Ruido => ("graxpert-denoise-3.0.2.onnx", "e61c880e7fb955917e91141660e66801c9de5c4f3d9946dc449e5a7dd7346563", 477_703_971),
            Modelo::NitidezObjeto => ("graxpert-deconv-object-1.0.1.onnx", "36b88b422cf98521a27187bc230a5b9bb3565100f66c967911f7f5602bbe7198", 279_252_211),
            Modelo::NitidezEstrellas => ("graxpert-deconv-stellar-1.0.0.onnx", "c9a8a2a4fa40eaca6c3d62f68d060cbeed3f583ca8d6ec07d5f860957f356bba", 279_252_211),
        }
    }
    pub fn megas(&self) -> u64 {
        self.descarga().2 / 1_000_000
    }
}

/// Carpeta donde Astro guarda los modelos que descarga (se fija al arrancar).
static PROPIA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
pub fn fijar_carpeta(p: PathBuf) {
    let _ = PROPIA.set(p);
}

/// Busca el modelo y se queda con la versión más nueva de entre: los que ha descargado Astro,
/// los de un GraXpert instalado y los que vengan junto al programa.
pub fn buscar(modelo: Modelo, recursos: Option<&Path>) -> Option<(PathBuf, String)> {
    let mut cands: Vec<(Vec<u32>, PathBuf)> = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(p) = PROPIA.get() {
        dirs.push(p.clone());
    }
    if let Some(r) = recursos {
        dirs.push(r.join("modelos").join("graxpert"));
    }
    // carpeta del proyecto (para probar sin instalar)
    if let Ok(exe) = std::env::current_exe() {
        for a in exe.ancestors().take(6) {
            dirs.push(a.join("modelos").join("graxpert"));
        }
    }
    for d in &dirs {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with(modelo.prefijo()) && n.ends_with(".onnx") {
                    cands.push((version_de(&n), e.path()));
                }
            }
        }
    }
    // GraXpert instalado aparte
    let mut raices = Vec::new();
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        raices.push(PathBuf::from(l).join("GraXpert").join("GraXpert"));
    }
    if let Ok(hm) = std::env::var("HOME") {
        raices.push(PathBuf::from(&hm).join("Library/Application Support/GraXpert"));
        raices.push(PathBuf::from(&hm).join(".local/share/GraXpert"));
    }
    for r in raices {
        if let Ok(rd) = std::fs::read_dir(r.join(modelo.carpeta_graxpert())) {
            for e in rd.flatten() {
                let p = e.path().join("model.onnx");
                if p.exists() {
                    let v = e.file_name().to_string_lossy().split('.').filter_map(|x| x.parse().ok()).collect();
                    cands.push((v, p));
                }
            }
        }
    }
    cands.sort();
    cands.pop().map(|(v, p)| (p, v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(".")))
}

/// Descarga el modelo que falta a la carpeta de Astro, comprobando que llega entero y sin cambios.
pub fn descargar(modelo: Modelo, parar: &AtomicBool, avance: &(dyn Fn(usize, usize) + Sync)) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    let dir = PROPIA.get().ok_or("No hay carpeta para guardar los modelos.")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (fichero, huella, total) = modelo.descarga();
    let url = format!("https://huggingface.co/jromanghf/graxpert-models/resolve/main/{fichero}");
    let cliente = reqwest::blocking::Client::builder()
        .user_agent("Astro")
        .timeout(std::time::Duration::from_secs(3 * 3600))
        .build()
        .map_err(|e| e.to_string())?;
    let mut r = cliente.get(&url).send().map_err(|e| format!("No se pudo descargar la IA: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("No se pudo descargar la IA ({}).", r.status()));
    }
    let parcial = dir.join(format!("{fichero}.descargando"));
    let mut f = std::fs::File::create(&parcial).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut hecho = 0usize;
    loop {
        if parar.load(Ordering::Relaxed) {
            drop(f);
            let _ = std::fs::remove_file(&parcial);
            return Err("Descarga parada.".into());
        }
        let n = r.read(&mut buf).map_err(|e| format!("La descarga se cortó: {e}"))?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        h.update(&buf[..n]);
        hecho += n;
        avance(hecho, (total as usize).max(hecho));
    }
    drop(f);
    let suma: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if suma != huella {
        let _ = std::fs::remove_file(&parcial);
        return Err("La IA descargada no coincide con la original; se ha borrado. Prueba otra vez.".into());
    }
    let fin = dir.join(fichero);
    std::fs::rename(&parcial, &fin).map_err(|e| e.to_string())?;
    Ok(fin)
}

fn entorno() -> Result<&'static ort::environment::Environment, String> {
    static ENTORNO: std::sync::OnceLock<ort::environment::Environment> = std::sync::OnceLock::new();
    if let Some(e) = ENTORNO.get() {
        return Ok(e);
    }
    let e = ort::init().with_name("astro").build().map_err(|e| e.to_string())?;
    Ok(ENTORNO.get_or_init(|| e))
}

fn sesion(ruta: &Path) -> Result<Session, String> {
    let b = Session::builder(entorno()?).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let b = b.with_execution_providers([ort::ep::DirectML::default().build()]).map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    let b = b.with_execution_providers([ort::ep::CoreML::default().build()]).map_err(|e| e.to_string())?;
    let mut b = b;
    b.commit_from_file(ruta).map_err(|e| format!("No se pudo cargar el modelo de IA: {e}"))
}

fn ejecutar(s: &mut Session, entradas: Vec<(&str, Vec<usize>, Vec<f32>)>) -> Result<(Vec<usize>, Vec<f32>), String> {
    let mut vals: Vec<(String, ort::session::SessionInputValue)> = Vec::new();
    for (n, forma, datos) in entradas {
        let t = ort::value::Tensor::from_array((forma, datos)).map_err(|e| e.to_string())?;
        vals.push((n.to_string(), t.into()));
    }
    let out = s.run(vals).map_err(|e| format!("Fallo de la IA: {e}"))?;
    let (forma, datos) = out[0].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
    Ok((forma.iter().map(|&d| d as usize).collect(), datos.to_vec()))
}

pub type Avance<'a> = &'a (dyn Fn(usize, usize) + Sync);

// ------------------------------------------------------------------ mosaico de teselas
/// Recorre la imagen en teselas `ventana` con paso `paso`, con bordes en espejo, y cose
/// la parte central de cada resultado. `f` recibe un lote de teselas (B×V×V×C) y devuelve lo mismo.
fn por_teselas(
    img: &Imagen,
    ventana: usize,
    paso: usize,
    lote: usize,
    parar: &AtomicBool,
    avance: Avance,
    mut f: impl FnMut(&mut Vec<f32>, usize) -> Result<Vec<f32>, String>,
) -> Result<Imagen, String> {
    let c = img.c;
    let marco = (ventana - paso) / 2;
    let (w, h) = (img.w, img.h);
    let pw = w + 2 * marco + (paso - w % paso) % paso;
    let ph = h + 2 * marco + (paso - h % paso) % paso;
    // imagen con márgenes en espejo
    let espejo = |i: isize, n: usize| -> usize {
        let n = n as isize;
        let mut i = i;
        if i < 0 {
            i = -i - 1;
        }
        if i >= n {
            i = 2 * n - i - 1;
        }
        i.clamp(0, n - 1) as usize
    };
    let mut pad = vec![0.0f32; pw * ph * c];
    pad.par_chunks_mut(pw * c).enumerate().for_each(|(y, fila)| {
        let sy = espejo(y as isize - marco as isize, h);
        for x in 0..pw {
            let sx = espejo(x as isize - marco as isize, w);
            for k in 0..c {
                fila[x * c + k] = img.d[(sy * w + sx) * c + k];
            }
        }
    });
    let mut out = Imagen::nueva(w, h, c);
    let mut pos = Vec::new();
    let mut y = 0;
    while y + ventana <= ph {
        let mut x = 0;
        while x + ventana <= pw {
            pos.push((x, y));
            x += paso;
        }
        y += paso;
    }
    let total = pos.len();
    for (i, grupo) in pos.chunks(lote).enumerate() {
        if parar.load(Ordering::Relaxed) {
            return Err("Parado.".into());
        }
        let mut entrada = Vec::with_capacity(grupo.len() * ventana * ventana * c);
        for &(x, y) in grupo {
            for yy in 0..ventana {
                let ini = ((y + yy) * pw + x) * c;
                entrada.extend_from_slice(&pad[ini..ini + ventana * c]);
            }
        }
        let res = f(&mut entrada, grupo.len())?;
        for (j, &(x, y)) in grupo.iter().enumerate() {
            let base = j * ventana * ventana * c;
            for yy in 0..paso {
                let oy = y + yy; // coordenada sin margen
                if oy >= h {
                    break;
                }
                for xx in 0..paso {
                    let ox = x + xx;
                    if ox >= w {
                        break;
                    }
                    for k in 0..c {
                        out.d[(oy * w + ox) * c + k] = res[base + ((yy + marco) * ventana + xx + marco) * c + k];
                    }
                }
            }
        }
        avance(((i + 1) * lote).min(total), total);
    }
    Ok(out)
}

// ------------------------------------------------------------------ quitar ruido
pub fn quitar_ruido(img: &Imagen, ruta: &Path, version: &str, fuerza: f32, parar: &AtomicBool, avance: Avance) -> Result<Imagen, String> {
    let mut s = sesion(ruta)?;
    let t = if version.starts_with("1.") { 1.0f32 } else { 10.0 };
    let mm = img.mediana_mad(4);
    let (med, mad): (Vec<f32>, Vec<f32>) = mm.iter().map(|(m, d)| (*m, d.max(1e-6))).unzip();
    let c = img.c;
    let res = por_teselas(img, 256, 128, 4, parar, avance, |lote, n| {
        let copia: Vec<f32> = lote
            .iter()
            .enumerate()
            .map(|(i, v)| (v - med[i % c]) / mad[i % c] * 0.04)
            .collect();
        let entrada: Vec<f32> = copia.iter().map(|v| v.clamp(-t, t)).collect();
        let (_, mut sal) = ejecutar(&mut s, vec![("gen_input_image", vec![n, 256, 256, c], entrada)])?;
        for (i, v) in sal.iter_mut().enumerate() {
            let orig = copia[i];
            let x = if orig < t { *v } else { orig };
            *v = x / 0.04 * mad[i % c] + med[i % c];
        }
        Ok(sal)
    })?;
    let mut out = img.clone();
    out.d.par_iter_mut().zip(res.d.par_iter()).enumerate().for_each(|(i, (o, r))| {
        let k = i % c;
        let umbral = t / 0.04 * mad[k] + med[k];
        let mezcla = if *o < umbral { *r } else { *o };
        *o = (mezcla * fuerza + *o * (1.0 - fuerza)).clamp(0.0, 1.0);
    });
    Ok(out)
}

// ------------------------------------------------------------------ fondo
/// Devuelve (imagen corregida, modelo del fondo).
pub fn quitar_fondo(img: &Imagen, ruta: &Path, suavizado: f32, dividir: bool) -> Result<(Imagen, Imagen), String> {
    let mut s = sesion(ruta)?;
    let c = img.c;
    // 240×240 + 8 de borde repetido = 256×256
    let mut peq = vec![0.0f32; 256 * 256 * c];
    let mut med = vec![0.0f32; c];
    let mut mad = vec![0.0f32; c];
    for k in 0..c {
        let plano: Vec<f32> = img.d.iter().skip(k).step_by(c).copied().collect();
        let r = redimensionar(&plano, img.w, img.h, 240, 240);
        for y in 0..256 {
            for x in 0..256 {
                let (sy, sx) = ((y as isize - 8).clamp(0, 239) as usize, (x as isize - 8).clamp(0, 239) as usize);
                peq[(y * 256 + x) * c + k] = r[sy * 240 + sx];
            }
        }
        let mut v: Vec<f32> = peq.iter().skip(k).step_by(c).copied().collect();
        med[k] = mediana(&mut v.clone());
        let mut d: Vec<f32> = v.iter_mut().map(|x| (*x - med[k]).abs()).collect();
        mad[k] = mediana(&mut d).max(1e-6);
    }
    let entrada: Vec<f32> = peq.iter().enumerate().map(|(i, v)| ((v - med[i % c]) / mad[i % c] * 0.04).clamp(-1.0, 1.0)).collect();
    let (_, sal) = ejecutar(&mut s, vec![("gen_input_image", vec![1, 256, 256, c], entrada)])?;
    let mut fondo = Imagen::nueva(img.w, img.h, c);
    for k in 0..c {
        let mut plano: Vec<f32> = (0..256 * 256).map(|i| sal[i * c + k] / 0.04 * mad[k] + med[k]).collect();
        if suavizado > 0.0 {
            plano = gauss(&plano, 256, 256, suavizado * 20.0);
        }
        let mut sin: Vec<f32> = Vec::with_capacity(240 * 240);
        for y in 8..248 {
            sin.extend_from_slice(&plano[y * 256 + 8..y * 256 + 248]);
        }
        let sin = gauss(&sin, 240, 240, 3.0);
        let grande = redimensionar(&sin, 240, 240, img.w, img.h);
        for (i, v) in grande.iter().enumerate() {
            fondo.d[i * c + k] = *v;
        }
    }
    Ok((corregir_fondo(img, &fondo, dividir), fondo))
}

pub fn corregir_fondo(img: &Imagen, fondo: &Imagen, dividir: bool) -> Imagen {
    let c = img.c;
    let n = (img.w * img.h) as f64;
    let mut out = img.clone();
    if dividir {
        let medias: Vec<f32> = (0..c).map(|k| (img.d.iter().skip(k).step_by(c).map(|v| *v as f64).sum::<f64>() / n) as f32).collect();
        out.d.par_iter_mut().zip(fondo.d.par_iter()).enumerate().for_each(|(i, (o, f))| {
            *o = (*o / f.max(1e-6) * medias[i % c]).clamp(0.0, 1.0);
        });
    } else {
        let media = (fondo.d.iter().map(|v| *v as f64).sum::<f64>() / fondo.d.len() as f64) as f32;
        out.d.par_iter_mut().zip(fondo.d.par_iter()).for_each(|(o, f)| *o = (*o - f + media).clamp(0.0, 1.0));
    }
    out
}

// ------------------------------------------------------------------ nitidez (deconvolución)
/// Nitidez con la IA sobre el brillo (no color a color, que cambia el color de las estrellas) y pasada
/// después a los tres colores en proporción. La imagen apilada es muy oscura (cielo ~0,0006): se sube a un
/// nivel como el que espera la IA (cielo ~0,1) y luego se devuelve a su escala.
pub fn nitidez(img: &Imagen, ruta: &Path, version: &str, estrellas: bool, fuerza: f32, fwhm: f32, parar: &AtomicBool, avance: Avance) -> Result<Imagen, String> {
    let lum = img.luminancia();
    let mut muestra: Vec<f32> = lum.iter().step_by(7).copied().collect();
    let med = mediana(&mut muestra).max(1e-6);
    let k = (0.1 / med).clamp(1.0, 2000.0);
    let l = Imagen { w: img.w, h: img.h, c: 1, d: lum.iter().map(|v| v * k).collect() };
    let l2 = nitidez_canales(&l, ruta, version, estrellas, fuerza, fwhm, parar, avance)?;
    let mut out = img.clone();
    let c = img.c;
    let suelo = med * 0.05;
    out.d.par_chunks_mut(c).zip(lum.par_iter().zip(l2.d.par_iter())).for_each(|(p, (a, b))| {
        let nuevo = (b / k).max(0.0);
        let r = (nuevo / a.max(suelo)).clamp(0.0, 20.0);
        for v in p.iter_mut() {
            *v = (*v * r).clamp(0.0, 1.0);
        }
    });
    Ok(out)
}

fn nitidez_canales(img: &Imagen, ruta: &Path, version: &str, estrellas: bool, fuerza: f32, fwhm: f32, parar: &AtomicBool, avance: Avance) -> Result<Imagen, String> {
    let mut s = sesion(ruta)?;
    let fuerza = 0.95 * fuerza;
    let sg = fwhm / 2.355;
    let psf = if estrellas {
        ((sg - 1.5) / 3.0).clamp(0.05, 0.95)
    } else if version == "1.0.0" {
        ((sg - 1.0) / 5.0).clamp(0.05, 0.95)
    } else {
        ((sg - 0.5) / 5.5).clamp(0.05, 0.95)
    };
    let antiguo = !estrellas && version == "1.0.0";
    let c = img.c;
    let v = 512usize;
    let res = por_teselas(img, v, 448, 1, parar, avance, |lote, n| {
        // cada tesela: log, normalizada por su media y desviación; el modelo trabaja color a color
        let mut planos = Vec::with_capacity(n * c * v * v);
        let mut params = Vec::new();
        let mut norm = Vec::new();
        for t in 0..n {
            let tes = &lote[t * v * v * c..(t + 1) * v * v * c];
            // el mínimo, color a color (como GraXpert): con uno común las estrellas salen azuladas
            let mut minimo = vec![f32::INFINITY; c];
            for (i, x) in tes.iter().enumerate() {
                minimo[i % c] = minimo[i % c].min(*x);
            }
            let lg: Vec<f32> = tes.iter().enumerate().map(|(i, x)| (x - minimo[i % c] + 1e-5).ln()).collect();
            let m = lg.iter().map(|x| *x as f64).sum::<f64>() / lg.len() as f64;
            let sd = (lg.iter().map(|x| (*x as f64 - m).powi(2)).sum::<f64>() / lg.len() as f64).sqrt().max(1e-6);
            norm.push((m as f32, sd as f32, minimo));
            for k in 0..c {
                for i in 0..v * v {
                    planos.push((lg[i * c + k] - m as f32) / sd as f32 * 0.1);
                }
                params.push(psf);
                params.push(fuerza);
            }
        }
        let nb = n * c;
        let mut entradas = vec![("gen_input_image", vec![nb, 1, v, v], planos.clone())];
        if antiguo {
            entradas.push(("sigma", vec![nb, 1], (0..nb).map(|_| psf).collect()));
            entradas.push(("strenght", vec![nb, 1], (0..nb).map(|_| fuerza).collect()));
        } else {
            entradas.push(("params", vec![nb, 2], params));
        }
        let (_, sal) = ejecutar(&mut s, entradas)?;
        let mut out = vec![0.0f32; n * v * v * c];
        for t in 0..n {
            let (m, sd, ref minimo) = norm[t];
            for k in 0..c {
                let base = (t * c + k) * v * v;
                for i in 0..v * v {
                    let x = planos[base + i] - sal[base + i];
                    out[t * v * v * c + i * c + k] = (x * sd / 0.1 + m).exp() + minimo[k] - 1e-5;
                }
            }
        }
        Ok(out)
    })?;
    let mut out = res;
    for v in out.d.iter_mut() {
        *v = v.max(0.0);
    }
    Ok(out)
}
