pub mod alinear;
pub mod apilar;
pub mod calibrar;
pub mod estrellas;
pub mod fits;
pub mod ia;
pub mod imagen;
pub mod mcp;
pub mod procesar;
pub mod starnet;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use imagen::Imagen;

/// Pasos, en orden. El 0 es el apilado (o abrir un FIT ya apilado).
pub const PASOS: [&str; 10] = ["apilar", "recortar", "fondo", "color", "nitidez", "ruido", "estirar", "estrellas", "ajustes", "exportar"];
const LINEALES: usize = 6; // hasta «ruido» la imagen es lineal: se mira con un estirado automático
const LADO_VISTA: usize = 1600;

#[derive(Default)]
struct Sesion {
    origen: Option<Imagen>,
    cobertura: Option<Vec<f32>>,
    informe: Option<Value>,
    carpeta: Option<PathBuf>,
    nombre: String,
    fwhm: f32,
    /// resultado de cada paso (índice = paso)
    hechos: Vec<Option<Imagen>>,
    params: Vec<Value>,
    /// entrada reducida de cada paso, para las vistas previas rápidas
    reducidas: Vec<Option<(Imagen, usize)>>,
    /// mediana y desviación del cielo de la entrada completa de cada paso
    estad: Vec<Option<(f32, f32)>>,
    /// StarNet: (entrada que se usó, sin estrellas, estrellas)
    starnet: Option<(u64, Imagen, Imagen)>,
    color_auto: Option<[f32; 3]>,
}

impl Sesion {
    fn limpiar_desde(&mut self, paso: usize) {
        for i in paso..PASOS.len() {
            self.hechos[i] = None;
            self.reducidas[i] = None;
            self.estad[i] = None;
        }
        if paso <= 7 {
            self.starnet = None;
        }
        if paso <= 3 {
            self.color_auto = None;
        }
    }
    /// La imagen con la que trabaja un paso: la del último paso hecho antes que él.
    /// La imagen de este paso aún no está estirada: se mira con un estirado automático
    /// (también en los pasos de después del Estirado si este no se ha hecho).
    fn lineal(&self, paso: usize) -> bool {
        paso < LINEALES || (paso > LINEALES && self.hechos[LINEALES].is_none())
    }
    fn ultimo_antes(&self, hasta: usize) -> usize {
        (1..hasta).rev().find(|i| self.hechos[*i].is_some()).unwrap_or(0)
    }
    fn imagen_de(&self, i: usize) -> Option<&Imagen> {
        if i == 0 { self.origen.as_ref() } else { self.hechos[i].as_ref() }
    }
    /// Qué paso enseñar. modo: "actual" (lo que hay en este paso), "antes" (un paso atrás de lo que se ve)
    /// u "original" (el apilado). La vista previa de un paso cuenta como hecho.
    fn paso_visto(&self, paso: usize, modo: Option<&str>, previa: bool) -> usize {
        let hecho = self.hechos.get(paso).map_or(false, |x| x.is_some());
        match modo.unwrap_or("actual") {
            "original" => 0,
            "antes" => {
                let visto = if hecho || previa { paso } else { self.ultimo_antes(paso) };
                if visto == 0 { 0 } else { self.ultimo_antes(visto) }
            }
            _ => if hecho { paso } else { self.ultimo_antes(paso) },
        }
    }
    fn entrada(&self, paso: usize) -> Option<&Imagen> {
        (1..paso).rev().find_map(|i| self.hechos[i].as_ref()).or(self.origen.as_ref())
    }
}

struct Estado {
    s: Arc<Mutex<Sesion>>,
    parar: Arc<AtomicBool>,
}

#[derive(Serialize, Clone)]
struct Progreso {
    fase: String,
    hecho: usize,
    total: usize,
}

fn avisar(app: &AppHandle, fase: &str, hecho: usize, total: usize) {
    let _ = app.emit("progreso", Progreso { fase: fase.into(), hecho, total });
}

