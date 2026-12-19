//! Conexión para una IA (MCP): Claude u otra maneja Astro como lo haría el usuario.
//!
//! Dos piezas:
//! - **La puerta**, dentro de Astro abierto: escucha solo en este equipo (127.0.0.1) y pasa cada orden a la
//!   pantalla, que la hace con sus propios botones y mandos (así el usuario ve lo que hace la IA).
//! - **El enlace** (`astro --mcp`), que arranca la aplicación de la IA: habla MCP por la entrada y salida
//!   estándar y lleva cada orden a la puerta. Si Astro no está abierto, lo abre.

use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

const PUERTO: u16 = 47811;

/// El puerto de la puerta (ASTRO_PUERTO lo cambia, para tener dos Astro abiertos a la vez).
fn puerto() -> u16 {
    std::env::var("ASTRO_PUERTO").ok().and_then(|p| p.parse().ok()).unwrap_or(PUERTO)
}

// ------------------------------------------------------------------ la puerta (dentro de Astro)
#[derive(Default)]
pub struct Puerta {
    pendientes: Mutex<HashMap<u64, mpsc::Sender<Value>>>,
    n: AtomicU64,
    /// la pantalla ya escucha las órdenes
    lista: AtomicBool,
}

pub fn abrir_puerta(app: AppHandle) {
    std::thread::spawn(move || {
        // si ya hay otro Astro abierto con la puerta, este se queda sin ella
        let Ok(l) = TcpListener::bind(("127.0.0.1", puerto())) else { return };
        for c in l.incoming().flatten() {
            let a = app.clone();
            std::thread::spawn(move || {
                let _ = atender(&a, c);
            });
        }
    });
}

