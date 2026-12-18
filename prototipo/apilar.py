"""
Prototipo de apilado de imágenes de telescopio (solo FIT).

Pasos, los mismos que hacen Siril o StackingWizard:
  1. Calibrar: restar el master dark (quita el «bias» y los píxeles calientes).
  2. Revelar el mosaico de color (Bayer GRBG) por interpolación bilineal.
  3. Encontrar las estrellas de cada foto y medir su calidad (estrellas, tamaño, cielo, ruido).
  4. Descartar las malas (nubes, estrellas movidas o gordas).
  5. Alinear cada foto con la de referencia (traslación + giro, emparejando estrellas).
  6. Sumar con pesos y rechazo sigma (lo que se sale de la media: satélites, aviones, rayos cósmicos).

Uso:  python apilar.py "ruta\\a\\M 31_sub" salida_dir
"""
import glob
import json
import os
import sys
import time

import cv2
import numpy as np

cv2.setNumThreads(8)


# ---------------------------------------------------------------- lectura FIT
def leer_fit(ruta):
    """Lee un FIT de 16 bits con BZERO o uno de 32 bits flotante. Devuelve (datos, cabecera)."""
    with open(ruta, "rb") as f:
        cab = {}
        bloques = 0
        fin = False
        while not fin:
            b = f.read(2880).decode("ascii", "replace")
            bloques += 1
            for i in range(0, 2880, 80):
                l = b[i:i + 80]
                k = l[:8].strip()
                if k == "END":
                    fin = True
                    break
                if l[8:10] == "= ":
                    v = l[10:].split("/")[0].strip().strip("'").strip()
                    cab[k] = v
        bitpix = int(cab["BITPIX"])
        dims = [int(cab["NAXIS%d" % (i + 1)]) for i in range(int(cab["NAXIS"]))][::-1]
        tipo = {16: ">i2", -32: ">f4", 32: ">i4"}[bitpix]
        n = int(np.prod(dims))
        datos = np.frombuffer(f.read(n * abs(bitpix) // 8), dtype=tipo).reshape(dims)
    if bitpix == 16:
        datos = (datos.astype(np.int32) + int(float(cab.get("BZERO", 0)))).astype(np.uint16)
    else:
        datos = datos.astype(np.float32)
    return datos, cab


def escribir_fit(ruta, datos, extra):
    """FIT de 32 bits flotante, 3 planos (R, G, B), en el mismo orden de filas que las imágenes sueltas."""
    datos = np.ascontiguousarray(datos.astype(">f4"))
    cards = [("SIMPLE", "T"), ("BITPIX", "-32"), ("NAXIS", str(datos.ndim))]
    for i, d in enumerate(datos.shape[::-1]):
        cards.append(("NAXIS%d" % (i + 1), str(d)))
    for k, v in extra.items():
        cards.append((k, v if isinstance(v, str) and v in ("T", "F") or not isinstance(v, str) else "'%s'" % v))
    txt = "".join(("%-8s= %20s" % (k, v)).ljust(80) for k, v in cards) + "END".ljust(80)
    txt = txt.ljust((len(txt) + 2879) // 2880 * 2880)
    raw = datos.tobytes()
    with open(ruta, "wb") as f:
        f.write(txt.encode("ascii"))
        f.write(raw)
        f.write(b"\0" * ((-len(raw)) % 2880))


# ---------------------------------------------------------------- calibrar y revelar
OFFSET = 4000.0


def calibrar(luz, dark):
    """Resta el dark y revela el color. Devuelve float32 (alto, ancho, 3) en orden R, G, B."""
    cal = luz.astype(np.float32) - dark + OFFSET
    cal = np.clip(cal, 0, 65535).astype(np.uint16)
    # OpenCV nombra el patrón por la 2.ª fila: el sensor GRBG es su «BayerGB».
    rgb = cv2.cvtColor(cal, cv2.COLOR_BayerGB2RGB).astype(np.float32) - OFFSET
    return rgb


# ---------------------------------------------------------------- estrellas
def estrellas(rgb, maximo=300):
    """Busca estrellas en la luminancia reducida a la mitad. Devuelve (xy a resolución completa, flujo, fwhm, cielo, ruido)."""
    lum = rgb.sum(axis=2)
    peq = cv2.resize(lum, (lum.shape[1] // 2, lum.shape[0] // 2), interpolation=cv2.INTER_AREA)
    fondo = cv2.resize(cv2.medianBlur(cv2.resize(peq, (peq.shape[1] // 16, peq.shape[0] // 16),
                                                 interpolation=cv2.INTER_AREA), 5),
                       (peq.shape[1], peq.shape[0]), interpolation=cv2.INTER_LINEAR)
    res = peq - fondo
    mad = np.median(np.abs(res[::4, ::4] - np.median(res[::4, ::4])))
    ruido = 1.4826 * mad
    suave = cv2.GaussianBlur(res, (0, 0), 1.0)
    pico = (suave == cv2.dilate(suave, np.ones((7, 7), np.uint8))) & (suave > 6 * ruido)
    pico[:12, :] = pico[-12:, :] = False
    pico[:, :12] = pico[:, -12:] = False
    ys, xs = np.nonzero(pico)
    if len(xs) == 0:
        return np.zeros((0, 2)), np.zeros(0), np.nan, float(np.median(fondo)), ruido
    orden = np.argsort(-suave[ys, xs])[:maximo]
    ys, xs = ys[orden], xs[orden]
    r = 4
    yy, xx = np.mgrid[-r:r + 1, -r:r + 1]
    pts, flujo, sig = [], [], []
    for y, x in zip(ys, xs):
        caja = res[y - r:y + r + 1, x - r:x + r + 1].clip(0)
        s = caja.sum()
        if s <= 0 or caja.max() > 0.9 * 65535 * 3:
            continue
        cx = (caja * xx).sum() / s
        cy = (caja * yy).sum() / s
        v = (caja * ((xx - cx) ** 2 + (yy - cy) ** 2)).sum() / s
        pts.append(((x + cx) * 2 + 0.5, (y + cy) * 2 + 0.5))
        flujo.append(s)
        sig.append(np.sqrt(v / 2))
    pts = np.array(pts)
    fwhm = float(np.median(sig) * 2.355 * 2) if sig else np.nan
    return pts, np.array(flujo), fwhm, float(np.median(fondo)), ruido


def emparejar(ref, pts):
    """Transformación (traslación + giro + escala) que lleva pts sobre ref. Devuelve (matriz 2x3, emparejadas, error)."""
    a, b = ref[:80], pts[:80]
    d = (a[:, None, :] - b[None, :, :]).reshape(-1, 2)
    h, xe, ye = np.histogram2d(d[:, 0], d[:, 1], bins=[np.arange(-600, 601, 4)] * 2)
    i, j = np.unravel_index(np.argmax(h), h.shape)
    t = np.array([xe[i] + 2, ye[j] + 2])
    M = np.array([[1, 0, t[0]], [0, 1, t[1]]], dtype=np.float64)
    for tol in (20, 6, 2):
        mov = pts @ M[:, :2].T + M[:, 2]
        dist = np.linalg.norm(mov[:, None, :] - ref[None, :, :], axis=2)
        k = np.argmin(dist, axis=1)
        ok = dist[np.arange(len(pts)), k] < tol
        if ok.sum() < 6:
            return None, int(ok.sum()), np.inf
        M2, inl = cv2.estimateAffinePartial2D(pts[ok], ref[k[ok]], method=cv2.RANSAC,
                                              ransacReprojThreshold=1.5)
        if M2 is None:
            return None, 0, np.inf
        M = M2
    mov = pts @ M[:, :2].T + M[:, 2]
    dist = np.linalg.norm(mov[:, None, :] - ref[None, :, :], axis=2).min(axis=1)
    ok = dist < 1.5
    return M, int(ok.sum()), float(np.sqrt(np.mean(dist[ok] ** 2)))


# ---------------------------------------------------------------- programa
def main(carpeta, salida):
    os.makedirs(salida, exist_ok=True)
    luces = sorted(glob.glob(os.path.join(carpeta, "Light_*.fit")))
    darks = sorted(glob.glob(os.path.join(carpeta, "MasterDark_*.fit")))
    dark = leer_fit(darks[0])[0].astype(np.float32) if darks else None
    print("fotos:", len(luces), "| dark:", os.path.basename(darks[0]) if darks else "ninguno", flush=True)
    t0 = time.time()

    # 1) analizar cada foto
    info = []
    cache = os.path.join(salida, "analisis.json")
    if os.path.exists(cache):
        info = json.load(open(cache))
    hechos = {x["f"] for x in info}
    for n, ruta in enumerate(luces):
        if os.path.basename(ruta) in hechos:
            continue
        luz, cab = leer_fit(ruta)
        rgb = calibrar(luz, dark if dark is not None else float(cab.get("BIAS", 0)))
        pts, flujo, fwhm, cielo, ruido = estrellas(rgb)
        info.append(dict(f=os.path.basename(ruta), n=len(pts), fwhm=float(fwhm), cielo=float(cielo), ruido=float(ruido),
                         pts=pts.round(2).tolist(), temp=float(cab.get("CCD-TEMP", 0))))
        if n % 20 == 0:
            print("analizada %d/%d  %.0fs  estrellas=%d fwhm=%.2f" % (n + 1, len(luces), time.time() - t0, len(pts), fwhm), flush=True)
            json.dump(info, open(cache, "w"))
    json.dump(info, open(cache, "w"))

    # 2) calificar y elegir referencia
    nst = np.array([x["n"] for x in info]); fw = np.array([x["fwhm"] for x in info], dtype=float)
    cie = np.array([x["cielo"] for x in info]); rui = np.array([x["ruido"] for x in info])
    med = lambda v: np.nanmedian(v)
    mad = lambda v: 1.4826 * np.nanmedian(np.abs(v - np.nanmedian(v)))
    buena = (nst > 0.5 * med(nst)) & (fw < med(fw) + 3 * mad(fw)) & (cie < med(cie) + 4 * mad(cie) + 1)
    nota = np.where(buena, nst / med(nst) / (fw / med(fw)) ** 2, 0)
    iref = int(np.argmax(nota))
    ref = np.array(info[iref]["pts"])
    print("referencia:", info[iref]["f"], "estrellas", info[iref]["n"], "fwhm %.2f" % fw[iref], flush=True)

    # 3) alinear (solo con las listas de estrellas, sin volver a leer)
    trans, pesos = {}, {}
    for i, x in enumerate(info):
        if not buena[i]:
            continue
        M, nm, err = emparejar(ref, np.array(x["pts"]))
        if M is None or nm < 15 or err > 0.8:
            buena[i] = False
            continue
        trans[x["f"]] = M
        # peso: señal/ruido (fotos nítidas y limpias cuentan más)
        pesos[x["f"]] = (1.0 / rui[i] ** 2) * (fw[iref] / fw[i]) ** 2
    wmax = max(pesos.values())
    pesos = {k: v / wmax for k, v in pesos.items()}
    print("válidas: %d de %d" % (len(trans), len(info)), flush=True)
    json.dump(dict(descartadas=[x["f"] for i, x in enumerate(info) if x["f"] not in trans],
                   pesos=pesos, referencia=info[iref]["f"]), open(os.path.join(salida, "seleccion.json"), "w"), indent=1)

    nombres = sorted(trans)
    H, W = 3840, 2160
    cielo_ref = None

    def preparada(nombre):
        luz, cab = leer_fit(os.path.join(carpeta, nombre))
        rgb = calibrar(luz, dark if dark is not None else float(cab.get("BIAS", 0)))
        al = cv2.warpAffine(rgb, trans[nombre], (W, H), flags=cv2.INTER_CUBIC,
                            borderMode=cv2.BORDER_CONSTANT, borderValue=np.nan)
        cubre = np.isfinite(al[..., 1])
        # igualar el fondo del cielo de cada foto al de la referencia (solo un desplazamiento)
        fondo = np.nanmedian(al[::8, ::8].reshape(-1, 3), axis=0)
        return al - fondo, cubre

    # 4) primera pasada: media y desviación ponderadas
    S = np.zeros((H, W, 3), np.float64); S2 = np.zeros((H, W, 3), np.float64); SW = np.zeros((H, W), np.float64)
    for n, nombre in enumerate(nombres):
        al, cubre = preparada(nombre)
        w = pesos[nombre]
        al = np.nan_to_num(al)
        S += w * al; S2 += w * al * al; SW += w * cubre
        if n % 25 == 0:
            print("pasada 1: %d/%d  %.0fs" % (n + 1, len(nombres), time.time() - t0), flush=True)
    SWc = np.maximum(SW, 1e-9)[..., None]
    media = (S / SWc).astype(np.float32)
    sigma = np.sqrt(np.maximum(S2 / SWc - media.astype(np.float64) ** 2, 0)).astype(np.float32)
    del S, S2
    sigma = np.maximum(sigma, np.median(sigma) * 0.5)

    # 5) segunda pasada: lo que se sale de media ± 3σ no vota (satélites, aviones, rayos)
    kappa = 3.0
    S = np.zeros((H, W, 3), np.float64); SW3 = np.zeros((H, W, 3), np.float64); rech = 0
    for n, nombre in enumerate(nombres):
        al, cubre = preparada(nombre)
        w = pesos[nombre]
        ok = np.isfinite(al) & (np.abs(al - media) <= kappa * sigma)
        rech += int((np.isfinite(al) & ~ok).sum())
        S += w * np.where(ok, al, 0); SW3 += w * ok
        if n % 25 == 0:
            print("pasada 2: %d/%d  %.0fs" % (n + 1, len(nombres), time.time() - t0), flush=True)
    final = np.where(SW3 > 0, S / np.maximum(SW3, 1e-9), 0).astype(np.float32)
    # igualar el fondo de los tres colores (solo desplazamiento, sin tocar las ganancias de color)
    final -= np.median(final[::8, ::8], axis=(0, 1))
    final -= np.percentile(final[::8, ::8], 0.5)
    final /= 65535.0
    planos = np.moveaxis(final, 2, 0)  # (3, alto, ancho)
    ruta = os.path.join(salida, "apilado_bruto_%d.fit" % len(nombres))
    escribir_fit(ruta, planos, {"OBJECT": "M 31", "NCOMBINE": len(nombres), "EXPTIME": 30.0,
                                 "LIVETIME": 30.0 * len(nombres), "CREATOR": "prototipo astro"})
    print("píxeles rechazados: %d (%.3f%%)" % (rech, 100 * rech / (len(nombres) * H * W * 3)))
    print("hecho:", ruta, "%.0f s" % (time.time() - t0), flush=True)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
