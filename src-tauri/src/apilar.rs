//! Apilado de las imágenes sueltas de una o varias carpetas (sesiones de noches distintas)
//! o de cualquier cámara de color con FIT. Cada carpeta se calibra con su propio dark.
//!
//! 1. Calibrar con el master dark   2. Medir cada foto (estrellas, nitidez, cielo, ruido)
//! 3. Descartar las malas           4. Alinear con la de referencia
//! 5. Sumar con pesos y rechazo sigma (aviones, satélites, rayos y píxeles calientes no votan)
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::alinear::{deformar, emparejar, Trans};
use crate::calibrar::{patron, restar_dark, revelar, superpixel};
use crate::estrellas::{detectar, Medida};
use crate::fits;
use crate::imagen::{mediana, percentil, Imagen};

#[derive(Clone, Serialize)]
pub struct Progreso {
    pub fase: String,
    pub hecho: usize,
    pub total: usize,
}

#[derive(Clone, Deserialize)]
pub struct Opciones {
    /// Una carpeta por sesión (noches distintas del mismo objeto).
    #[serde(default)]
    pub carpetas: Vec<String>,
    /// O una sola carpeta con todo dentro (noches, filtros, darks…): se organiza sola (`explorar`).
    #[serde(default)]
    pub raiz: Option<String>,
    /// Con `raiz`: el objeto que se apila (si dentro hay varios) …
    #[serde(default)]
    pub objeto: Option<String>,
    /// … los grupos que se dejan fuera (por su `clave`) …
    #[serde(default)]
    pub fuera: Vec<String>,
    /// … y el filtro elegido a mano para un grupo (clave → "normal", "doble"…).
    #[serde(default)]
    pub filtro_grupo: std::collections::HashMap<String, String>,
    /// Carpeta aparte con el dark (opcional): un master dark o varias imágenes de dark sueltas.
    #[serde(default)]
    pub darks: Option<String>,
    /// "permisiva", "normal" o "estricta"
    pub exigencia: String,
    pub kappa: f32,
    /// Filtro de cada carpeta: "normal", "doble" (Hα + OIII), "doble_s" (SII + OIII), "ha", "oiii" o "sii"
    /// (vacío = el de su cabecera).
    #[serde(default)]
    pub filtros: Vec<String>,
    /// Cómo se juntan filtros distintos: "natural", "hoo" o "sho" (vacío = el que encaje).
    #[serde(default)]
    pub paleta: String,
}

/// Qué deja pasar un filtro, por el nombre que pone la cámara en la cabecera (FILTER).
pub fn tipo_de_filtro(nombre: &str) -> &'static str {
    let n = nombre.trim().to_uppercase();
    let tiene = |v: &[&str]| v.iter().any(|x| n.contains(x));
    let ha = tiene(&["HA", "H-A", "HALPHA", "H-ALPHA"]);
    let o3 = tiene(&["OIII", "O3", "O-III"]);
    let s2 = tiene(&["SII", "S2", "S-II"]);
    if s2 && !ha && !o3 {
        "sii"
    } else if s2 && o3 && !ha {
        "doble_s"
    } else if ha && o3 || tiene(&["LP", "DUAL", "L-E", "L-X", "L-U", "NBZ", "ALP", "UHC", "QUAD", "TRI", "DOBLE"]) {
        "doble"
    } else if ha {
        "ha"
    } else if o3 {
        "oiii"
    } else {
        "normal"
    }
}

