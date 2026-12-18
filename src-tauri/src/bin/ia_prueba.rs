//! ia_prueba <entrada.fit> <carpeta salida>: recorte central, fondo IA, ruido IA, nitidez IA.
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use astro_lib::{fits, ia};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (img, _) = fits::leer_imagen(Path::new(&a[1])).unwrap();
    let out = Path::new(&a[2]);
    let (w, h) = (1024, 1024);
    let rec = img.recortar(img.w / 2 - w / 2, img.h / 2 - h / 2, w, h);
    fits::escribir(&out.join("rec.fits"), &rec, &[]).unwrap();
    let parar = AtomicBool::new(false);
    let av = |h: usize, t: usize| if h == t { eprintln!("  {h}/{t}") };
    let t = Instant::now();
    let (r, v) = ia::buscar(ia::Modelo::Fondo, None).unwrap();
    let (f, _) = ia::quitar_fondo(&rec, &r, 0.0, false).unwrap();
    eprintln!("fondo {v} {:.1}s", t.elapsed().as_secs_f32());
    fits::escribir(&out.join("rec_fondo.fits"), &f, &[]).unwrap();
    let t = Instant::now();
    let (r, v) = ia::buscar(ia::Modelo::Ruido, None).unwrap();
    let n = ia::quitar_ruido(&rec, &r, &v, 0.5, &parar, &av).unwrap();
    eprintln!("ruido {v} {:.1}s", t.elapsed().as_secs_f32());
    fits::escribir(&out.join("rec_ruido.fits"), &n, &[]).unwrap();
    let t = Instant::now();
    let (r, v) = ia::buscar(ia::Modelo::NitidezObjeto, None).unwrap();
    let d = ia::nitidez(&rec, &r, &v, false, 0.5, 5.0, &parar, &av).unwrap();
    eprintln!("nitidez {v} {:.1}s", t.elapsed().as_secs_f32());
    fits::escribir(&out.join("rec_nitidez.fits"), &d, &[]).unwrap();
}