fn jpeg(img: &Imagen, calidad: u8) -> Result<String, String> {
    let buf: Vec<u8> = img.d.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, calidad);
    enc.encode(&buf, img.w as u32, img.h as u32, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    Ok(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(out)))
}

fn vista(img: &Imagen, lineal: bool, est: Option<(f32, f32)>) -> Result<Value, String> {
    let peq = img.reducir(LADO_VISTA);
    let peq = if lineal {
        let e = est.unwrap_or_else(|| procesar::estadisticas(img));
        procesar::vista_automatica(&peq, e)
    } else {
        peq
    };
    Ok(json!({ "imagen": jpeg(&peq, 90)?, "ancho": img.w, "alto": img.h }))
}

fn huella(img: &Imagen) -> u64 {
    let mut h: u64 = (img.w * 31 + img.h) as u64;
    for v in img.d.iter().step_by(997) {
        h = h.wrapping_mul(1_000_003) ^ v.to_bits() as u64;
    }
    h
}

fn num(v: &Value, k: &str, d: f32) -> f32 {
    v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).unwrap_or(d)
}
fn txt<'a>(v: &'a Value, k: &str, d: &'a str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or(d)
}
fn si(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(d)
}

fn recursos(app: &AppHandle) -> Option<PathBuf> {
    app.path().resource_dir().ok()
}

fn trabajo(app: &AppHandle) -> PathBuf {
    app.path().app_cache_dir().unwrap_or_else(|_| std::env::temp_dir()).join("trabajo")
}

// ------------------------------------------------------------------ órdenes
#[tauri::command]
fn estado(app: AppHandle, st: tauri::State<Estado>) -> Value {
    let s = st.s.lock().unwrap();
    let r = recursos(&app);
    let m = |x| ia::buscar(x, r.as_deref()).map(|(p, v)| json!({"ruta": p, "version": v}));
    let sn = starnet::buscar();
    json!({
        "pasos": PASOS,
        "hechos": s.hechos.iter().map(|h| h.is_some()).collect::<Vec<_>>(),
        "hay_origen": s.origen.is_some(),
        // StarNet2 ya pasado sobre la imagen que le llega ahora al paso Estrellas
        "starnet_listo": match (&s.starnet, s.entrada(PASOS.iter().position(|p| *p == "estrellas").unwrap())) {
            (Some((h, _, _)), Some(e)) => *h == huella(e),
            _ => false,
        },
        "informe": s.informe,
        "nombre": s.nombre,
        "params": s.params,
        "starnet": sn.as_ref().map(|p| json!({"ruta": p, "version": starnet::version(p)})),
        "modelos": {
            "fondo": m(ia::Modelo::Fondo),
            "ruido": m(ia::Modelo::Ruido),
            "nitidez_objeto": m(ia::Modelo::NitidezObjeto),
            "nitidez_estrellas": m(ia::Modelo::NitidezEstrellas),
        },
        "megas": {
            "fondo": ia::Modelo::Fondo.megas(),
            "ruido": ia::Modelo::Ruido.megas(),
            "nitidez_objeto": ia::Modelo::NitidezObjeto.megas(),
            "nitidez_estrellas": ia::Modelo::NitidezEstrellas.megas(),
        }
    })
}

#[tauri::command]
fn contar(carpeta: String) -> Result<Value, String> {
    let (luces, darks) = apilar::listar(Path::new(&carpeta))?;
    let mut objeto = String::new();
    let mut exp = 0.0;
    let mut filtro = String::new();
    if let Some(p) = luces.first() {
        if let Ok((cab, _, _)) = fits::leer_cabecera(p) {
            objeto = cab.get("OBJECT").cloned().unwrap_or_default();
            exp = cab.get("EXPTIME").or(cab.get("EXPOSURE")).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            filtro = cab.get("FILTER").cloned().unwrap_or_default();
        }
    }
    let apilados: Vec<String> = std::fs::read_dir(&carpeta)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n.to_lowercase().starts_with("apilado") && (n.ends_with(".fit") || n.ends_with(".fits")))
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "fotos": luces.len(), "darks": darks.len(), "objeto": objeto, "exposicion": exp, "minutos": exp * luces.len() as f64 / 60.0, "apilados": apilados,
        "filtro": filtro, "tipo": apilar::tipo_de_filtro(&filtro) }))
}