/// Nombre del filtro para el usuario.
pub fn nombre_de_filtro(t: &str) -> &'static str {
    match t {
        "doble" => "doble banda",
        "doble_s" => "doble banda SII",
        "ha" => "Hα",
        "oiii" => "OIII",
        "sii" => "SII",
        _ => "normal",
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Foto {
    pub nombre: String,
    pub ruta: PathBuf,
    /// carpeta (sesión) de la que viene
    pub sesion: usize,
    /// lo que se multiplica para igualarla a la exposición de la primera sesión
    pub escala: f32,
    pub medida: Medida,
    pub temp: f32,
    pub fecha: String,
    pub valida: bool,
    pub motivo: String,
    pub peso: f32,
    pub trans: Option<Trans>,
}

#[derive(Clone, Serialize)]
pub struct Informe {
    pub objeto: String,
    pub total: usize,
    pub usadas: usize,
    pub referencia: String,
    pub exposicion: f32,
    pub minutos: f32,
    pub dark: String,
    pub fwhm: f32,
    pub rechazados_pct: f32,
    pub segundos: f32,
    pub descartadas: Vec<(String, String)>,
    pub fichero: String,
    pub sesiones: usize,
    /// Si se juntaron filtros distintos, cuáles y cómo ("" si solo hay uno).
    pub filtros: String,
}

pub struct Resultado {
    pub imagen: Imagen,
    pub cobertura: Vec<f32>,
    pub informe: Informe,
}

fn es_fit(p: &Path) -> bool {
    p.extension().map(|e| {
        let e = e.to_string_lossy().to_lowercase();
        e == "fit" || e == "fits" || e == "fts"
    }) == Some(true)
}

/// Fotos sueltas y master dark de una carpeta.
pub fn listar(carpeta: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let mut luces = Vec::new();
    let mut darks = Vec::new();
    let leer = std::fs::read_dir(carpeta).map_err(|e| format!("{}: {e}", carpeta.display()))?;
    for e in leer.flatten() {
        let p = e.path();
        if !es_fit(&p) {
            continue;
        }
        let nombre = p.file_name().unwrap().to_string_lossy().to_lowercase();
        if nombre.starts_with("masterdark") {
            darks.push(p);
            continue;
        }
        if nombre.starts_with("stacked") || nombre.contains("wizardstack") || nombre.starts_with("apilado") {
            continue;
        }
        if let Ok((cab, _, _)) = fits::leer_cabecera(&p) {
            let ejes = cab.get("NAXIS").map(|s| s.as_str()) == Some("2");
            let tipo = cab.get("IMAGETYP").map(|s| s.to_lowercase()).unwrap_or_else(|| "light".into());
            if ejes && tipo.contains("light") {
                luces.push(p);
            } else if ejes && tipo.contains("dark") {
                darks.push(p);
            }
        }
    }
    luces.sort();
    darks.sort();
    Ok((luces, darks))
}

/// Imágenes de dark de una carpeta (todas las FIT de una sola capa, se llamen como se llamen).
pub fn listar_darks(carpeta: &Path) -> Result<Vec<PathBuf>, String> {
    let mut v = Vec::new();
    let leer = std::fs::read_dir(carpeta).map_err(|e| format!("{}: {e}", carpeta.display()))?;
    for e in leer.flatten() {
        let p = e.path();
        if !es_fit(&p) {
            continue;
        }
        if let Ok((cab, _, _)) = fits::leer_cabecera(&p) {
            let tipo = cab.get("IMAGETYP").map(|s| s.to_lowercase()).unwrap_or_default();
            let nombre = p.file_name().unwrap().to_string_lossy().to_lowercase();
            if cab.get("NAXIS").map(|s| s.as_str()) == Some("2") && (tipo.contains("dark") || nombre.contains("dark") || tipo.is_empty()) {
                v.push(p);
            }
        }
    }
    v.sort();
    Ok(v)
}

/// Imágenes sueltas de la carpeta elegida que van juntas: las de una misma subcarpeta, filtro y exposición.
pub struct Grupo {
    /// subcarpeta, relativa a la elegida («» si es ella misma)
    pub sitio: String,
    pub luces: Vec<PathBuf>,
    /// el dark que le toca: los de su misma carpeta o, si no, los de otra con la misma exposición
    pub darks: Vec<PathBuf>,
    pub sitio_dark: Option<String>,
    pub filtro: String,
    pub exposicion: f64,
    pub objeto: String,
    /// la noche (la fecha de la tarde en que empezó)
    pub fecha: String,
}

impl Grupo {
    pub fn clave(&self) -> String {
        format!("{}|{}|{}|{}", self.sitio, self.fecha, self.filtro, self.exposicion)
    }
}

/// La noche de una fecha y hora (DATE-OBS, en hora universal): antes del mediodía cuenta como la noche anterior.
fn noche(fecha_hora: &str) -> String {
    let d: String = fecha_hora.chars().take(10).collect();
    let hora: u32 = fecha_hora.get(11..13).and_then(|h| h.parse().ok()).unwrap_or(12);
    let p: Vec<i32> = d.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 3 || hora >= 12 {
        return d;
    }
    let (mut a, mut m, mut dia) = (p[0], p[1], p[2] - 1);
    if dia == 0 {
        m -= 1;
        if m == 0 {
            m = 12;
            a -= 1;
        }
        let bisiesto = (a % 4 == 0 && a % 100 != 0) || a % 400 == 0;
        dia = [31, if bisiesto { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) as usize];
    }
    format!("{a:04}-{m:02}-{dia:02}")
}

struct Ficha {
    ruta: PathBuf,
    carpeta: PathBuf,
    ancho: usize,
    exp: f64,
    filtro: String,
    objeto: String,
    fecha: String,
}

/// Recorre la carpeta elegida y todo lo que hay dentro (hasta 6 niveles) y lo organiza solo: imágenes sueltas
/// por subcarpeta, filtro y exposición, cada grupo con su dark. Devuelve también los apilados ya hechos.
pub fn explorar(raiz: &Path) -> Result<(Vec<Grupo>, Vec<String>), String> {
    if !raiz.is_dir() {
        return Err(format!("No existe la carpeta {}", raiz.display()));
    }
    let mut luces: Vec<Ficha> = Vec::new();
    let mut darks: Vec<Ficha> = Vec::new();
    let mut apilados: Vec<String> = Vec::new();
    let mut pendientes = vec![(raiz.to_path_buf(), 0usize)];
    while let Some((dir, nivel)) = pendientes.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let carpeta_de_darks = dir.file_name().map_or(false, |n| n.to_string_lossy().to_lowercase().contains("dark"));
        for e in rd.flatten() {
            let p = e.path();
            let nombre = e.file_name().to_string_lossy().to_lowercase();
            if p.is_dir() {
                // «suspect_subs»: las que la cámara aparta por dudosas
                if nivel < 6 && !nombre.starts_with('.') && !nombre.contains("suspect") {
                    pendientes.push((p, nivel + 1));
                }
                continue;
            }
            if !es_fit(&p) {
                continue;
            }
            if nombre.starts_with("apilado") {
                apilados.push(p.strip_prefix(raiz).unwrap_or(&p).display().to_string());
                continue;
            }
            if nombre.starts_with("stacked") || nombre.contains("wizardstack") {
                continue;
            }
            let Ok((cab, _, _)) = fits::leer_cabecera(&p) else { continue };
            if cab.get("NAXIS").map(|s| s.as_str()) != Some("2") {
                continue;
            }
            let tipo = cab.get("IMAGETYP").map(|s| s.to_lowercase()).unwrap_or_default();
            let num = |k: &str| cab.get(k).and_then(|v| v.parse::<f64>().ok());
            let f = Ficha {
                ruta: p.clone(),
                carpeta: dir.clone(),
                ancho: num("NAXIS1").unwrap_or(0.0) as usize,
                exp: num("EXPTIME").or(num("EXPOSURE")).unwrap_or(0.0),
                filtro: cab.get("FILTER").cloned().unwrap_or_default(),
                objeto: cab.get("OBJECT").cloned().unwrap_or_default(),
                fecha: cab.get("DATE-OBS").map(|d| noche(d)).unwrap_or_default(),
            };
            let es_dark = tipo.contains("dark") || nombre.starts_with("masterdark") || (tipo.is_empty() && (carpeta_de_darks || nombre.contains("dark")));
            if es_dark {
                darks.push(f);
            } else if tipo.is_empty() || tipo.contains("light") {
                luces.push(f);
            }
            // flats y bias: de momento no se usan
        }
    }
    // grupos: misma carpeta, filtro y exposición
    let mut grupos: Vec<Grupo> = Vec::new();
    luces.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    for f in &luces {
        let sitio = f.carpeta.strip_prefix(raiz).unwrap_or(&f.carpeta).display().to_string();
        match grupos.iter_mut().find(|g| g.sitio == sitio && g.fecha == f.fecha && g.filtro == f.filtro && (g.exposicion - f.exp).abs() < 0.01) {
            Some(g) => g.luces.push(f.ruta.clone()),
            None => grupos.push(Grupo {
                sitio,
                luces: vec![f.ruta.clone()],
                darks: Vec::new(),
                sitio_dark: None,
                filtro: f.filtro.clone(),
                exposicion: f.exp,
                objeto: f.objeto.clone(),
                fecha: f.fecha.clone(),
            }),
        }
    }
    // el dark de cada grupo: los de su carpeta; si no, los de la carpeta más cercana con la misma exposición y tamaño
    for g in grupos.iter_mut() {
        let carpeta = g.luces[0].parent().unwrap().to_path_buf();
        let ancho = luces.iter().find(|f| f.ruta == g.luces[0]).map(|f| f.ancho).unwrap_or(0);
        let aqui: Vec<&Ficha> = darks.iter().filter(|d| d.carpeta == carpeta && d.ancho == ancho).collect();
        let elegidos: Vec<&Ficha> = if !aqui.is_empty() {
            aqui
        } else {
            let validos: Vec<&Ficha> = darks.iter().filter(|d| d.ancho == ancho && (d.exp - g.exposicion).abs() < 0.5).collect();
            let comun = |d: &Ficha| d.carpeta.components().zip(carpeta.components()).take_while(|(a, b)| a == b).count();
            match validos.iter().map(|d| comun(d)).max() {
                Some(m) => {
                    let sitio = validos.iter().find(|d| comun(d) == m).unwrap().carpeta.clone();
                    validos.into_iter().filter(|d| d.carpeta == sitio).collect()
                }
                None => Vec::new(),
            }
        };
        if let Some(d) = elegidos.first() {
            if d.carpeta != carpeta {
                g.sitio_dark = Some(d.carpeta.strip_prefix(raiz).unwrap_or(&d.carpeta).display().to_string());
            }
        }
        g.darks = elegidos.into_iter().map(|d| d.ruta.clone()).collect();
    }
    grupos.sort_by(|a, b| a.fecha.cmp(&b.fecha).then(a.sitio.cmp(&b.sitio)).then(a.filtro.cmp(&b.filtro)));
    apilados.sort();
    Ok((grupos, apilados))
}