fn responder(c: &mut TcpStream, estado: &str, v: &Value) -> std::io::Result<()> {
    let b = v.to_string();
    write!(c, "HTTP/1.1 {estado}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len())?;
    c.flush()
}

fn atender(app: &AppHandle, mut c: TcpStream) -> std::io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut buf = Vec::new();
    let mut trozo = [0u8; 8192];
    let fin = loop {
        let n = c.read(&mut trozo)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&trozo[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 64 * 1024 {
            return Ok(());
        }
    };
    let cab = String::from_utf8_lossy(&buf[..fin]).to_string();
    let mut lineas = cab.split("\r\n");
    let primera = lineas.next().unwrap_or("");
    let mut largo = 0usize;
    let mut host = String::new();
    let mut marca = false;
    for l in lineas {
        let Some((k, v)) = l.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        match k.as_str() {
            "content-length" => largo = v.parse().unwrap_or(0),
            "host" => host = v.to_ascii_lowercase(),
            "x-astro" => marca = v == "1",
            _ => {}
        }
    }
    // Solo el enlace: nada de páginas web que intenten hablar con la puerta desde el navegador
    // (no pueden poner la cabecera X-Astro sin permiso, y el Host tiene que ser este equipo).
    let p = puerto();
    let host_ok = host == format!("127.0.0.1:{p}") || host == format!("localhost:{p}");
    if !primera.starts_with("POST /orden ") || !marca || !host_ok || largo > 1024 * 1024 {
        return responder(&mut c, "403 Forbidden", &json!({ "ok": false, "error": "No." }));
    }
    let mut cuerpo = buf[fin + 4..].to_vec();
    while cuerpo.len() < largo {
        let n = c.read(&mut trozo)?;
        if n == 0 {
            break;
        }
        cuerpo.extend_from_slice(&trozo[..n]);
    }
    let orden: Value = serde_json::from_slice(&cuerpo).unwrap_or(Value::Null);
    let puerta = app.state::<Puerta>();
    if !puerta.lista.load(Ordering::Relaxed) {
        return responder(&mut c, "503 Service Unavailable", &json!({ "ok": false, "error": "Astro está arrancando." }));
    }
    let id = puerta.n.fetch_add(1, Ordering::Relaxed) + 1;
    let (tx, rx) = mpsc::channel();
    puerta.pendientes.lock().unwrap().insert(id, tx);
    let _ = app.emit("mcp", json!({ "id": id, "accion": orden["accion"], "args": orden["args"] }));
    // la pantalla contesta como mucho en 45 s (lo que tarde más sigue trabajando y se pregunta con «esperar»)
    let r = rx.recv_timeout(Duration::from_secs(90)).unwrap_or_else(|_| json!({ "ok": false, "error": "Astro no ha contestado." }));
    puerta.pendientes.lock().unwrap().remove(&id);
    responder(&mut c, "200 OK", &r)
}

/// La pantalla contesta a una orden.
#[tauri::command]
pub fn mcp_respuesta(st: tauri::State<Puerta>, id: u64, resultado: Value) {
    if let Some(tx) = st.pendientes.lock().unwrap().remove(&id) {
        let _ = tx.send(resultado);
    }
}

/// La pantalla ya está escuchando.
#[tauri::command]
pub fn mcp_lista(st: tauri::State<Puerta>) {
    st.lista.store(true, Ordering::Relaxed);
}

// ------------------------------------------------------------------ el enlace (astro --mcp)
const INSTRUCCIONES: &str = "Astro apila y mejora imágenes de telescopio (FIT). Está abierto en la pantalla del usuario y \
cada orden se ve en él como si la hiciera el usuario. El trabajo va en 10 pasos, en orden: apilar, recortar, fondo \
(quitar degradados), color, nitidez (IA), ruido (IA), estirar (Estirado), estrellas (StarNet2), ajustes (Retoque \
final) y exportar (Guardar). Empieza con «estado» y «ver_imagen». Para empezar: «explorar_carpeta» y «apilar», o \
«abrir_fit» con un apilado. Luego, paso a paso: «ajustar» mueve los mandos (en recortar, color, estirar, estrellas y \
ajustes se ve al momento y devuelve la vista previa); «aplicar» hace el paso (los de IA tardan minutos: si no ha \
terminado, llama a «esperar»). Saltarse un paso vale: se deja como está. Hasta el Estirado la imagen es lineal y se ve \
con un estirado automático. Mira siempre la imagen antes y después de cada cambio, y no guardes sin que el usuario lo pida.";

fn herramientas() -> Value {
    let pasos = json!(["recortar", "fondo", "color", "nitidez", "ruido", "estirar", "estrellas", "ajustes"]);
    json!([
        { "name": "estado", "description": "Qué hay abierto en Astro: paso en el que está, pasos hechos, valores de todos los mandos, resultado del apilado, si está trabajando y qué IA hay instalada.",
          "inputSchema": { "type": "object", "properties": {} }, "annotations": { "readOnlyHint": true } },
        { "name": "ver_imagen", "description": "La imagen del paso en el que está Astro, como se ve en pantalla (reducida). modo «antes» enseña un paso atrás y «original» el apilado. Con zona, un trozo a tamaño real (píxeles de la imagen completa, hasta 1200 de lado) para mirar estrellas o ruido de cerca.",
          "inputSchema": { "type": "object", "properties": {
              "modo": { "type": "string", "enum": ["actual", "antes", "original"] },
              "zona": { "type": "object", "properties": { "x": { "type": "integer" }, "y": { "type": "integer" }, "ancho": { "type": "integer" }, "alto": { "type": "integer" } }, "required": ["x", "y", "ancho", "alto"] } } },
          "annotations": { "readOnlyHint": true } },
        { "name": "explorar_carpeta", "description": "Elige la carpeta con las imágenes sueltas de un objeto (con todo lo de dentro: noches, filtros, darks) y dice cómo se ha organizado: grupos con su clave, fecha, filtro, número de imágenes y dark.",
          "inputSchema": { "type": "object", "properties": { "carpeta": { "type": "string", "description": "Ruta completa de la carpeta" } }, "required": ["carpeta"] } },
        { "name": "apilar", "description": "Apila las imágenes de la carpeta elegida con «explorar_carpeta». Tarda minutos: si no ha terminado, llama a «esperar».",
          "inputSchema": { "type": "object", "properties": {
              "fuera": { "type": "array", "items": { "type": "string" }, "description": "Claves de los grupos que NO se usan" },
              "filtros": { "type": "object", "additionalProperties": { "type": "string", "enum": ["normal", "doble", "doble_s", "ha", "oiii", "sii"] }, "description": "Filtro de cada grupo (clave → filtro), si el que dice la imagen no es el bueno. normal = color, doble = Hα + OIII, doble_s = SII + OIII" },
              "paleta": { "type": "string", "enum": ["", "natural", "hoo", "sho"], "description": "Con filtros distintos, cómo se juntan («» = automático)" },
              "objeto": { "type": "string", "description": "Si en la carpeta hay varios objetos, cuál" },
              "darks": { "type": "string", "description": "Carpeta del dark, si no vale el que hay dentro" },
              "exigencia": { "type": "string", "enum": ["permisiva", "normal", "estricta"] } } } },
        { "name": "abrir_fit", "description": "Abre un FIT ya apilado en vez de apilar.",
          "inputSchema": { "type": "object", "properties": { "ruta": { "type": "string" } }, "required": ["ruta"] } },
        { "name": "ir_a_paso", "description": "Va a un paso (como pinchar en él en la columna). Devuelve la imagen.",
          "inputSchema": { "type": "object", "properties": { "paso": { "type": "string", "enum": ["apilar", "recortar", "fondo", "color", "nitidez", "ruido", "estirar", "estrellas", "ajustes", "exportar"] } }, "required": ["paso"] } },
        { "name": "ajustar", "description": "Mueve los mandos de un paso (va a ese paso si no está en él) y devuelve la vista previa si el paso se ve al momento. Mandos:\n\
recortar: auto (sí/no, quita los bordes con pocas imágenes), margen 0–15 (% de más).\n\
fondo: metodo «ia» | «poli» | «no»; suavizado 0–1 (ia); grado 1–4 (poli); dividir sí/no (viñeteo en vez de luz).\n\
color: auto sí/no (estrellas blancas de media); temperatura −1 (azul) … 1 (cálido); tinte −1 (verde) … 1 (magenta); verde 0–1 (quitar tono verde).\n\
nitidez: metodo «no» | «estrellas» | «objeto» | «ambos»; fuerza 0–1; fwhm 1–10 (tamaño de las estrellas en px).\n\
ruido: activo sí/no; fuerza 0–1.\n\
estirar: fondo 0,05–0,4 (brillo del cielo); fuerza 0–300 (más color en las estrellas); nucleo 0–1 (proteger el centro brillante); negro 1–5 (corte del negro).\n\
estrellas: modo «igual» | «reducir» | «quitar»; tamano 0–4 (encoger, px); intensidad 0–1,5 (brillo de las estrellas).\n\
ajustes: brillo −1…1; contraste −1…1; saturacion 0–3; negro 0–0,3; curvas { rgb, r, g, b: [[x, y], …] } con x e y de 0 a 1, de [0,0] a [1,1].",
          "inputSchema": { "type": "object", "properties": {
              "paso": { "type": "string", "enum": pasos },
              "valores": { "type": "object", "description": "Mando → valor, por ejemplo {\"fondo\": 0.15, \"nucleo\": 0.7}" } },
            "required": ["paso", "valores"] } },
        { "name": "aplicar", "description": "Hace un paso con sus mandos de ahora (como el botón «Aplicar»). Los de IA (fondo con ia, nitidez, ruido) y estrellas tardan: si no ha terminado, llama a «esperar». Devuelve la imagen.",
          "inputSchema": { "type": "object", "properties": { "paso": { "type": "string", "enum": pasos } }, "required": ["paso"] } },
        { "name": "esperar", "description": "Espera hasta 45 s a que Astro termine lo que está haciendo y dice cómo va.",
          "inputSchema": { "type": "object", "properties": {} }, "annotations": { "readOnlyHint": true } },
        { "name": "parar", "description": "Para lo que esté haciendo Astro (como el botón «Parar»).",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "guardar", "description": "Guarda el resultado (paso Guardar). Solo cuando el usuario lo pida.",
          "inputSchema": { "type": "object", "properties": {
              "carpeta": { "type": "string" }, "nombre": { "type": "string", "description": "Sin extensión" },
              "formatos": { "type": "array", "items": { "type": "string", "enum": ["jpg", "tif", "png", "fit"] } },
              "capas": { "type": "boolean", "description": "También «sin estrellas» y «solo estrellas»" } } } }
    ])
}

/// Manda una orden a la puerta de Astro.
fn pedir(orden: &Value) -> Result<Value, String> {
    let p = puerto();
    let dir: SocketAddr = ([127, 0, 0, 1], p).into();
    let mut s = TcpStream::connect_timeout(&dir, Duration::from_secs(2)).map_err(|_| "cerrado".to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(120))).ok();
    let b = orden.to_string();
    write!(s, "POST /orden HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nX-Astro: 1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len())
        .map_err(|e| e.to_string())?;
    let mut r = Vec::new();
    s.read_to_end(&mut r).map_err(|e| e.to_string())?;
    let i = r.windows(4).position(|w| w == b"\r\n\r\n").ok_or("Respuesta rota de Astro.")?;
    if r.starts_with(b"HTTP/1.1 503") {
        return Err("arrancando".into());
    }
    serde_json::from_slice(&r[i + 4..]).map_err(|e| e.to_string())
}

/// Abre Astro como si lo abriera el usuario (fuera de la aplicación de la IA, para que use sus propias carpetas).
fn arrancar_astro() {
    let Ok(exe) = std::env::current_exe() else { return };
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(&exe).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let app = exe.ancestors().find(|a| a.extension().map_or(false, |e| e == "app"));
        let _ = match app {
            Some(a) => std::process::Command::new("open").arg(a).spawn(),
            None => std::process::Command::new(&exe).spawn(),
        };
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = std::process::Command::new(&exe).spawn();
    }
}

