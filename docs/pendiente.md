# Cambios pedidos

No tocar nada hasta que se diga que se empiece. Ni instaladores nuevos hasta que termine sus pruebas.

## Pendientes

Nada por ahora.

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