fn ancho_de(p: &Path) -> Option<usize> {
    fits::leer_cabecera(p).ok().and_then(|(c, _, _)| c.get("NAXIS1").and_then(|v| v.parse().ok()))
}

/// Junta varias imágenes de dark en una: media quitando en cada punto lo que se aparta más de 3 sigmas
/// (rayos cósmicos). Dos pasadas leyendo de disco para no llenar la memoria.
fn juntar_darks(lista: &[PathBuf], avisar: &(dyn Fn(Progreso) + Sync), parar: &AtomicBool) -> Result<Vec<f32>, String> {
    let n = lista.len();
    let total = 2 * n;
    let fase = "Juntando las imágenes de dark".to_string();
    let mut suma: Vec<f64> = Vec::new();
    let mut sum2: Vec<f64> = Vec::new();
    for (i, d) in lista.iter().enumerate() {
        if parar.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Parado.".into());
        }
        let f = fits::leer(d)?;
        if suma.is_empty() {
            suma = vec![0.0; f.datos.len()];
            sum2 = vec![0.0; f.datos.len()];
        }
        if f.datos.len() != suma.len() {
            return Err(format!("{} no tiene el mismo tamaño que los demás darks.", d.display()));
        }
        for (k, &v) in f.datos.iter().enumerate() {
            suma[k] += v as f64;
            sum2[k] += (v as f64) * (v as f64);
        }
        avisar(Progreso { fase: fase.clone(), hecho: i + 1, total });
    }
    let nf = n as f64;
    let media: Vec<f32> = suma.iter().map(|s| (s / nf) as f32).collect();
    let lim: Vec<f32> = suma.iter().zip(&sum2).map(|(s, q)| {
        let m = s / nf;
        (3.0 * ((q / nf - m * m).max(0.0)).sqrt()).max(1.0) as f32
    }).collect();
    drop(sum2);
    let mut cuenta = vec![0u16; media.len()];
    for v in suma.iter_mut() { *v = 0.0; }
    for (i, d) in lista.iter().enumerate() {
        if parar.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Parado.".into());
        }
        let f = fits::leer(d)?;
        for (k, &v) in f.datos.iter().enumerate() {
            if (v - media[k]).abs() <= lim[k] {
                suma[k] += v as f64;
                cuenta[k] += 1;
            }
        }
        avisar(Progreso { fase: fase.clone(), hecho: n + i + 1, total });
    }
    Ok(suma.iter().zip(&cuenta).zip(&media).map(|((s, &c), &m)| if c > 0 { (s / c as f64) as f32 } else { m }).collect())
}