fn llamar(params: &Value) -> Value {
    let nombre = params["name"].as_str().unwrap_or("");
    let orden = json!({ "accion": nombre, "args": params.get("arguments").cloned().unwrap_or(json!({})) });
    let inicio = Instant::now();
    let mut arrancado = false;
    let r = loop {
        match pedir(&orden) {
            Ok(v) => break Ok(v),
            Err(e) if e == "cerrado" || e == "arrancando" => {
                if e == "cerrado" && !arrancado {
                    arrancar_astro();
                    arrancado = true;
                }
                if inicio.elapsed() > Duration::from_secs(60) {
                    break Err("No se puede abrir Astro. Ábrelo a mano y vuelve a intentarlo.".to_string());
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            Err(e) => break Err(e),
        }
    };
    match r {
        Ok(v) if v["ok"].as_bool() == Some(true) => {
            let mut c = vec![json!({ "type": "text", "text": v["texto"].as_str().unwrap_or("Hecho.") })];
            if let Some(img) = v["imagen"].as_str() {
                c.push(json!({ "type": "image", "data": img, "mimeType": "image/jpeg" }));
            }
            json!({ "content": c })
        }
        Ok(v) => json!({ "content": [{ "type": "text", "text": v["error"].as_str().unwrap_or("Error en Astro.") }], "isError": true }),
        Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
    }
}

/// `astro --mcp`: el enlace que arranca la aplicación de la IA (MCP por la entrada y salida estándar).
pub fn enlace() {
    let entrada = std::io::stdin();
    let mut salida = std::io::stdout();
    for linea in entrada.lock().lines() {
        let Ok(linea) = linea else { break };
        let Ok(m) = serde_json::from_str::<Value>(linea.trim()) else { continue };
        let id = m.get("id").cloned().filter(|v| !v.is_null());
        let r: Result<Value, (i64, &str)> = match m["method"].as_str().unwrap_or("") {
            "initialize" => Ok(json!({
                "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "astro", "title": "Astro", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCCIONES,
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": herramientas() })),
            "tools/call" => Ok(llamar(&m["params"])),
            _ => Err((-32601, "Método desconocido")),
        };
        // las notificaciones (sin id) no llevan respuesta
        let Some(id) = id else { continue };
        let resp = match r {
            Ok(v) => json!({ "jsonrpc": "2.0", "id": id, "result": v }),
            Err((c, t)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": c, "message": t } }),
        };
        if writeln!(salida, "{resp}").and_then(|_| salida.flush()).is_err() {
            break;
        }
    }
}
