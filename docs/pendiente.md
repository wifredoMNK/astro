# Cambios pedidos

No tocar nada hasta que se diga que se empiece. Ni instaladores nuevos hasta que termine sus pruebas.

## Pendientes (para más adelante, no empezar sin que se pida)

- **Botón «Que lo ajuste Claude»** (19/12/2026): como el de GestXop, con una clave de API de pago que se pega en Astro
  y se guarda en el equipo (nunca en el instalador ni en el repositorio); sin clave no sale el botón. Ya no hace tanta
  falta: desde el 19/12/2026 Claude maneja Astro desde su chat por MCP, con la cuenta del usuario.
- **Paleta Hubble como la de Wifredo** (nebulosa hecha con DSPX y Claude): igualar cada gas por separado, verde a
  dorado y estrellas sin tinte magenta. Hace falta que pase los FIT de esa nebulosa para comparar.

## Hechos en la 0.4.2 (19/12/2026)

- **Giro de meridiano**: con montura ecuatorial, las tomas de después del giro salen giradas 180° y no se alineaban
  (de 137, solo 14 apiladas). Ahora se prueba cada toma derecha y girada 90°, 180° y 270°, y se queda la que empareja
  más estrellas (`alinear::emparejar`).

## Hechos en la 0.4.1 (19/12/2026)

- **Conexión MCP**: una IA (Claude u otra) maneja Astro desde su chat con la cuenta del usuario: estado, ver la imagen
  (también un trozo a tamaño real), elegir carpeta y apilar, abrir un FIT, ir a un paso, mover mandos, aplicar, esperar,
  parar y guardar. Se ve en la ventana; «La IA está manejando Astro» arriba a la derecha.

## Hechos en la 0.4.0 (18/12/2026)

- Color con **temperatura y tinte** en vez de rojo, verde y azul; «Quitar tono verde» solo en Color.
- Nitidez sobre el brillo (las estrellas ya no salen azules) y a la escala que espera la IA; aviso de que se ve a tamaño
  real. «Galaxia o nebulosa» apenas cambia estas imágenes (medido).
- Estrellas: StarNet2 se pasa al entrar en el paso, «Parar» al momento y pide antes el Estirado.
- «Antes» y «Original» también a tamaño real. «Empezar de nuevo» lo deja como al abrir.
- Apilar: **una sola carpeta** que se organiza sola (noches, filtros, darks), u **abrir un FIT apilado**.
- Saltar pasos: si se pasa a uno de después del Estirado sin hacerlo, se hace solo.

## Hechos en la 0.3.0 (18/12/2026)

- **Idiomas**: español, inglés, francés, italiano y alemán. Un solo instalador que se pone en el idioma de Windows (o
  el elegido al instalar, que deja apuntado en `idioma.txt`); dentro, selector debajo de «Empezar de nuevo». Los textos,
  en `ui/idiomas.js`; los mensajes del programa salen en español y la pantalla los traduce (`tr`).
- «Aclarar» pasa a llamarse **Estirado**; «Apilar» ya no lleva explicación.
- **Curvas** en el Retoque final: la del conjunto (RGB) y una para cada color (clic añade un punto, doble clic lo quita).

## Hechos (18/12/2026)

1. Botón «Empezar de nuevo», abajo, a continuación de «Guardar» (pregunta antes; no borra nada del disco).
2. Varias carpetas de imágenes (una por noche), cada una con su dark; «+ Añadir otra noche».
3. Al terminar un paso (Aplicar, Apilar o abrir un apilado) se contrae; pinchando en él se abre. Atrás (rojo) y
   Siguiente (verde) apagados mientras trabaja.
4. Color al momento sobre la imagen entera, sin «Aplicar»; botón ↺ en cada barra (también en los demás pasos).