/// El dark de una sesión: varias imágenes sueltas se juntan; si hay master dark, el de temperatura más parecida.
fn elegir_dark(darks: Vec<PathBuf>, w: usize, temp0: f64, avisar: &(dyn Fn(Progreso) + Sync), parar: &AtomicBool) -> Result<(Option<Vec<f32>>, String), String> {
    let (masters, sueltos): (Vec<PathBuf>, Vec<PathBuf>) = darks.into_iter().partition(|d| {
        d.file_name().unwrap().to_string_lossy().to_lowercase().starts_with("masterdark")
    });
    let mut dark: Option<Vec<f32>> = None;
    let mut nombre_dark = String::from("ninguno (se resta el nivel base)");
    if masters.is_empty() && sueltos.len() >= 2 {
        let usar: Vec<PathBuf> = sueltos.iter().filter(|d| ancho_de(d) == Some(w)).cloned().collect();
        if usar.len() >= 2 {
            dark = Some(juntar_darks(&usar, avisar, parar)?);
            nombre_dark = format!("{} imágenes de dark juntadas", usar.len());
        }
    }
    let masters = if masters.is_empty() && dark.is_none() { sueltos } else { masters };
    let mut mejor = f64::INFINITY;
    for d in &masters {
        if let Ok((cab, _, _)) = fits::leer_cabecera(d) {
            let t = cab.get("CCD-TEMP").and_then(|v| v.parse::<f64>().ok()).unwrap_or(temp0);
            let mismo = cab.get("NAXIS1").and_then(|v| v.parse::<usize>().ok()) == Some(w);
            if mismo && (t - temp0).abs() < mejor {
                mejor = (t - temp0).abs();
                if let Ok(f) = fits::leer(d) {
                    dark = Some(f.datos);
                    nombre_dark = d.file_name().unwrap().to_string_lossy().to_string();
                }
            }
        }
    }
    Ok((dark, nombre_dark))
}

struct Sesion {
    luces: Vec<PathBuf>,
    dark: Option<Vec<f32>>,
    base: f32,
    escala: f32,
    exposicion: f32,
    filtro: String,
}

