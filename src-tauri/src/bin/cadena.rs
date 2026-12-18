//! cadena <apilado.fit> <salida_dir>: todos los pasos con los valores por defecto, guardando un JPG de cada uno.
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use astro_lib::{fits, ia, imagen::Imagen, procesar, starnet};

fn jpg(img: &Imagen, ruta: &Path) {
    let r = img.reducir(1400);
    let buf: Vec<u8> = r.d.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect();
    image::RgbImage::from_raw(r.w as u32, r.h as u32, buf).unwrap().save(ruta).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = Path::new(&a[2]);
    std::fs::create_dir_all(out).unwrap();
    let parar = AtomicBool::new(false);
    let av = |_h: usize, _t: usize| {};
    let (img, _) = fits::leer_imagen(Path::new(&a[1])).unwrap();
    let t = Instant::now();
    // recorte fijo del 4 % (sin cobertura)
    let (mx, my) = (img.w * 4 / 100, img.h * 4 / 100);
    let img = img.recortar(mx, my, img.w - 2 * mx, img.h - 2 * my);
    let ver = |i: &Imagen, n: &str| { let e = procesar::estadisticas(i); jpg(&procesar::vista_automatica(&i.reducir(1400), e), &out.join(n)); };
    ver(&img, "1_recorte.jpg");
    let (r, _) = ia::buscar(ia::Modelo::Fondo, None).unwrap();
    let (img, _) = ia::quitar_fondo(&img, &r, 0.0, false).unwrap();
    ver(&img, "2_fondo.jpg");
    let mut img = img;
    procesar::neutralizar_fondo(&mut img);
    let g = procesar::balance_por_estrellas(&img);
    eprintln!("ganancias de color {:?}", g);
    procesar::aplicar_color(&mut img, g, 0.5);
    ver(&img, "3_color.jpg");
    let skip_ia = a.get(3).map(|s| s == "rapido").unwrap_or(false);
    let img = if skip_ia { img } else {
        let (r, v) = ia::buscar(ia::Modelo::Ruido, None).unwrap();
        let t2 = Instant::now();
        let x = if std::env::var("SIN_RUIDO").is_ok() { img.clone() } else { ia::quitar_ruido(&img, &r, &v, 0.5, &parar, &av).unwrap() };
        eprintln!("ruido {:.0}s", t2.elapsed().as_secs_f32());
        x
    };
    ver(&img, "5_ruido.jpg");
    let est = procesar::estadisticas(&img);
    for (n, f) in [("6_estirar_auto.jpg", 0.0), ("6_estirar_color.jpg", 60.0)] {
        let e = procesar::Estirado { fuerza: f, fondo: 0.2, negro: 2.8, nucleo: 0.5 };
        jpg(&procesar::estirar(&img, &e, est), &out.join(n));
    }
    let e = procesar::Estirado { fuerza: 0.0, fondo: 0.2, negro: 2.8, nucleo: 0.5 };
    let st = procesar::estirar(&img, &e, est);
    let exe = starnet::buscar().unwrap();
    let (sin, capa) = starnet::quitar(&st, &exe, &out.join("tmp"), 256, &parar, &av).unwrap();
    jpg(&sin, &out.join("7_sin_estrellas.jpg"));
    let peq = procesar::juntar(&sin, &capa, 1.0, 0.8);
    jpg(&peq, &out.join("7_estrellas_pequenas.jpg"));
    let fin = procesar::ajustar(&peq, &procesar::Ajustes { negro: 0.0, brillo: 0.0, contraste: 0.1, saturacion: 1.3, verde: 0.3, curvas: Default::default() });
    jpg(&fin, &out.join("8_final.jpg"));
    eprintln!("total {:.0}s", t.elapsed().as_secs_f32());
}
