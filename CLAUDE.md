# CLAUDE.md — Astro

Programa local (Windows y Mac) para **apilar y mejorar las imágenes de un telescopio** (cualquiera que guarde FIT).
Rust + Tauri 2; la pantalla es HTML/JS plano en `ui/`. Investigación previa: [docs/investigacion.md](docs/investigacion.md).

## Decisiones

- **Solo local**, nada en menork.es (18/12/2026): las imágenes pesan mucho y la IA va en el propio equipo.
- **Siempre FIT** de entrada y de salida intermedia.
- **Se habla de «imágenes», nunca de «fotos»** (18/12/2026), en pantalla y en los mensajes.
- **Navegación** (elegida el 18/12/2026, se aparta del estilo por defecto): columna fija a la izquierda con los
  10 pasos; los mandos salen debajo del paso activo; **Atrás / Siguiente arriba de la columna**. Siguiente
  aplica el paso si hace falta y avanza. Paso hecho = ✓; si se rehace uno, los de después se vuelven a hacer.
  ↑/↓ cambian de paso.
- **IA**: los modelos ONNX de **GraXpert** (fondo, ruido, nitidez) **no van en el instalador** (decidido el 18/12/2026,
  para que ocupe poco): Astro usa los de un GraXpert instalado y descarga los que falten la primera vez, comprobando
  su huella (`ia::descargar`, a la carpeta de datos de Astro). Licencia CC BY-NC-SA 4.0, ver `modelos/graxpert/licencias`.
  Corren con onnxruntime (DirectML en Windows, CoreML en Mac). **StarNet2 no se puede repartir**: se usa el instalado
  o se descarga el instalador oficial desde el paso Estrellas (`src-tauri/src/starnet.rs`). RC-Astro no: solo vive
  dentro de PixInsight/Photoshop.
- **Filtros distintos** (18/12/2026): cada carpeta lleva su filtro (`FILTER` de la cabecera o el que elija el usuario:
  normal, doble banda, Hα, OIII, SII); todas se alinean juntas, cada filtro se suma aparte y se juntan en color
  (`apilar::combinar`: natural reforzado, HOO o SHO; sin SII, el SHO lo imita).
- **Idiomas** (0.3.0, 18/12/2026): es, en, fr, it, de. Los textos, en `ui/idiomas.js` (la clave es el texto en español);
  lo que dice Rust sale en español y la pantalla lo traduce con `tr()`, así que un mensaje nuevo de Rust se añade
  también allí. Un solo instalador NSIS con los cinco idiomas, que apunta el elegido en `idioma.txt` (`instalador.nsh`).
- **Una sola carpeta** (18/12/2026, sustituye a «una carpeta por noche»): se elige la del objeto y `apilar::explorar`
  la recorre entera y lo organiza solo: grupos por subcarpeta, noche (`DATE-OBS` antes del mediodía = noche anterior),
  filtro y exposición; el dark de cada grupo, el de su carpeta o el de la carpeta más cercana con su misma exposición;
  `suspect_subs` se salta; si hay varios objetos, se elige uno. Apilar o abrir un FIT apilado, nunca las dos cosas.
- **Carpeta del dark opcional** (18/12/2026): si se elige, manda sobre el master dark de la carpeta de imágenes;
  varias imágenes de dark sueltas se juntan en una.

- **Una IA lo maneja por MCP** (19/12/2026): `astro --mcp` es el enlace (MCP por la entrada y salida estándar) y la
  puerta va dentro de Astro abierto (`src-tauri/src/mcp.rs`, solo 127.0.0.1:47811, `ASTRO_PUERTO` lo cambia). Cada orden
  la hace la pantalla con sus propios botones y mandos (`ORDENES` en `ui/app.js`), a la vista del usuario; lo que tarda
  más de 45 s sigue y se pregunta con «esperar». Un mando o paso nuevo se añade también a `MANDOS` (app.js) y a la
  descripción de «ajustar» (mcp.rs). Usa la cuenta del usuario de la IA: nada de claves de pago dentro de Astro.

## Imágenes de prueba

**No se nombra ninguna marca de telescopio** (18/12/2026): el programa vale para cualquiera, en pantalla, en el
repositorio y en GitHub. Las de prueba: 16 bits, mosaico de color **GRBG** (`BAYERPAT`), BIAS 2064 en la cabecera;
el `MasterDark_*.fit` va en la misma carpeta que las imágenes sueltas (`<objeto>_sub`). Ejemplo: M 31 (436 × 30 s).
La compilación quita la carpeta de usuario de dentro del programa: `compilar-instaladores.ps1`.

## Trabajar

```
npx tauri dev                       # la ventana, con recarga al tocar ui/
cd src-tauri && cargo build --release --features pruebas --bin prueba    # apilar por línea de órdenes
npx tauri build --bundles nsis      # instalador de Windows (ARM64 en este equipo)
npx tauri build --bundles nsis --target x86_64-pc-windows-msvc --config src-tauri/tauri.x64.conf.json   # PC normales
```

`src-tauri/src/bin/`: `prueba` (apilar), `ia_prueba` (IA en un recorte), `cadena` (todos los pasos, JPG de cada uno).
Repositorio **público**: github.com/wifredoMNK/astro (commits con el correo anónimo de GitHub). Los instaladores van como
«release» (v0.1.0 … v0.4.1), no en el repositorio. El Mac necesita un Mac o un runner macOS de GitHub Actions.