pub fn apilar(op: &Opciones, avisar: &(dyn Fn(Progreso) + Sync), parar: &AtomicBool) -> Result<Resultado, String> {
    let t0 = Instant::now();
    let mut listas = Vec::new();
    let mut sitios: Vec<String> = Vec::new();
    let mut filtros_raiz: Vec<String> = Vec::new();
    match op.raiz.as_deref().map(|r| r.trim()).filter(|r| !r.is_empty()) {
        Some(r) => {
            let (grupos, _) = explorar(Path::new(r))?;
            let obj = op.objeto.as_deref().unwrap_or("");
            let grupos: Vec<Grupo> = grupos.into_iter().filter(|g| (obj.is_empty() || g.objeto == obj) && !op.fuera.contains(&g.clave())).collect();
            if grupos.is_empty() {
                return Err("En esa carpeta no hay imágenes sueltas (FIT).".into());
            }
            for g in grupos {
                sitios.push(if g.sitio.is_empty() { r.to_string() } else { g.sitio.clone() });
                filtros_raiz.push(op.filtro_grupo.get(&g.clave()).cloned().unwrap_or_default());
                listas.push((g.luces, g.darks));
            }
        }
        None => {
            let carpetas: Vec<PathBuf> = op.carpetas.iter().map(|c| c.trim()).filter(|c| !c.is_empty()).map(PathBuf::from).collect();
            if carpetas.is_empty() {
                return Err("Elige al menos una carpeta de imágenes sueltas.".into());
            }
            for c in &carpetas {
                let (luces, darks) = listar(c)?;
                if luces.is_empty() {
                    return Err(format!("En la carpeta {} no hay imágenes sueltas (FIT).", c.display()));
                }
                listas.push((luces, darks));
                sitios.push(c.display().to_string());
            }
        }
    }
    if listas.iter().map(|l| l.0.len()).sum::<usize>() < 2 {
        return Err("Hacen falta al menos dos imágenes sueltas (FIT) para apilar.".into());
    }
    let primera = fits::leer(&listas[0].0[0])?;
    let (w, h) = (primera.ancho(), primera.alto());
    let pat = patron(&primera.txt("BAYERPAT").unwrap_or_else(|| "GRBG".into()));
    let objeto = primera.txt("OBJECT").unwrap_or_default();
    let exposicion = primera.num("EXPTIME").or(primera.num("EXPOSURE")).unwrap_or(0.0) as f32;
    drop(primera);

    // el dark de cada sesión (si hay carpeta de dark, manda ella para todas)
    let carpeta_dark = op.darks.as_ref().map(|d| d.trim()).filter(|d| !d.is_empty()).map(PathBuf::from);
    let darks_comunes = match &carpeta_dark {
        Some(c) => Some(listar_darks(c)?),
        None => None,
    };
    let mut sesiones: Vec<Sesion> = Vec::new();
    let mut nombres_dark: Vec<String> = Vec::new();
    for (i, (luces, darks)) in listas.into_iter().enumerate() {
        let f = fits::leer_cabecera(&luces[0])?.0;
        let dim = |k: &str| f.get(k).and_then(|v| v.parse::<usize>().ok());
        if dim("NAXIS1") != Some(w) || dim("NAXIS2") != Some(h) {
            return Err(format!("Las imágenes de {} son de otro tamaño que las de la primera carpeta.", sitios[i]));
        }
        let num = |k: &str| f.get(k).and_then(|v| v.parse::<f64>().ok());
        let temp = num("CCD-TEMP").unwrap_or(0.0);
        let exp = num("EXPTIME").or(num("EXPOSURE")).unwrap_or(exposicion as f64) as f32;
        let filtro = match (if op.raiz.is_some() { filtros_raiz.get(i) } else { op.filtros.get(i) }).map(|s| s.trim()).filter(|s| !s.is_empty()) {
            Some(s) => s.to_string(),
            None => tipo_de_filtro(f.get("FILTER").map(|s| s.as_str()).unwrap_or("")).to_string(),
        };
        let (dark, nombre) = elegir_dark(darks_comunes.clone().unwrap_or(darks), w, temp, avisar, parar)?;
        nombres_dark.push(nombre);
        sesiones.push(Sesion {
            luces,
            dark,
            base: num("BIAS").unwrap_or(0.0) as f32,
            escala: if exp > 0.0 && exposicion > 0.0 { exposicion / exp } else { 1.0 },
            exposicion: exp,
            filtro,
        });
    }
    nombres_dark.dedup();
    let nombre_dark = nombres_dark.join(" · ");
    let calibrar = |datos: &mut [f32], s: &Sesion| {
        restar_dark(datos, s.dark.as_deref(), s.base);
        if s.escala != 1.0 {
            datos.iter_mut().for_each(|v| *v *= s.escala);
        }
    };
    let luces: Vec<(usize, PathBuf)> = sesiones.iter().enumerate().flat_map(|(i, s)| s.luces.iter().map(move |p| (i, p.clone()))).collect();

    // 1) medir cada foto (6 a la vez para no llenar la memoria)
    let total = luces.len();
    let hechas = std::sync::atomic::AtomicUsize::new(0);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(6).build().map_err(|e| e.to_string())?;
    let medidas: Vec<Result<Foto, String>> = pool.install(|| {
        luces
            .par_iter()
            .map(|(si, p)| {
                if parar.load(Ordering::Relaxed) {
                    return Err("parado".into());
                }
                let mut f = fits::leer(p)?;
                calibrar(&mut f.datos, &sesiones[*si]);
                let (lum, w2, h2) = superpixel(&f.datos, w, h);
                let medida = detectar(&lum, w2, h2, 2.0, 300, 4.0 * 60000.0);
                let n = hechas.fetch_add(1, Ordering::Relaxed) + 1;
                if n % 5 == 0 || n == total {
                    avisar(Progreso { fase: "Midiendo las imágenes".into(), hecho: n, total });
                }
                Ok(Foto {
                    nombre: p.file_name().unwrap().to_string_lossy().to_string(),
                    ruta: p.clone(),
                    sesion: *si,
                    escala: sesiones[*si].escala,
                    medida,
                    temp: f.num("CCD-TEMP").unwrap_or(0.0) as f32,
                    fecha: f.txt("DATE-OBS").unwrap_or_default(),
                    valida: true,
                    motivo: String::new(),
                    peso: 0.0,
                    trans: None,
                })
            })
            .collect()
    });
    if parar.load(Ordering::Relaxed) {
        return Err("Apilado parado.".into());
    }
    let mut fotos: Vec<Foto> = medidas.into_iter().collect::<Result<_, _>>()?;

    // 2) calificar
    let (fmin, kf, kc) = match op.exigencia.as_str() {
        "permisiva" => (0.3, 6.0, 6.0),
        "estricta" => (0.7, 2.0, 3.0),
        _ => (0.5, 4.0, 4.0),
    };
    let estad = |v: Vec<f32>| {
        let mut v: Vec<f32> = v.into_iter().filter(|x| x.is_finite()).collect();
        let m = mediana(&mut v);
        let mut d: Vec<f32> = v.iter().map(|x| (x - m).abs()).collect();
        (m, 1.4826 * mediana(&mut d))
    };
    let (mn, _) = estad(fotos.iter().map(|f| f.medida.pts.len() as f32).collect());
    let (mfw, dfw) = estad(fotos.iter().map(|f| f.medida.fwhm).collect());
    let (mci, dci) = estad(fotos.iter().map(|f| f.medida.cielo).collect());
    for f in fotos.iter_mut() {
        let m = &f.medida;
        if (m.pts.len() as f32) < fmin * mn {
            f.valida = false;
            f.motivo = format!("pocas estrellas ({})", m.pts.len());
        } else if !m.fwhm.is_finite() || m.fwhm > mfw + kf * dfw.max(0.1) {
            f.valida = false;
            f.motivo = format!("estrellas gordas o movidas ({:.1} px)", m.fwhm);
        } else if m.cielo > mci + kc * dci.max(1.0) {
            f.valida = false;
            f.motivo = "cielo con nubes o claridad".into();
        }
    }
    let nota = |f: &Foto| if f.valida { (f.medida.pts.len() as f32 / mn) / (f.medida.fwhm / mfw).powi(2) } else { 0.0 };
    let iref = (0..fotos.len()).max_by(|&a, &b| nota(&fotos[a]).partial_cmp(&nota(&fotos[b])).unwrap()).unwrap();
    let refe = fotos[iref].medida.pts.clone();
    let (fw_ref, ruido_ref) = (fotos[iref].medida.fwhm, fotos[iref].medida.ruido);

    // 3) alinear (solo con las listas de estrellas)
    avisar(Progreso { fase: "Alineando".into(), hecho: 0, total: 1 });
    let error_max = if op.exigencia == "estricta" { 0.6 } else { 0.9 };
    fotos.par_iter_mut().for_each(|f| {
        if !f.valida {
            return;
        }
        match emparejar(&refe, &f.medida.pts) {
            Some((t, n, err)) if n >= 15 && err <= error_max => {
                f.trans = Some(t);
                f.peso = (ruido_ref / f.medida.ruido).powi(2) * (fw_ref / f.medida.fwhm).powi(2);
            }
            Some((_, n, err)) => {
                f.valida = false;
                f.motivo = format!("no encaja bien ({n} estrellas, error {err:.2} px)");
            }
            None => {
                f.valida = false;
                f.motivo = "no se pudo alinear".into();
            }
        }
    });
    let pmax = fotos.iter().filter(|f| f.valida).map(|f| f.peso).fold(0.0f32, f32::max).max(1e-9);
    fotos.iter_mut().for_each(|f| f.peso /= pmax);
    let usar: Vec<&Foto> = fotos.iter().filter(|f| f.valida).collect();
    if usar.len() < 2 {
        return Err("Quedan menos de dos imágenes válidas: prueba con la exigencia «permisiva».".into());
    }

    let preparar = |f: &Foto| -> Result<Imagen, String> {
        let mut raw = fits::leer(&f.ruta)?;
        calibrar(&mut raw.datos, &sesiones[f.sesion]);
        let rgb = revelar(&raw.datos, w, h, pat);
        drop(raw);
        let mut al = deformar(&rgb, f.trans.as_ref().unwrap());
        drop(rgb);
        // igualar el fondo del cielo (solo un desplazamiento por color)
        let fondo = al.medianas(8);
        al.d.par_chunks_mut(3).for_each(|p| {
            for k in 0..3 {
                p[k] -= fondo[k];
            }
        });
        Ok(al)
    };

    // 4) y 5) suma de un grupo de imágenes (todas, o las de un mismo filtro): fondo del cielo a cero
    let np = w * h;
    let integrar = |usar: &[&Foto], etiqueta: &str| -> Result<(Imagen, Vec<f32>, u64, u64), String> {
    let n = usar.len();
    let mut s1 = vec![0.0f64; np * 3];
    let mut s2 = vec![0.0f64; np * 3];
    let mut sw = vec![0.0f32; np];
    let lote = 2;
    for (i, grupo) in usar.chunks(lote).enumerate() {
        if parar.load(Ordering::Relaxed) {
            return Err("Apilado parado.".into());
        }
        let hechas: Vec<Result<Imagen, String>> = grupo.par_iter().map(|f| preparar(f)).collect();
        for (f, al) in grupo.iter().zip(hechas) {
            let al = al?;
            let pw = f.peso as f64;
            s1.par_chunks_mut(3)
                .zip(s2.par_chunks_mut(3))
                .zip(sw.par_iter_mut())
                .zip(al.d.par_chunks(3))
                .for_each(|(((a, b), c), x)| {
                    if x[1].is_finite() {
                        for k in 0..3 {
                            let v = x[k] as f64;
                            a[k] += pw * v;
                            b[k] += pw * v * v;
                        }
                        *c += pw as f32;
                    }
                });
        }
        avisar(Progreso { fase: format!("Sumando{etiqueta} (1.ª pasada)"), hecho: ((i + 1) * lote).min(n), total: n });
    }
    let mut media = vec![0.0f32; np * 3];
    let mut sigma = vec![0.0f32; np * 3];
    media
        .par_chunks_mut(3)
        .zip(sigma.par_chunks_mut(3))
        .enumerate()
        .for_each(|(i, (m, s))| {
            let pw = (sw[i] as f64).max(1e-12);
            for k in 0..3 {
                let mu = s1[i * 3 + k] / pw;
                m[k] = mu as f32;
                s[k] = (s2[i * 3 + k] / pw - mu * mu).max(0.0).sqrt() as f32;
            }
        });
    drop(s2);
    let mut muestra: Vec<f32> = sigma.iter().step_by(97).copied().filter(|v| *v > 0.0).collect();
    let suelo = 0.5 * mediana(&mut muestra);
    sigma.par_iter_mut().for_each(|s| *s = s.max(suelo));

    // 5) segunda pasada: lo que se sale de media ± kappa·sigma no vota
    let kappa = op.kappa.max(1.5);
    s1.par_iter_mut().for_each(|v| *v = 0.0);
    let mut w3 = vec![0.0f32; np * 3];
    let mut rechazados: u64 = 0;
    let mut contados: u64 = 0;
    for (i, grupo) in usar.chunks(lote).enumerate() {
        if parar.load(Ordering::Relaxed) {
            return Err("Apilado parado.".into());
        }
        let hechas: Vec<Result<Imagen, String>> = grupo.par_iter().map(|f| preparar(f)).collect();
        for (f, al) in grupo.iter().zip(hechas) {
            let al = al?;
            let pw = f.peso;
            let (r, c) = s1
                .par_iter_mut()
                .zip(w3.par_iter_mut())
                .zip(al.d.par_iter())
                .zip(media.par_iter().zip(sigma.par_iter()))
                .map(|(((a, b), x), (m, s))| {
                    if !x.is_finite() {
                        return (0u64, 0u64);
                    }
                    if (x - m).abs() <= kappa * s {
                        *a += (pw * x) as f64;
                        *b += pw;
                        (0, 1)
                    } else {
                        (1, 1)
                    }
                })
                .reduce(|| (0, 0), |p, q| (p.0 + q.0, p.1 + q.1));
            rechazados += r;
            contados += c;
        }
        avisar(Progreso { fase: format!("Sumando{etiqueta} sin satélites (2.ª pasada)"), hecho: ((i + 1) * lote).min(n), total: n });
    }

    let mut img = Imagen::nueva(w, h, 3);
    img.d.par_iter_mut().enumerate().for_each(|(i, v)| {
        *v = if w3[i] > 0.0 { (s1[i] / w3[i] as f64) as f32 } else { media[i] };
    });
    drop(s1);
    drop(w3);
    // fondos de los tres colores a cero (solo desplazamiento)
    let fondo = img.medianas(8);
    img.d.par_chunks_mut(3).for_each(|p| {
        for k in 0..3 {
            p[k] -= fondo[k];
        }
    });
    Ok((img, sw, rechazados, contados))
    };

    // un filtro: se suma todo junto; varios: cada filtro aparte y luego se juntan en un color
    let mut grupos: Vec<String> = Vec::new();
    for f in &usar {
        let g = &sesiones[f.sesion].filtro;
        if !grupos.contains(g) {
            grupos.push(g.clone());
        }
    }
    let (mut img, sw, rechazados, contados, filtros) = if grupos.len() <= 1 {
        let (img, sw, r, c) = integrar(&usar, "")?;
        (img, sw, r, c, String::new())
    } else {
        let mut hechas: Vec<(String, Imagen)> = Vec::new();
        let mut cob: Vec<f32> = Vec::new();
        let (mut r, mut c) = (0u64, 0u64);
        for g in &grupos {
            let de: Vec<&Foto> = usar.iter().copied().filter(|f| &sesiones[f.sesion].filtro == g).collect();
            if de.len() < 2 {
                return Err(format!("Del filtro {} quedan menos de dos imágenes válidas.", nombre_de_filtro(g)));
            }
            let (im, swg, rg, cg) = integrar(&de, &format!(" {}", nombre_de_filtro(g)))?;
            let m = swg.iter().cloned().fold(0.0f32, f32::max).max(1e-9);
            if cob.is_empty() {
                cob = swg.iter().map(|v| v / m).collect();
            } else {
                cob.par_iter_mut().zip(swg.par_iter()).for_each(|(a, b)| *a = a.min(b / m));
            }
            r += rg;
            c += cg;
            hechas.push((g.clone(), im));
        }
        avisar(Progreso { fase: "Juntando los filtros".into(), hecho: 0, total: 1 });
        let (im, desc) = combinar(hechas, &op.paleta);
        (im, cob, r, c, desc)
    };
    let n = usar.len();
    // a 0..1
    let mut mu: Vec<f32> = img.d.iter().step_by(31).copied().filter(|v| v.is_finite()).collect();
    let negro = percentil(&mut mu, 0.05);
    let mut maxv = 0.0f32;
    for v in &img.d {
        if v.is_finite() && *v > maxv {
            maxv = *v;
        }
    }
    let escala = (maxv - negro).max(1.0);
    img.d.par_iter_mut().for_each(|v| *v = ((*v - negro) / escala).clamp(0.0, 1.0));

    let swmax = sw.iter().cloned().fold(0.0f32, f32::max).max(1e-9);
    let cobertura: Vec<f32> = sw.par_iter().map(|v| v / swmax).collect();

    let mut fw: Vec<f32> = usar.iter().map(|f| f.medida.fwhm).collect();
    let informe = Informe {
        objeto: objeto.clone(),
        total,
        usadas: n,
        referencia: fotos[iref].nombre.clone(),
        exposicion,
        minutos: usar.iter().map(|f| sesiones[f.sesion].exposicion).sum::<f32>() / 60.0,
        dark: nombre_dark,
        fwhm: mediana(&mut fw),
        rechazados_pct: 100.0 * rechazados as f32 / contados.max(1) as f32,
        segundos: t0.elapsed().as_secs_f32(),
        descartadas: fotos.iter().filter(|f| !f.valida).map(|f| (f.nombre.clone(), f.motivo.clone())).collect(),
        fichero: String::new(),
        sesiones: sesiones.len(),
        filtros,
    };
    Ok(Resultado { imagen: img, cobertura, informe })
}