/// El idioma elegido al instalar (el instalador de Windows lo deja en idioma.txt junto al programa).
#[tauri::command]
fn idioma_instalado() -> Option<String> {
    let f = std::env::current_exe().ok()?.parent()?.join("idioma.txt");
    let id: u32 = std::fs::read_to_string(f).ok()?.trim().parse().ok()?;
    Some(
        match id & 0x3ff {
            0x0a => "es",
            0x09 => "en",
            0x0c => "fr",
            0x10 => "it",
            0x07 => "de",
            _ => return None,
        }
        .into(),
    )
}

/// Lo que hay en la carpeta elegida, ya organizado: grupos de imágenes sueltas (noche, filtro) con su dark.
#[tauri::command]
async fn explorar(carpeta: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (grupos, apilados) = apilar::explorar(Path::new(&carpeta))?;
        let g: Vec<Value> = grupos
            .iter()
            .map(|g| {
                json!({
                    "clave": g.clave(), "sitio": g.sitio, "fotos": g.luces.len(), "exposicion": g.exposicion, "minutos": g.exposicion * g.luces.len() as f64 / 60.0,
                    "filtro": g.filtro, "tipo": apilar::tipo_de_filtro(&g.filtro), "objeto": g.objeto, "fecha": g.fecha,
                    "darks": g.darks.len(), "master": g.darks.iter().any(|d| d.file_name().unwrap().to_string_lossy().to_lowercase().starts_with("masterdark")),
                    "sitio_dark": g.sitio_dark,
                })
            })
            .collect();
        Ok(json!({ "grupos": g, "apilados": apilados }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn contar_darks(carpeta: String) -> Result<Value, String> {
    let v = apilar::listar_darks(Path::new(&carpeta))?;
    let master = v.iter().any(|p| p.file_name().unwrap().to_string_lossy().to_lowercase().starts_with("masterdark"));
    Ok(json!({ "darks": v.len(), "master": master }))
}

fn nuevo_origen(s: &mut Sesion, img: Imagen, cob: Option<Vec<f32>>, informe: Value, carpeta: Option<PathBuf>, nombre: String, fwhm: f32) {
    s.origen = Some(img);
    s.cobertura = cob;
    s.informe = Some(informe);
    s.carpeta = carpeta;
    s.nombre = nombre;
    s.fwhm = fwhm;
    s.limpiar_desde(1);
}

#[tauri::command]
async fn apilar(app: AppHandle, st: tauri::State<'_, Estado>, carpetas: Option<Vec<String>>, raiz: Option<String>, objeto: Option<String>, fuera: Option<Vec<String>>, filtro_grupo: Option<std::collections::HashMap<String, String>>, darks: Option<String>, exigencia: String, filtros: Option<Vec<String>>, paleta: Option<String>) -> Result<Value, String> {
    let s = st.s.clone();
    let parar = st.parar.clone();
    parar.store(false, Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || {
        let carpetas = carpetas.unwrap_or_default();
        let carpeta = raiz.clone().filter(|r| !r.trim().is_empty()).or(carpetas.first().cloned()).unwrap_or_default();
        let op = apilar::Opciones { carpetas, raiz, objeto, fuera: fuera.unwrap_or_default(), filtro_grupo: filtro_grupo.unwrap_or_default(), darks, exigencia, kappa: 3.0, filtros: filtros.unwrap_or_default(), paleta: paleta.unwrap_or_default() };
        let a2 = app.clone();
        let r = apilar::apilar(&op, &move |p| avisar(&a2, &p.fase, p.hecho, p.total), &parar)?;
        let mut inf = r.informe;
        let nombre = format!(
            "apilado_{}_{}x{}s.fit",
            if inf.objeto.is_empty() { "objeto".into() } else { inf.objeto.replace(' ', "") },
            inf.usadas,
            inf.exposicion.round()
        );
        let ruta = Path::new(&carpeta).join(&nombre);
        avisar(&app, "Guardando el apilado", 0, 1);
        fits::escribir(
            &ruta,
            &r.imagen,
            &[
                ("OBJECT", fits::Valor::Txt(inf.objeto.clone())),
                ("NCOMBINE", fits::Valor::Ent(inf.usadas as i64)),
                ("EXPTIME", fits::Valor::Num(inf.exposicion as f64)),
                ("LIVETIME", fits::Valor::Num((inf.minutos * 60.0) as f64)),
                ("CREATOR", fits::Valor::Txt("Astro".into())),
            ],
        )?;
        inf.fichero = ruta.display().to_string();
        let informe = serde_json::to_value(&inf).map_err(|e| e.to_string())?;
        let v = vista(&r.imagen, true, None)?;
        let mut ss = s.lock().unwrap();
        let obj = inf.objeto.clone();
        nuevo_origen(&mut ss, r.imagen, Some(r.cobertura), informe.clone(), Some(PathBuf::from(&carpeta)), obj, inf.fwhm);
        avisar(&app, "", 1, 1);
        Ok(json!({ "vista": v, "informe": informe }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn abrir(st: tauri::State<'_, Estado>, ruta: String) -> Result<Value, String> {
    let s = st.s.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let p = PathBuf::from(&ruta);
        let (img, cab) = fits::leer_imagen(&p)?;
        let objeto = cab.get("OBJECT").cloned().unwrap_or_default();
        let n = cab.get("NCOMBINE").or(cab.get("STACKCNT")).cloned().unwrap_or_default();
        let informe = json!({ "objeto": objeto, "fichero": ruta, "usadas": n, "abierto": true });
        let v = vista(&img, true, None)?;
        let mut ss = s.lock().unwrap();
        nuevo_origen(&mut ss, img, None, informe.clone(), p.parent().map(|x| x.to_path_buf()), objeto, 4.0);
        Ok(json!({ "vista": v, "informe": informe }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ejecuta un paso sobre una imagen. `previa` = sobre la versión reducida (sin IA ni StarNet).
fn hacer_paso(app: &AppHandle, s: &mut Sesion, paso: usize, p: &Value, entrada: &Imagen, est: (f32, f32), escala: f32, previa: bool, parar: &AtomicBool) -> Result<Imagen, String> {
    let av = |fase: &'static str| {
        let a = app.clone();
        move |h: usize, t: usize| avisar(&a, fase, h, t)
    };
    let r = recursos(app);
    Ok(match PASOS[paso] {
        "recortar" => {
            let margen = num(p, "margen", 0.0) / 100.0;
            let (mut x0, mut y0, mut w, mut h) = (0, 0, entrada.w, entrada.h);
            if si(p, "auto", true) && !previa {
                if let Some(c) = &s.cobertura {
                    if c.len() == entrada.w * entrada.h {
                        (x0, y0, w, h) = apilar::recorte_automatico(c, entrada.w, entrada.h, 0.9);
                    }
                }
            }
            let (mx, my) = ((w as f32 * margen) as usize, (h as f32 * margen) as usize);
            entrada.recortar(x0 + mx, y0 + my, w - 2 * mx, h - 2 * my)
        }
        "fondo" => match txt(p, "metodo", "ia") {
            "no" => entrada.clone(),
            "ia" if !previa => {
                let (ruta, _) = ia::buscar(ia::Modelo::Fondo, r.as_deref()).ok_or("Falta la IA de quitar degradados: descárgala con el botón de este paso.")?;
                avisar(app, "Quitando degradados con IA", 0, 1);
                ia::quitar_fondo(entrada, &ruta, num(p, "suavizado", 0.0), si(p, "dividir", false))?.0
            }
            _ => {
                let fondo = procesar::modelo_fondo(entrada, num(p, "grado", 2.0) as usize, (64.0 / escala).max(8.0) as usize);
                ia::corregir_fondo(entrada, &fondo, si(p, "dividir", false))
            }
        },
        "color" => {
            let mut img = entrada.clone();
            procesar::neutralizar_fondo(&mut img);
            let g = if si(p, "auto", true) {
                match s.color_auto {
                    Some(g) => g,
                    None => {
                        let g = procesar::balance_por_estrellas(&img);
                        if !previa {
                            s.color_auto = Some(g);
                        }
                        g
                    }
                }
            } else {
                [1.0, 1.0, 1.0]
            };
            // temperatura: − más azul, + más cálido; tinte: − más verde, + más magenta
            let (tp, ti) = (num(p, "temperatura", 0.0), num(p, "tinte", 0.0));
            let g = [g[0] * (0.45 * tp).exp(), g[1] * (-0.35 * ti).exp(), g[2] * (-0.45 * tp).exp()];
            procesar::aplicar_color(&mut img, g, num(p, "verde", 0.0));
            img
        }
        "nitidez" => {
            let metodo = txt(p, "metodo", "no").to_string();
            if metodo == "no" || previa {
                entrada.clone()
            } else {
                let fwhm = num(p, "fwhm", s.fwhm.max(2.0));
                let fuerza = num(p, "fuerza", 0.5);
                let mut img = entrada.clone();
                if metodo == "estrellas" || metodo == "ambos" {
                    let (ruta, v) = ia::buscar(ia::Modelo::NitidezEstrellas, r.as_deref()).ok_or("Falta la IA de nitidez de estrellas: descárgala con el botón de este paso.")?;
                    img = ia::nitidez(&img, &ruta, &v, true, fuerza, fwhm, parar, &av("Afinando estrellas con IA"))?;
                }
                if metodo == "objeto" || metodo == "ambos" {
                    let (ruta, v) = ia::buscar(ia::Modelo::NitidezObjeto, r.as_deref()).ok_or("Falta la IA de nitidez: descárgala con el botón de este paso.")?;
                    img = ia::nitidez(&img, &ruta, &v, false, fuerza, fwhm, parar, &av("Dando nitidez con IA"))?;
                }
                img
            }
        }
        "ruido" => {
            if !si(p, "activo", true) || previa {
                entrada.clone()
            } else {
                let (ruta, v) = ia::buscar(ia::Modelo::Ruido, r.as_deref()).ok_or("Falta la IA de quitar ruido: descárgala con el botón de este paso.")?;
                ia::quitar_ruido(entrada, &ruta, &v, num(p, "fuerza", 0.5), parar, &av("Quitando ruido con IA"))?
            }
        }
        "estirar" => {
            let e = procesar::Estirado { fuerza: num(p, "fuerza", 0.0), fondo: num(p, "fondo", 0.2), negro: num(p, "negro", 2.8), nucleo: num(p, "nucleo", 0.5) };
            procesar::estirar(entrada, &e, est)
        }
        "estrellas" => {
            let modo = txt(p, "modo", "igual").to_string();
            if modo == "igual" {
                entrada.clone()
            } else {
                let (sin, capa) = if previa {
                    match &s.starnet {
                        Some((_, a, b)) => (a.reducir(LADO_VISTA), b.reducir(LADO_VISTA)),
                        None => return Ok(entrada.clone()),
                    }
                } else {
                    let h = huella(entrada);
                    if s.starnet.as_ref().map(|x| x.0) != Some(h) {
                        let exe = starnet::buscar().ok_or("StarNet2 no está instalado: pulsa «Instalar StarNet2».")?;
                        avisar(app, "Quitando estrellas con StarNet2", 0, 1);
                        let (a, b) = starnet::quitar(entrada, &exe, &trabajo(app), num(p, "paso", 256.0) as u32, parar, &av("Quitando estrellas con StarNet2"))?;
                        s.starnet = Some((h, a, b));
                    }
                    let (_, a, b) = s.starnet.as_ref().unwrap();
                    (a.clone(), b.clone())
                };
                if modo == "quitar" {
                    sin
                } else {
                    procesar::juntar(&sin, &capa, num(p, "tamano", 1.0) / escala, num(p, "intensidad", 0.8))
                }
            }
        }
        "ajustes" => {
            let a = procesar::Ajustes {
                negro: num(p, "negro", 0.0),
                brillo: num(p, "brillo", 0.0),
                contraste: num(p, "contraste", 0.0),
                saturacion: num(p, "saturacion", 1.2),
                verde: 0.0, // el tono verde se quita en el paso Color
                curvas: ["rgb", "r", "g", "b"].map(|k| {
                    p.get("curvas")
                        .and_then(|c| c.get(k))
                        .and_then(|v| v.as_array())
                        .map(|v| {
                            v.iter()
                                .filter_map(|q| Some((q.get(0)?.as_f64()? as f32, q.get(1)?.as_f64()? as f32)))
                                .collect()
                        })
                        .unwrap_or_default()
                }),
            };
            procesar::ajustar(entrada, &a)
        }
        _ => entrada.clone(),
    })
}

/// Los pasos de después del Estirado parten de él con lo que marcan sus mandos ahora: si se lo han saltado, o si sus
/// mandos se han movido desde que se hizo, se (re)hace solo y lo de después se vuelve a calcular. true si se ha hecho.
fn estirado_al_dia(app: &AppHandle, ss: &mut Sesion, paso: usize, params: Option<&Value>, parar: &AtomicBool) -> Result<bool, String> {
    if paso <= LINEALES {
        return Ok(false);
    }
    let p = params.cloned().unwrap_or_else(|| if ss.params[LINEALES].is_null() { json!({}) } else { ss.params[LINEALES].clone() });
    if ss.hechos[LINEALES].is_some() && ss.params[LINEALES] == p {
        return Ok(false);
    }
    let entrada = ss.entrada(LINEALES).cloned().ok_or("Primero apila o abre una imagen.")?;
    let est = procesar::estadisticas(&entrada);
    ss.limpiar_desde(LINEALES);
    ss.estad[LINEALES] = Some(est);
    let res = hacer_paso(app, ss, LINEALES, &p, &entrada, est, 1.0, false, parar)?;
    ss.params[LINEALES] = p;
    ss.hechos[LINEALES] = Some(res);
    Ok(true)
}

#[tauri::command]
async fn aplicar(app: AppHandle, st: tauri::State<'_, Estado>, paso: usize, params: Value, estirado: Option<Value>) -> Result<Value, String> {
    let s = st.s.clone();
    let parar = st.parar.clone();
    parar.store(false, Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || {
        let mut ss = s.lock().unwrap();
        let reestirado = estirado_al_dia(&app, &mut ss, paso, estirado.as_ref(), &parar)?;
        let entrada = ss.entrada(paso).cloned().ok_or("Primero apila o abre una imagen.")?;
        let est = match ss.estad[paso] {
            Some(e) => e,
            None => {
                let e = procesar::estadisticas(&entrada);
                ss.estad[paso] = Some(e);
                e
            }
        };
        ss.params[paso] = params.clone();
        let res = hacer_paso(&app, &mut ss, paso, &params, &entrada, est, 1.0, false, &parar)?;
        ss.limpiar_desde(paso + 1);
        let lineal = ss.lineal(paso);
        let mut v = vista(&res, lineal, if lineal { Some(procesar::estadisticas(&res)) } else { None })?;
        v["reestirado"] = json!(reestirado);
        ss.hechos[paso] = Some(res);
        avisar(&app, "", 1, 1);
        Ok(v)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn previa(app: AppHandle, st: tauri::State<'_, Estado>, paso: usize, params: Value, estirado: Option<Value>) -> Result<Value, String> {
    let s = st.s.clone();
    let parar = st.parar.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut ss = s.lock().unwrap();
        let reestirado = estirado_al_dia(&app, &mut ss, paso, estirado.as_ref(), &parar)?;
        let entrada = ss.entrada(paso).cloned().ok_or("Primero apila o abre una imagen.")?;
        if ss.estad[paso].is_none() {
            ss.estad[paso] = Some(procesar::estadisticas(&entrada));
        }
        if ss.reducidas[paso].is_none() {
            let r = entrada.reducir(LADO_VISTA);
            let f = entrada.w / r.w.max(1);
            ss.reducidas[paso] = Some((r, f));
        }
        let (red, f) = ss.reducidas[paso].clone().unwrap();
        let est = ss.estad[paso].unwrap();
        let res = hacer_paso(&app, &mut ss, paso, &params, &red, est, f as f32, true, &parar)?;
        let out = if ss.lineal(paso) { procesar::vista_automatica(&res, procesar::estadisticas(&res)) } else { res };
        Ok(json!({ "imagen": jpeg(&out, 88)?, "ancho": entrada.w, "alto": entrada.h, "reestirado": reestirado }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Lo que se ve al llegar a un paso: su resultado, o si no está hecho, su entrada.
#[tauri::command]
async fn ver(st: tauri::State<'_, Estado>, paso: usize, modo: Option<String>, previa: Option<bool>) -> Result<Value, String> {
    // modo: "actual" (lo que hay en este paso), "antes" (un paso atrás de lo que se ve) u "original" (el apilado)
    let s = st.s.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let ss = s.lock().unwrap();
        let p = ss.paso_visto(paso, modo.as_deref(), previa.unwrap_or(false));
        let img = ss.imagen_de(p).ok_or("Sin imagen")?;
        vista(img, ss.lineal(p), None)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Trozo a tamaño real (1:1) del paso, para mirar de cerca.
#[tauri::command]
async fn detalle(st: tauri::State<'_, Estado>, paso: usize, x: usize, y: usize, w: usize, h: usize, modo: Option<String>, previa: Option<bool>) -> Result<Value, String> {
    let s = st.s.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let ss = s.lock().unwrap();
        // el mismo trozo, también de «Antes» y «Original», para comparar a tamaño real
        let p = ss.paso_visto(paso, modo.as_deref(), previa.unwrap_or(false));
        let img = ss.imagen_de(p).ok_or("Sin imagen")?;
        let w = w.min(img.w);
        let h = h.min(img.h);
        let x = x.min(img.w - w);
        let y = y.min(img.h - h);
        let mut t = img.recortar(x, y, w, h);
        if ss.lineal(p) {
            t = procesar::vista_automatica(&t, procesar::estadisticas(img));
        }
        Ok(json!({ "imagen": jpeg(&t, 92)?, "x": x, "y": y }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn parar(st: tauri::State<Estado>) {
    st.parar.store(true, Ordering::Relaxed);
}

fn guardar_rgb(img: &Imagen, ruta: &Path, bits16: bool) -> Result<(), String> {
    if bits16 {
        let buf: Vec<u16> = img.d.iter().map(|v| (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16).collect();
        let b = image::ImageBuffer::<image::Rgb<u16>, _>::from_raw(img.w as u32, img.h as u32, buf).ok_or("imagen vacía")?;
        b.save(ruta).map_err(|e| e.to_string())
    } else {
        let buf: Vec<u8> = img.d.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect();
        let b = image::ImageBuffer::<image::Rgb<u8>, _>::from_raw(img.w as u32, img.h as u32, buf).ok_or("imagen vacía")?;
        if ruta.extension().map_or(false, |e| e == "jpg") {
            let f = std::fs::File::create(ruta).map_err(|e| e.to_string())?;
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 95);
            enc.encode_image(&b).map_err(|e| e.to_string())
        } else {
            b.save(ruta).map_err(|e| e.to_string())
        }
    }
}

#[tauri::command]
async fn exportar(st: tauri::State<'_, Estado>, carpeta: String, nombre: String, formatos: Vec<String>, capas: bool) -> Result<Vec<String>, String> {
    let s = st.s.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let ss = s.lock().unwrap();
        let img = ss.entrada(PASOS.len() - 1).ok_or("No hay imagen que guardar.")?;
        let base = Path::new(&carpeta);
        std::fs::create_dir_all(base).map_err(|e| e.to_string())?;
        let limpio: String = nombre.chars().map(|c| if c.is_alphanumeric() || "-_ .".contains(c) { c } else { '_' }).collect();
        let mut hechos = Vec::new();
        let mut uno = |img: &Imagen, sufijo: &str| -> Result<(), String> {
            for f in &formatos {
                let ruta = base.join(format!("{limpio}{sufijo}.{f}"));
                match f.as_str() {
                    "fit" => fits::escribir(&ruta, img, &[("OBJECT", fits::Valor::Txt(ss.nombre.clone())), ("CREATOR", fits::Valor::Txt("Astro".into()))])?,
                    "tif" => guardar_rgb(img, &ruta, true)?,
                    _ => guardar_rgb(img, &ruta, false)?,
                }
                hechos.push(ruta.display().to_string());
            }
            Ok(())
        };
        uno(img, "")?;
        if capas {
            if let Some((_, sin, est)) = &ss.starnet {
                uno(sin, "_sin_estrellas")?;
                uno(est, "_estrellas")?;
            }
        }
        Ok(hechos)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn instalar_starnet(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = app.path().download_dir().unwrap_or_else(|_| std::env::temp_dir());
        let a = app.clone();
        starnet::instalar(&d, &move |h, t| avisar(&a, "Descargando StarNet2 de su web oficial", h / 1_000_000, (t / 1_000_000).max(1)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn descargar_ia(app: AppHandle, st: tauri::State<'_, Estado>, modelo: String) -> Result<(), String> {
    let m = ia::Modelo::de_nombre(&modelo).ok_or("Modelo desconocido.")?;
    let parar = st.parar.clone();
    parar.store(false, Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || {
        let a = app.clone();
        ia::descargar(m, &parar, &move |h, t| avisar(&a, "Descargando la IA de GraXpert", h / 1_000_000, (t / 1_000_000).max(1)))?;
        avisar(&app, "", 1, 1);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn mostrar_carpeta(ruta: String) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(&ruta).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&ruta).spawn();
}

fn sesion_nueva() -> Sesion {
    let mut ses = Sesion::default();
    ses.hechos = vec![None; PASOS.len()];
    ses.reducidas = vec![None; PASOS.len()];
    ses.estad = vec![None; PASOS.len()];
    ses.params = vec![Value::Null; PASOS.len()];
    ses
}

/// Empezar de nuevo: se olvida la imagen y todos los pasos hechos.
#[tauri::command]
fn reiniciar(st: tauri::State<Estado>) {
    *st.s.lock().unwrap() = sesion_nueva();
}

pub fn run() {
    let ses = sesion_nueva();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Ok(d) = app.path().app_data_dir() {
                ia::fijar_carpeta(d.join("modelos"));
            }
            mcp::abrir_puerta(app.handle().clone());
            Ok(())
        })
        .manage(Estado { s: Arc::new(Mutex::new(ses)), parar: Arc::new(AtomicBool::new(false)) })
        .manage(mcp::Puerta::default())
        .invoke_handler(tauri::generate_handler![estado, idioma_instalado, contar, explorar, contar_darks, apilar, abrir, aplicar, previa, ver, detalle, parar, exportar, instalar_starnet, descargar_ia, reiniciar, mostrar_carpeta, mcp::mcp_respuesta, mcp::mcp_lista])
        .run(tauri::generate_context!())
        .expect("error al arrancar");
}
