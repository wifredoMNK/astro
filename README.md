# Astro

Programa para **apilar y mejorar las imágenes de un telescopio** (cualquier telescopio o cámara que guarde
FIT), en el propio ordenador, sin subir nada a Internet. Windows (ARM64 y x64); Mac, pendiente.

## Qué hace

Diez pasos, uno detrás de otro, con **Atrás / Siguiente**:

1. **Apilar** las imágenes sueltas de una o varias noches, cada una con su dark: mide cada imagen, descarta las
   malas, las alinea por las estrellas y las suma apartando satélites y aviones.
   **Filtros distintos** (por ejemplo, una noche con filtro normal y otra con uno de doble banda, o con filtros de
   Hα, OIII y SII): Astro lee el filtro de cada imagen (o lo eliges tú), apila cada filtro aparte, los alinea entre
   sí y los junta en una imagen en color: **color natural reforzado** con el hidrógeno y el oxígeno, **HOO** o la
   paleta **Hubble (SHO)**.
2. **Recortar bordes** · 3. **Quitar degradados** · 4. **Color** · 5. **Nitidez** · 6. **Quitar ruido** ·
   7. **Aclarar** · 8. **Estrellas** (más pequeñas o fuera) · 9. **Retoque final** · 10. **Guardar** (JPG, TIFF, PNG, FIT).

## Inteligencia artificial

- **GraXpert** ([github.com/Steffenhir/GraXpert](https://github.com/Steffenhir/GraXpert)): sus modelos de quitar
  degradados, ruido y nitidez se usan con ONNX Runtime. No van en el instalador: Astro usa los de un GraXpert
  instalado o descarga los que falten la primera vez. Licencia de los modelos: CC BY-NC-SA 4.0, ver
  [modelos/graxpert/licencias](modelos/graxpert/licencias).
- **StarNet2** ([starnetastro.com](https://www.starnetastro.com)): no se puede repartir; Astro usa el instalado o
  descarga su instalador oficial.

## Compilar

Rust y Node. `npm install`, luego `npx tauri dev` para probar y `npx tauri build --bundles nsis` para el instalador.

## Licencia

El código de Astro es libre, con licencia [MIT](LICENSE): se puede usar, cambiar y repartir citando su origen.
Los modelos de GraXpert y StarNet2 tienen sus propias licencias (ver arriba).

Las mejoras son bienvenidas: abre una *issue* para contar un fallo o una idea, o un *pull request* con el cambio.