/// Junta los apilados de filtros distintos (ya alineados entre sí) en una imagen en color.
/// De cada filtro se saca lo que deja pasar: el normal da rojo, verde y azul; el de doble banda, el hidrógeno (Hα,
/// en el rojo) y el oxígeno (OIII, en el verde y el azul); el de doble banda SII, el azufre en el rojo y el oxígeno. Cada canal se iguala de brillo y se reparte según la paleta.
fn combinar(grupos: Vec<(String, Imagen)>, paleta: &str) -> (Imagen, String) {
    let (w, h) = (grupos[0].1.w, grupos[0].1.h);
    let np = w * h;
    // r, g, b, ha, oiii, sii: suma y cuántos
    let mut can: Vec<(Vec<f32>, usize)> = (0..6).map(|_| (Vec::new(), 0)).collect();
    let mut sumar = |k: usize, v: Vec<f32>| {
        let c = &mut can[k];
        if c.1 == 0 {
            c.0 = v;
        } else {
            c.0.par_iter_mut().zip(v.par_iter()).for_each(|(a, b)| *a += b);
        }
        c.1 += 1;
    };
    let plano = |im: &Imagen, k: usize| -> Vec<f32> { im.d.par_chunks(3).map(|p| p[k]).collect() };
    let gb = |im: &Imagen| -> Vec<f32> { im.d.par_chunks(3).map(|p| 0.5 * (p[1] + p[2])).collect() };
    let mut nombres = Vec::new();
    for (t, im) in &grupos {
        nombres.push(nombre_de_filtro(t));
        match t.as_str() {
            "doble" => {
                sumar(3, plano(im, 0));
                sumar(4, gb(im));
            }
            "doble_s" => {
                sumar(5, plano(im, 0));
                sumar(4, gb(im));
            }
            "ha" => sumar(3, plano(im, 0)),
            "oiii" => sumar(4, gb(im)),
            "sii" => sumar(5, plano(im, 0)),
            _ => {
                sumar(0, plano(im, 0));
                sumar(1, plano(im, 1));
                sumar(2, plano(im, 2));
            }
        }
    }
    drop(grupos);
    // media de los que se repiten e igualados de brillo (lo brillante de la nebulosa a 1)
    let mut ch: Vec<Option<Vec<f32>>> = can
        .into_iter()
        .map(|(mut v, n)| {
            if n == 0 {
                return None;
            }
            let mut m: Vec<f32> = v.iter().step_by(13).copied().filter(|x| x.is_finite()).collect();
            let alto = percentil(&mut m, 0.995).max(1e-6) * n as f32;
            v.par_iter_mut().for_each(|x| *x /= alto);
            Some(v)
        })
        .collect();
    let rgb = ch[0].is_some();
    // lo que falta se saca de lo que hay
    if ch[3].is_none() {
        ch[3] = ch[0].clone();
    }
    if ch[4].is_none() {
        ch[4] = match (&ch[1], &ch[2]) {
            (Some(g), Some(b)) => Some(g.par_iter().zip(b.par_iter()).map(|(g, b)| 0.5 * (g + b)).collect()),
            _ => ch[3].clone(),
        };
    }
    if ch[3].is_none() {
        ch[3] = ch[4].clone();
    }
    let sii = ch[5].is_some();
    let ha = ch[3].take().unwrap();
    let o3 = ch[4].take().unwrap();
    let paleta = match paleta {
        "hoo" | "sho" => paleta,
        "natural" if rgb => "natural",
        _ if rgb => "natural",
        _ if sii => "sho",
        _ => "hoo",
    };
    let mut img = Imagen::nueva(w, h, 3);
    let d = &mut img.d;
    match paleta {
        "sho" => {
            let s2 = ch[5].take();
            d.par_chunks_mut(3).enumerate().for_each(|(i, p)| {
                p[0] = s2.as_ref().map(|s| s[i]).unwrap_or(ha[i]);
                p[1] = if sii { ha[i] } else { 0.5 * (ha[i] + o3[i]) };
                p[2] = o3[i];
            });
        }
        "natural" => {
            let (r, g, b) = (ch[0].take().unwrap(), ch[1].take().unwrap(), ch[2].take().unwrap());
            let s2 = ch[5].take(); // el azufre también es rojo
            d.par_chunks_mut(3).enumerate().for_each(|(i, p)| {
                p[0] = r[i].max(ha[i]).max(s2.as_ref().map(|s| s[i]).unwrap_or(0.0));
                p[1] = g[i].max(0.5 * o3[i]);
                p[2] = b[i].max(o3[i]);
            });
        }
        _ => {
            d.par_chunks_mut(3).enumerate().for_each(|(i, p)| {
                p[0] = ha[i];
                p[1] = o3[i];
                p[2] = o3[i];
            });
        }
    }
    let _ = np;
    nombres.dedup();
    let como = match paleta {
        "sho" => "paleta Hubble (SHO)",
        "natural" => "color natural reforzado",
        _ => "HOO",
    };
    (img, format!("{} → {}", nombres.join(" + "), como))
}

/// Recorta los bordes a los que llegan pocas fotos (el telescopio mueve un poco el encuadre).
pub fn recorte_automatico(cob: &[f32], w: usize, h: usize, minimo: f32) -> (usize, usize, usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (0usize, 0usize, w, h);
    let fila_mala = |y: usize, x0: usize, x1: usize| (x0..x1).step_by(4).any(|x| cob[y * w + x] < minimo);
    let col_mala = |x: usize, y0: usize, y1: usize| (y0..y1).step_by(4).any(|y| cob[y * w + x] < minimo);
    for _ in 0..(w + h) {
        let mut cambio = false;
        if y1 - y0 > 10 && fila_mala(y0, x0, x1) {
            y0 += 1;
            cambio = true;
        }
        if y1 - y0 > 10 && fila_mala(y1 - 1, x0, x1) {
            y1 -= 1;
            cambio = true;
        }
        if x1 - x0 > 10 && col_mala(x0, y0, y1) {
            x0 += 1;
            cambio = true;
        }
        if x1 - x0 > 10 && col_mala(x1 - 1, y0, y1) {
            x1 -= 1;
            cambio = true;
        }
        if !cambio {
            break;
        }
    }
    (x0, y0, x1 - x0, y1 - y0)
}
