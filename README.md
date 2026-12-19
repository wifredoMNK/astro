# Astro

Programa para **apilar y mejorar las imágenes de un telescopio** (cualquier telescopio o cámara que guarde
FIT), en el propio ordenador, sin subir nada a Internet. Windows (ARM64 y x64); Mac, pendiente.

## Qué hace

Diez pasos, uno detrás de otro, con **Atrás / Siguiente**:

1. **Apilar**: eliges **una sola carpeta**, la del objeto, y Astro busca dentro (también en subcarpetas) todas las
   noches, filtros y darks y los organiza solo; cada grupo se puede quitar o cambiarle el filtro. Mide cada imagen,
   descarta las malas, las alinea por las estrellas y las suma apartando satélites y aviones. O abres un FIT ya apilado.
   **Filtros distintos** (por ejemplo, una noche con filtro normal y otra con uno de doble banda, Hα + OIII o SII + OIII, o con filtros de
   Hα, OIII y SII): Astro lee el filtro de cada imagen (o lo eliges tú), apila cada filtro aparte, los alinea entre
   sí y los junta en una imagen en color: **color natural reforzado** con el hidrógeno y el oxígeno, **HOO** o la
   paleta **Hubble (SHO)**.
2. **Recortar bordes** · 3. **Quitar degradados** · 4. **Color** · 5. **Nitidez** · 6. **Quitar ruido** ·
   7. **Estirado** · 8. **Estrellas** (más pequeñas o fuera) · 9. **Retoque final** (brillo, contraste, saturación,
   tono verde y **curvas**: la del conjunto RGB y una para cada color) · 10. **Guardar** (JPG, TIFF, PNG, FIT).

**Idiomas:** español, inglés, francés, italiano y alemán. El instalador se pone en el idioma de Windows (o el que
elijas al instalar) y dentro del programa se cambia cuando quieras, debajo de «Empezar de nuevo».

*English:* Astro stacks and enhances telescope images (FIT). Available in English, French, Italian, German and
Spanish: the installer uses your Windows language, and you can switch it inside the program.

## Inteligencia artificial

- **GraXpert** ([github.com/Steffenhir/GraXpert](https://github.com/Steffenhir/GraXpert)): sus modelos de quitar
  degradados, ruido y nitidez se usan con ONNX Runtime. No van en el instalador: Astro usa los de un GraXpert
  instalado o descarga los que falten la primera vez. Licencia de los modelos: CC BY-NC-SA 4.0, ver
  [modelos/graxpert/licencias](modelos/graxpert/licencias).
- **StarNet2** ([starnetastro.com](https://www.starnetastro.com)): no se puede repartir; Astro usa el instalado o
  descarga su instalador oficial.

## Que lo maneje una IA (MCP)

Astro lleva una conexión **MCP** para que una IA —Claude u otra que la entienda— lo maneje como lo harías tú: abre o
apila las imágenes, mira la vista previa de cada paso, mueve los mandos, aplica y guarda. Lo hace en la ventana de
Astro, a la vista (arriba a la derecha sale «La IA está manejando Astro»). Funciona con tu propia cuenta de la IA, sin
claves ni pagos aparte.

En la aplicación de Claude para el ordenador, en su fichero de configuración (`claude_desktop_config.json`):

```json
{ "mcpServers": { "astro": { "command": "C:\\Users\\<usuario>\\AppData\\Local\\Astro\\astro.exe", "args": ["--mcp"] } } }
```

Solo escucha en el propio ordenador (127.0.0.1, puerto 47811) y solo mientras Astro está abierto; si está cerrado, la
IA lo abre. *English:* Astro includes an MCP server (`astro --mcp`) so an AI assistant can drive it.

## Compilar

Rust y Node. `npm install`, luego `npx tauri dev` para probar y `npx tauri build --bundles nsis` para el instalador.

## Licencia

El código de Astro es libre, con licencia [MIT](LICENSE): se puede usar, cambiar y repartir citando su origen.
Los modelos de GraXpert y StarNet2 tienen sus propias licencias (ver arriba).

Las mejoras son bienvenidas: abre una *issue* para contar un fallo o una idea, o un *pull request* con el cambio.
