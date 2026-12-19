//! Prueba del apilado desde la línea de órdenes: prueba <carpeta> <salida.fit> [exigencia]
use std::sync::atomic::AtomicBool;
use astro_lib::{apilar, fits};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if std::env::var("EXPLORAR").is_ok() {
        let (g, ap) = apilar::explorar(std::path::Path::new(&a[1])).unwrap();
        for g in g { eprintln!("[{}] {} imágenes · filtro «{}» · {} s · {} · darks {} {:?}", g.sitio, g.luces.len(), g.filtro, g.exposicion, g.fecha, g.darks.len(), g.sitio_dark); }
        eprintln!("apilados {:?}", ap);
        return;
    }
    let op = apilar::Opciones { raiz: std::env::var("RAIZ").ok(), objeto: std::env::var("OBJETO").ok(), fuera: Vec::new(), filtro_grupo: Default::default(), carpetas: a[1].split(';').map(String::from).collect(), filtros: std::env::var("FILTROS").map(|s| s.split(';').map(String::from).collect()).unwrap_or_default(),
        paleta: std::env::var("PALETA").unwrap_or_default(),
        darks: std::env::var("DARKS").ok(), exigencia: a.get(3).cloned().unwrap_or("normal".into()), kappa: 3.0 };
    let parar = AtomicBool::new(false);
    let ultimo = std::sync::Mutex::new(String::new());
    let r = apilar::apilar(&op, &|p: apilar::Progreso| {
        let s = format!("{} {}/{}", p.fase, p.hecho, p.total);
        let mut u = ultimo.lock().unwrap();
        if p.hecho % 50 == 0 || p.hecho == p.total || p.fase != u.split(' ').next().unwrap_or("") { eprintln!("{s}"); }
        *u = s;
    }, &parar).unwrap();
    let i = &r.informe;
    eprintln!("usadas {} de {} | ref {} | fwhm {:.2} | rechazo {:.2}% | {:.0} s | dark {}", i.usadas, i.total, i.referencia, i.fwhm, i.rechazados_pct, i.segundos, i.dark);
    eprintln!("filtros: {:?}", i.filtros);
    for (n, m) in i.descartadas.iter().take(8) { eprintln!("  descartada {n}: {m}"); }
    let (x0, y0, w, h) = apilar::recorte_automatico(&r.cobertura, r.imagen.w, r.imagen.h, 0.9);
    eprintln!("recorte {x0},{y0} {w}x{h}");
    fits::escribir(std::path::Path::new(&a[2]), &r.imagen, &[("OBJECT", fits::Valor::Txt(i.objeto.clone())), ("NCOMBINE", fits::Valor::Ent(i.usadas as i64))]).unwrap();
}
