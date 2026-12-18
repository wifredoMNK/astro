//! StarNet2 (quitar estrellas). Es gratis pero con «todos los derechos reservados»: no se puede
//! meter en el instalador. Se instala aparte desde su web oficial (con su propio instalador y su
//! licencia) y este programa lo encuentra y lo usa solo.
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::fits;
use crate::imagen::Imagen;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const SIN_VENTANA: u32 = 0x0800_0000;

fn orden(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    if let Some(d) = exe.parent() {
        c.current_dir(d);
    }
    #[cfg(windows)]
    c.creation_flags(SIN_VENTANA);
    c
}

/// Dónde está starnet2, si está instalado.
pub fn buscar() -> Option<PathBuf> {
    let nombre = if cfg!(windows) { "starnet2.exe" } else { "starnet2" };
    let mut cands: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for v in ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"] {
            if let Ok(p) = std::env::var(v) {
                cands.push(PathBuf::from(&p).join("StarNet2").join("bin").join(nombre));
                cands.push(PathBuf::from(&p).join("Programs").join("StarNet2").join("bin").join(nombre));
            }
        }
    } else {
        for d in ["/usr/local/bin", "/opt/homebrew/bin", "/Applications/StarNet2/bin", "/Applications/StarNet2.app/Contents/MacOS", "/usr/bin"] {
            cands.push(PathBuf::from(d).join(nombre));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            cands.push(d.join(nombre));
        }
    }
    cands.into_iter().find(|p| p.is_file())
}

pub fn version(exe: &Path) -> Option<String> {
    let out = orden(exe).arg("--version").output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    s.split_whitespace().find(|t| t.chars().next().map_or(false, |c| c.is_ascii_digit()) && t.contains('.')).map(|t| t.to_string())
}

/// Quita las estrellas. Devuelve (sin estrellas, capa de estrellas). La imagen debe estar estirada.
pub fn quitar(img: &Imagen, exe: &Path, trabajo: &Path, paso: u32, parar: &AtomicBool, avance: &(dyn Fn(usize, usize) + Sync)) -> Result<(Imagen, Imagen), String> {
    std::fs::create_dir_all(trabajo).map_err(|e| e.to_string())?;
    let trabajo = &std::path::absolute(trabajo).map_err(|e| e.to_string())?;
    let ent = trabajo.join("starnet_entrada.fit");
    let sal = trabajo.join("starnet_sin.fit");
    let capa = trabajo.join("starnet_estrellas.fit");
    for p in [&sal, &capa] {
        let _ = std::fs::remove_file(p);
    }
    fits::escribir(&ent, img, &[])?;
    let mut hijo = orden(exe)
        .arg("-i")
        .arg(&ent)
        .arg("-o")
        .arg(&sal)
        .arg("-n")
        .arg(&capa)
        .arg("-s")
        .arg(paso.to_string())
        .arg("--machine-progress")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("No se pudo arrancar StarNet2: {e}"))?;
    let mut texto = String::new();
    // las líneas de StarNet2 se leen aparte, para que «Parar» haga caso al momento aunque no escriba nada
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    if let Some(so) = hijo.stdout.take() {
        std::thread::spawn(move || {
            for l in BufReader::new(so).lines().map_while(Result::ok) {
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
    }
    loop {
        if parar.load(Ordering::Relaxed) {
            let _ = hijo.kill();
            let _ = hijo.wait();
            return Err("Parado.".into());
        }
        let l = match rx.recv_timeout(std::time::Duration::from_millis(150)) {
            Ok(l) => l,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        {
            if l.starts_with('{') {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) {
                    let c = v["current"].as_u64().unwrap_or(0) as usize;
                    let t = v["total"].as_u64().unwrap_or(1) as usize;
                    avance(c, t.max(1));
                }
            } else {
                texto.push_str(&l);
                texto.push('\n');
            }
        }
    }
    let mut err = String::new();
    if let Some(mut se) = hijo.stderr.take() {
        let _ = se.read_to_string(&mut err);
    }
    let fin = hijo.wait().map_err(|e| e.to_string())?;
    if !fin.success() || !sal.exists() {
        return Err(format!("StarNet2 no terminó bien.\n{}{}", texto, err.lines().last().unwrap_or("")));
    }
    let (sin, _) = fits::leer_imagen(&sal)?;
    let estrellas = if capa.exists() { fits::leer_imagen(&capa)?.0 } else { crate::procesar::capa_estrellas(img, &sin) };
    let _ = std::fs::remove_file(&ent);
    Ok((sin, estrellas))
}

/// Paquete oficial para este sistema según la lista de versiones de starnetastro.com.
fn plataforma() -> &'static str {
    if cfg!(windows) {
        "windows-x64" // no hay versión para ARM: funciona con la emulación de Windows
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "macos-arm64"
    } else if cfg!(target_os = "macos") {
        "macos-x64"
    } else {
        "linux-x64"
    }
}

/// Descarga el instalador oficial de StarNet2 y lo abre para que se instale con su licencia.
pub fn instalar(descargas: &Path, avance: &(dyn Fn(usize, usize) + Sync)) -> Result<String, String> {
    let cliente = reqwest::blocking::Client::builder()
        .user_agent("Astro (apilado de imágenes de telescopio)")
        .timeout(std::time::Duration::from_secs(3600))
        .build()
        .map_err(|e| e.to_string())?;
    let lista: serde_json::Value = cliente
        .get("https://starnetastro.com/cli-tools/latest.json")
        .send()
        .and_then(|r| r.text())
        .map_err(|e| format!("No se pudo consultar la web de StarNet2: {e}"))
        .and_then(|t| serde_json::from_str(&t).map_err(|e| format!("Respuesta rara de la web de StarNet2: {e}")))?;
    let pq = &lista["tools"]["starnet2"]["latest"][plataforma()]["packages"]["installer"];
    let url = pq["url"].as_str().ok_or("La web de StarNet2 no ofrece instalador para este sistema.")?;
    let nombre = pq["file_name"].as_str().unwrap_or("StarNet2_setup");
    let huella = pq["sha256"].as_str().unwrap_or("").to_lowercase();
    let total = pq["size_bytes"].as_u64().unwrap_or(0) as usize;
    std::fs::create_dir_all(descargas).map_err(|e| e.to_string())?;
    let destino = descargas.join(nombre);
    let mut r = cliente.get(url).send().map_err(|e| format!("Descarga fallida: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("Descarga fallida: {}", r.status()));
    }
    let mut f = std::fs::File::create(&destino).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut hecho = 0usize;
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("Descarga cortada: {e}"))?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        h.update(&buf[..n]);
        hecho += n;
        avance(hecho, total.max(hecho));
    }
    drop(f);
    let suma: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if !huella.is_empty() && suma != huella {
        let _ = std::fs::remove_file(&destino);
        return Err("El fichero descargado no coincide con el oficial; no se instala.".into());
    }
    #[cfg(windows)]
    Command::new(&destino).spawn().map_err(|e| format!("No se pudo abrir el instalador: {e}"))?;
    #[cfg(target_os = "macos")]
    Command::new("open").arg(&destino).spawn().map_err(|e| format!("No se pudo abrir el instalador: {e}"))?;
    Ok(destino.display().to_string())
}
