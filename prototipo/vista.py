"""
Vista previa de un apilado: estirado automático «en bruto», igual para todos.

El apilado es lineal: casi todo está cerca del negro y se ve oscuro. Para mirarlo se aplica
el estirado automático clásico (función de tonos medios, como el «auto-stretch» de Siril o el STF):
punto negro = mediana del cielo − 2,8 desviaciones, y la mediana llevada al 25 % de gris.
Los tres colores con el mismo estirado («enlazado»): no se corrige el color ni se quita nada.

Uso:  python vista.py salida.jpg fit1 [fit2 ...]   (si hay varios, salen uno al lado de otro)
"""
import sys

import cv2
import numpy as np

from apilar import leer_fit


def normalizar(d):
    d = d.astype(np.float32)
    if d.ndim == 3 and d.shape[0] == 3:
        d = np.moveaxis(d, 0, 2)
    lo, hi = np.percentile(d[::8, ::8], [0.01, 99.999])
    return np.clip((d - lo) / (hi - lo), 0, 1)


def mtf(m, x):
    return (m - 1) * x / ((2 * m - 1) * x - m)


def estirar(d, objetivo=0.25):
    m = np.median(d[::8, ::8])
    mad = 1.4826 * np.median(np.abs(d[::8, ::8] - m))
    negro = max(m - 2.8 * mad, 0)
    x = np.clip((d - negro) / (1 - negro), 0, 1)
    med = (m - negro) / (1 - negro)
    tm = mtf(objetivo, med)  # tono medio que lleva la mediana al objetivo
    return mtf(tm, x)


if __name__ == "__main__":
    salida, rutas = sys.argv[1], sys.argv[2:]
    caras = []
    for r in rutas:
        d, cab = leer_fit(r)
        img = estirar(normalizar(d))
        if cab.get("ROWORDER", "BOTTOM-UP") != "TOP-DOWN":
            pass  # las filas van en el mismo orden que el JPG del telescopio
        bgr = (img[..., ::-1] * 255).astype(np.uint8)
        caras.append(cv2.resize(bgr, (bgr.shape[1] // 2, bgr.shape[0] // 2), interpolation=cv2.INTER_AREA))
    cv2.imwrite(salida, np.hstack(caras), [cv2.IMWRITE_JPEG_QUALITY, 92])
    print("hecho", salida)
