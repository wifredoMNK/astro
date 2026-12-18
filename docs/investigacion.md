# Astro — investigación inicial (18/12/2026)

Objetivo: apilar las imágenes de un telescopio (solo FIT) y procesar el resultado con ayudas de IA,
como hacen las apps de los telescopios inteligentes, AstroWizard y StackingWizard.

## Lo que graba un telescopio inteligente (ejemplo M 31)

- la carpeta `M 31_sub`: 436 fotos `Light_*.fit` de 30 s (6,9 GB), 16 bits, 2160 × 3840, **sin revelar**
  (mosaico de color Bayer **GRBG**, la fila 0 del fichero es la primera), filtro LP, ganancia 126.
  Más un `MasterDark_5_30.0s_21.7C_*.fit` (media de 5 darks a 21,7 °C) que el propio telescopio hace al empezar.
- la carpeta `M 31`: el apilado del propio telescopio (`Stacked_417_*.fit`, 3 planos RGB de 16 bits, con la solución
  astrométrica en la cabecera: `CTYPE`, `CRVAL`, `CD`, SIP) y su JPG.
- El filtro LP deja pasar sobre todo la banda roja (Hα): la posición roja del mosaico sale el doble de brillante.

## Cómo se apila (lo que hacen todos)

1. **Calibrar**: restar el master dark (quita el nivel base y los píxeles calientes). Flats casi nunca en los telescopios inteligentes.
2. **Revelar el color** (*debayer*): bilineal o VNG.
3. **Calificar cada foto**: número de estrellas, tamaño de estrella (FWHM), alargamiento (estrellas movidas),
   nivel y ruido del cielo (nubes, Luna). Se descartan las malas (StackingWizard dejó 338 de 436; el propio telescopio 417).
4. **Alinear**: detectar estrellas, emparejarlas con las de una foto de referencia y calcular traslación + giro
   (el campo gira ~0,3° en la noche: montura altacimutal). StackingWizard además corrige distorsión (curva de 2.º orden).
5. **Igualar el fondo** de cada foto (el cielo cambia a lo largo de la noche).
6. **Combinar** con pesos (las fotos nítidas y limpias valen más) y **rechazo sigma**: en cada píxel, lo que se
   sale de la media ± 3 desviaciones no vota (satélites, aviones, rayos cósmicos, píxeles calientes).
7. Opcional: *drizzle* ×2 (más resolución si hay muchas fotos con «dither»).

Prototipo hecho: `prototipo/apilar.py` (Python + numpy + OpenCV), vista previa `prototipo/vista.py`.

## Cómo procesan después (AstroWizard, el más completo)

AstroWizard (gratis, código cerrado, Python + Tk) va en nueve pasos:

1. Cargar y **resolver el campo** (astrometría) → descarga ~3000 estrellas de **Gaia**.
2. Recortar, girar, agrupar píxeles.
3. **Quitar degradados** (contaminación lumínica, viñeteo): busca puntos de cielo, modela el fondo y lo resta
   o divide. Alternativa con IA: **GraXpert**.
4. **Calibrar el color**: neutraliza el cielo y ajusta el color con el de las estrellas de Gaia (fotométrica).
5. **Nitidez / deconvolución**: BlurXTerminator (IA de pago) o un paso alto propio con protección de anillos.
6. **Quitar ruido** en lineal: GraXpert (IA, gratis) o NoiseXTerminator (IA de pago).
7. **Estirar**: estirado hiperbólico generalizado (GHS), con «domar el núcleo» para no quemar el centro de la galaxia.
8. Remate: **quitar estrellas** (StarNet2 o StarXTerminator), tratar nebulosa y estrellas por separado y
   devolverlas más pequeñas; saturación con máscara, curvas, quitar verde, estrellas magenta.
9. Exportar FIT/TIFF/JPG, capa sin estrellas y capa solo estrellas.

**Las IA no son suyas**: llama a programas externos instalados en el equipo.

## Las IA que existen

| Programa | Qué hace | Licencia | Cómo se usa |
|---|---|---|---|
| **GraXpert** | quitar degradados, quitar ruido, deconvolución | programa GPL-3; modelos ONNX con licencia no comercial | modelos `.onnx` (se pueden ejecutar desde cualquier lenguaje) o su línea de órdenes |
| **StarNet2 / 2.5** | quitar estrellas | gratis, código cerrado | ejecutable de línea de órdenes |
| **Cosmic Clarity** (Seti Astro) | nitidez, ruido, quitar estrellas | gratis (comprobar licencia) | ejecutable |
| **RC-Astro** (Blur/Noise/StarXTerminator) | lo mejor en nitidez, ruido y estrellas | de pago | dentro de PixInsight o Photoshop |
| Apps de los telescopios inteligentes | ruido, nitidez, quitar estrellas | cerradas, en el móvil | trabajan sobre el JPG, sin control de intensidad |

## Fuentes

- AstroWizard, novedades: https://astrowizard.lukomatico.com/changelog.html
- AstroWizard paso a paso: https://formastro.com/en/blog/astrowizard-traitement-pas-a-pas
- StackingWizard: https://formastro.com/en/blog/stackingwizard-premier-apercu-beta
- GraXpert: https://github.com/Steffenhir/GraXpert/releases · en Siril: https://siril.readthedocs.io/fr/latest/processing/graxpert.html
- StarNet en Siril: https://siril.readthedocs.io/en/1.2/processing/stars/starnet.html
