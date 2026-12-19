"use strict";
const T = window.__TAURI__;
const invoke = T.core.invoke;
const $ = (id) => document.getElementById(id);

// ---------------------------------------------------------------- pasos
const PASOS = [
  { id: "apilar", nombre: "Apilar", ayuda: "" },
  { id: "recortar", nombre: "Recortar bordes", ayuda: "Quita los bordes a los que llegan pocas imágenes (el telescopio mueve un poco el encuadre)." },
  { id: "fondo", nombre: "Quitar degradados", ayuda: "Quita la luz de las farolas o la Luna y el oscurecimiento de las esquinas." },
  { id: "color", nombre: "Color", ayuda: "Deja el cielo neutro y las estrellas con su color de verdad." },
  { id: "nitidez", nombre: "Nitidez (IA)", ayuda: "Afina estrellas y detalles con la IA de GraXpert. Opcional: tarda un rato." },
  { id: "ruido", nombre: "Quitar ruido (IA)", ayuda: "Quita el grano con la IA de GraXpert. Tarda unos minutos." },
  { id: "estirar", nombre: "Estirado", ayuda: "Saca a la luz lo que está oscuro sin quemar el centro de la galaxia." },
  { id: "estrellas", nombre: "Estrellas", ayuda: "Hace las estrellas más pequeñas o las quita, con StarNet2." },
  { id: "ajustes", nombre: "Retoque final", ayuda: "Brillo, contraste, saturación y curvas." },
  { id: "exportar", nombre: "Guardar", ayuda: "Guarda el resultado en JPG, TIFF o FIT." },
];
const IDX = Object.fromEntries(PASOS.map((p, i) => [p.id, i]));
// pasos que se ven al momento al mover un mando (los demás se ven al pulsar «Aplicar»)
const AL_MOMENTO = new Set(["recortar", "color", "estirar", "estrellas", "ajustes"]);

const P = {
  apilar: { origen: "carpetas", fit: "", carpeta: "", objeto: "", fuera: [], filtroGrupo: {}, paleta: "", darks: "", exigencia: "normal" },
  recortar: { auto: true, margen: 0 },
  fondo: { metodo: "ia", grado: 2, suavizado: 0, dividir: false },
  color: { auto: true, temperatura: 0, tinte: 0, verde: 0.5 },
  nitidez: { metodo: "no", fuerza: 0.5, fwhm: 4 },
  ruido: { activo: true, fuerza: 0.5 },
  estirar: { fuerza: 0, fondo: 0.2, negro: 2.8, nucleo: 0.5 },
  estrellas: { modo: "reducir", tamano: 1, intensidad: 0.8 },
  ajustes: { negro: 0, brillo: 0, contraste: 0.1, saturacion: 1.3, verde: 0.3,
    curvas: { rgb: [[0, 0], [1, 1]], r: [[0, 0], [1, 1]], g: [[0, 0], [1, 1]], b: [[0, 0], [1, 1]] } },
  exportar: { carpeta: "", nombre: "", formatos: ["jpg", "tif", "fit"], capas: false },
};

const DEF = JSON.parse(JSON.stringify(P)); // valores de partida (para reiniciar)
try {
  const g = JSON.parse(localStorage.getItem("astro-params") || "{}");
  for (const k of Object.keys(P)) if (g[k]) Object.assign(P[k], g[k]);
} catch (x) {}
// antes se ponía una carpeta por noche: ahora una sola, con todo dentro
if (!P.apilar.carpeta && Array.isArray(P.apilar.carpetas)) P.apilar.carpeta = P.apilar.carpetas.find(Boolean) || "";
delete P.apilar.carpetas;
delete P.apilar.filtros;
if (!Array.isArray(P.apilar.fuera)) P.apilar.fuera = [];
if (!P.apilar.filtroGrupo || typeof P.apilar.filtroGrupo !== "object") P.apilar.filtroGrupo = {};
const FILTROS = [["normal", "Normal (color)"], ["doble", "Doble banda (Hα + OIII)"], ["doble_s", "Doble banda (SII + OIII)"], ["ha", "Solo Hα"], ["oiii", "Solo OIII"], ["sii", "Solo SII"]];
const raiz = () => (P.apilar.carpeta || "").trim();
let explorado = null; // lo que hay en la carpeta elegida: { grupos, apilados }
let explorando = false;
// los objetos que hay dentro (si son varios, se elige uno) y los grupos del elegido
function objetos() {
  const m = new Map();
  for (const g of (explorado && explorado.grupos) || []) m.set(g.objeto, (m.get(g.objeto) || 0) + g.minutos);
  return [...m.entries()].sort((a, b) => b[1] - a[1]).map(([o]) => o);
}
function objetoElegido() {
  const os = objetos();
  if (os.length < 2) return "";
  return os.includes(P.apilar.objeto) ? P.apilar.objeto : os[0];
}
function gruposDelObjeto() {
  const o = objetoElegido();
  return ((explorado && explorado.grupos) || []).filter((g) => !o || g.objeto === o);
}
const usado = (g) => !P.apilar.fuera.includes(g.clave);
const filtroDe = (g) => P.apilar.filtroGrupo[g.clave] || g.tipo || "normal";
const fechaCorta = (f) => (f && f.length >= 10 ? `${f.slice(8, 10)}/${f.slice(5, 7)}/${f.slice(0, 4)}` : "");
const guardarParams = () => localStorage.setItem("astro-params", JSON.stringify(P));
let actual = 0;
let est = { hechos: [], hay_origen: false, modelos: {}, starnet: null, informe: null, nombre: "" };
let fueHecho = new Set();
const sucio = new Set();
let cerrado = false; // el paso activo, contraído tras terminarlo
let cuentaDark = null; // recuento de la carpeta del dark
let guardados = null;
let ocupado = false;
let vistaActual = null; // {imagen, ancho, alto}

// ---------------------------------------------------------------- utilidades
const fmt = (v, d = 2) => Number(v).toLocaleString(LOCALES[IDIOMA], { minimumFractionDigits: d, maximumFractionDigits: d });
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
function duracion(seg) {
  seg = Math.round(seg);
  if (seg < 60) return `${seg} s`;
  const m = Math.floor(seg / 60), s = seg % 60;
  if (m < 60) return `${m} min ${s} s`;
  return `${Math.floor(m / 60)} h ${m % 60} min`;
}
let ultimoAviso = null; // para contarle a la IA si algo ha salido mal
function aviso(txt, bien = false) {
  ultimoAviso = { txt: String(txt), bien, t: Date.now() };
  const a = $("aviso");
  a.textContent = tr(txt);
  a.className = "aviso" + (bien ? " bien" : "");
  a.hidden = false;
  clearTimeout(aviso.t);
  aviso.t = setTimeout(() => (a.hidden = true), bien ? 4000 : 12000);
}
$("aviso").onclick = () => ($("aviso").hidden = true);

// casillas: seleccionar todo al entrar
let _selArm = null;
document.addEventListener("focusin", (e) => {
  const t = e.target;
  if (t && t.tagName === "INPUT" && /^(text|number|search)$/i.test(t.type || "text")) {
    try { t.select(); _selArm = t; } catch (x) {}
  }
});
document.addEventListener("mouseup", (e) => { if (_selArm && e.target === _selArm) e.preventDefault(); _selArm = null; });

// ---------------------------------------------------------------- espera y progreso
let inicio = 0;
function esperar(si, fase = "Trabajando…") {
  ocupado = si;
  $("espera").hidden = !si;
  $("fase").textContent = tr(fase);
  $("barra").style.width = "0";
  $("cuenta").textContent = "";
  inicio = Date.now();
  document.querySelectorAll(".nav button").forEach((b) => (b.disabled = si));
}
let fantasma = false; // espera que no lanzó esta ventana (se recargó a mitad de un trabajo)
let ultimoProgreso = null;
T.event.listen("progreso", async (e) => {
  const p = e.payload;
  ultimoProgreso = p.fase ? p : null;
  if (!p.fase) {
    if (fantasma) { fantasma = false; esperar(false); await refrescar(); pintar(); verPaso(actual); }
    return;
  }
  if (!ocupado) { fantasma = true; esperar(true, p.fase); }
  $("fase").textContent = tr(p.fase);
  const f = p.total ? p.hecho / p.total : 0;
  $("barra").style.width = `${Math.round(f * 100)}%`;
  const seg = (Date.now() - inicio) / 1000;
  let txt = p.total > 1 ? t("{} de {}", p.hecho, p.total) + (p.fase.startsWith("Descargando") ? " MB" : "") : "";
  if (f > 0.05 && f < 1) txt += t(" · quedan unos {}", duracion((seg / f) * (1 - f)));
  $("cuenta").textContent = txt;
});
$("parar").onclick = () => invoke("parar");

// ---------------------------------------------------------------- visor
const visor = $("visor"), foto = $("foto");
function mostrar(v) {
  if (!v) return;
  salirDetalle();
  vistaActual = v;
  vistaEsPrevia = false;
  foto.src = v.imagen;
  $("vacio").hidden = true;
}
async function verPaso(i) {
  if (!est.hay_origen) { foto.removeAttribute("src"); $("vacio").hidden = false; return; }
  try { mostrar(await invoke("ver", { paso: i })); } catch (e) { /* sin imagen */ }
  // un paso que se ve al momento y aún no se ha hecho: enseñar ya cómo quedaría
  const id = PASOS[i].id;
  if (id === "color" && (!est.hechos[i] || sucio.has(i))) colorPronto();
  else if (faltaStarnet(id)) aplicar(i);
  else if (i > 0 && (!est.hechos[i] || sucio.has(i)) && (AL_MOMENTO.has(id) || (id === "fondo" && P.fondo.metodo === "poli"))) previaPronto();
}
// mantener «Antes» (un paso atrás de lo que se ve) u «Original» (el apilado) para comparar
let antesGuardado = null;
let vistaEsPrevia = false;
function botonComparar(b, modo) {
  b.onpointerdown = async (e) => {
    e.stopPropagation();
    if (!est.hay_origen) return;
    antesGuardado = foto.src;
    try {
      const v = det
        ? await invoke("detalle", { paso: actual, x: det.x, y: det.y, w: det.w, h: det.h, modo, previa: vistaEsPrevia })
        : await invoke("ver", { paso: actual, modo, previa: vistaEsPrevia });
      if (antesGuardado) foto.src = v.imagen;
    } catch (x) {}
  };
  const soltar = () => { if (antesGuardado) { foto.src = antesGuardado; antesGuardado = null; } };
  b.onpointerup = soltar;
  b.onpointerleave = soltar;
  b.ondblclick = (e) => e.stopPropagation();
}
const comparar = $("comparar");
botonComparar(comparar, "antes");
botonComparar($("original"), "original");

// tamaño real (1:1) con doble clic; se arrastra para moverse
let det = null;
function salirDetalle() {
  if (!det) return;
  det = null;
  visor.classList.remove("detalle", "arrastre");
  foto.style.cssText = "";
  if (vistaActual) foto.src = vistaActual.imagen;
}
async function pedirDetalle(cx, cy) {
  const dpr = window.devicePixelRatio || 1;
  const w = Math.round(visor.clientWidth * dpr), h = Math.round(visor.clientHeight * dpr);
  const r = await invoke("detalle", { paso: actual, x: Math.max(0, Math.round(cx - w / 2)), y: Math.max(0, Math.round(cy - h / 2)), w, h });
  det = { x: r.x, y: r.y, w, h, dpr };
  foto.src = r.imagen;
  foto.style.width = `${w / dpr}px`;
  foto.style.height = `${h / dpr}px`;
  foto.style.left = "0px";
  foto.style.top = "0px";
  visor.classList.add("detalle");
}
visor.addEventListener("dblclick", async (e) => {
  if (!vistaActual || ocupado) return;
  if (det) { salirDetalle(); return; }
  const W = vistaActual.ancho, H = vistaActual.alto;
  const vw = visor.clientWidth, vh = visor.clientHeight;
  const esc = Math.min(vw / W, vh / H);
  const ox = (vw - W * esc) / 2, oy = (vh - H * esc) / 2;
  const fx = (e.offsetX - ox) / esc, fy = (e.offsetY - oy) / esc;
  if (fx < 0 || fy < 0 || fx > W || fy > H) return;
  try { await pedirDetalle(fx, fy); } catch (x) { aviso(x); }
});
let arr = null;
visor.addEventListener("pointerdown", (e) => {
  if (!det || e.target.closest(".herr")) return;
  arr = { x: e.clientX, y: e.clientY };
  visor.classList.add("arrastre");
  visor.setPointerCapture(e.pointerId);
});
visor.addEventListener("pointermove", (e) => {
  if (!arr) return;
  foto.style.left = `${e.clientX - arr.x}px`;
  foto.style.top = `${e.clientY - arr.y}px`;
});
visor.addEventListener("pointerup", async (e) => {
  if (!arr) return;
  const dx = e.clientX - arr.x, dy = e.clientY - arr.y;
  arr = null;
  visor.classList.remove("arrastre");
  if (Math.abs(dx) + Math.abs(dy) < 3) return;
  const cx = det.x + det.w / 2 - dx * det.dpr, cy = det.y + det.h / 2 - dy * det.dpr;
  try { await pedirDetalle(cx, cy); } catch (x) { aviso(x); }
});

// ---------------------------------------------------------------- mandos
function deslizador(paso, k, rotulo, min, max, salto, dec = 2) {
  const v = P[paso][k];
  const reini = DEF[paso] && DEF[paso][k] !== undefined
    ? `<button class="reini" data-reini="${paso}.${k}" title="${t("Volver al valor de partida ({})", fmt(DEF[paso][k], dec))}">↺</button>` : "";
  return `<div class="campo"><label>${t(rotulo)}<span class="valor"><output data-o="${k}">${fmt(v, dec)}</output>${reini}</span></label>
    <input type="range" data-p="${paso}" data-k="${k}" data-dec="${dec}" min="${min}" max="${max}" step="${salto}" value="${v}"></div>`;
}
function radios(paso, k, lista) {
  return `<div class="opciones">${lista.map(([v, t]) => `<label><input type="radio" name="${paso}-${k}" data-p="${paso}" data-k="${k}" value="${v}" ${P[paso][k] === v ? "checked" : ""}> ${window.t(t)}</label>`).join("")}</div>`;
}
function marca(paso, k, rotulo) {
  return `<label class="marca"><input type="checkbox" data-p="${paso}" data-k="${k}" ${P[paso][k] ? "checked" : ""}> ${t(rotulo)}</label>`;
}
const NOMBRE_IA = { fondo: "quitar degradados", ruido: "quitar ruido", nitidez_objeto: "nitidez de galaxias y nebulosas", nitidez_estrellas: "nitidez de estrellas" };
function falta(...modelos) {
  return modelos.filter((m) => !(est.modelos && est.modelos[m])).map((m) =>
    `<p class="dato">${t("Falta la IA de {} (de GraXpert). Se descarga una sola vez.", t(NOMBRE_IA[m]))}</p>
     <div class="botones"><button class="principal" data-descargar="${m}">${t("Descargar ({} MB)", fmt(((est.megas || {})[m] || 0), 0))}</button></div>`).join("");
}

function cuerpo(id) {
  const inf = est.informe || {};
  switch (id) {
    case "apilar": {
      // o se apilan imágenes sueltas, o se abre un FIT ya apilado: nunca las dos cosas
      let h = radios("apilar", "origen", [["carpetas", "Apilar imágenes sueltas"], ["fit", "Abrir un FIT ya apilado"]]);
      if (P.apilar.origen === "fit") {
        h += `<div class="campo"><div class="fila"><input type="text" id="ruta-fit" value="${esc(P.apilar.fit)}" placeholder="${t("Fichero FIT apilado")}"><button id="abrir-fit" style="flex:none">${t("Elegir…")}</button></div></div>`;
        if (explorado && explorado.apilados.length) {
          h += `<p class="dato">${t("Ya apiladas antes: {}", explorado.apilados.map((n) => `<button class="enlace" data-abrir="${esc(n)}" title="${t("Abrir sin volver a apilar")}">${esc(n)}</button>`).join(" "))}</p>`;
        }
        if (inf.fichero && inf.abierto) h += `<div class="rotulo">${t("Resultado")}</div><p class="dato">${t("Abierto: {}", `<b>${esc(inf.fichero.split(/[\\/]/).pop())}</b>`)}${inf.usadas ? t(" ({} imágenes)", esc(inf.usadas)) : ""}</p>`;
        return h;
      }
      h += `<div class="campo"><label>${t("Carpeta de las imágenes")}</label><div class="fila"><input type="text" id="raiz" value="${esc(P.apilar.carpeta)}" placeholder="${t("La del objeto, con todo lo de dentro")}"><button id="elegir-raiz" style="flex:none">${t("Elegir…")}</button></div>
        <p class="ayuda-curva">${t("Dentro puede haber varias noches, filtros y darks, en subcarpetas: se organizan solos.")}</p></div>`;
      if (explorando) h += `<p class="dato">${t("Buscando imágenes…")}</p>`;
      else if (explorado && raiz()) {
        const os = objetos();
        if (os.length > 1) {
          h += `<div class="campo"><label>${t("Objeto")}</label><select data-obj>${os.map((o) => `<option value="${esc(o)}"${o === objetoElegido() ? " selected" : ""}>${esc(o || t("sin nombre"))}</option>`).join("")}</select></div>`;
        }
        const gs = gruposDelObjeto();
        if (!gs.length) h += `<p class="dato" style="color:var(--rojo)">${t("En esa carpeta no hay imágenes sueltas (FIT).")}</p>`;
        for (const g of gs) {
          const dark = P.apilar.darks ? "" : g.darks ? (g.sitio_dark ? t("dark de «{}»", esc(g.sitio_dark)) : g.master ? t("con su master dark") : t("con dark")) : t("sin dark");
          h += `<div class="grupo${usado(g) ? "" : " fuera"}">
            <label class="marca"><input type="checkbox" data-gu="${esc(g.clave)}"${usado(g) ? " checked" : ""}> <b>${fechaCorta(g.fecha) || t("sin fecha")}</b> · ${g.exposicion ? t("{} imágenes de {} s", `<b>${g.fotos}</b>`, fmt(g.exposicion, 0)) : t("{} imágenes", `<b>${g.fotos}</b>`)} (${duracion(g.minutos * 60)})</label>
            <div class="fila filtro"><span>${t("Filtro")}</span><select data-gf="${esc(g.clave)}" title="${g.filtro ? t("La imagen dice «{}»", esc(g.filtro)) : t("La imagen no dice qué filtro lleva")}">${FILTROS.map(([v, x]) => `<option value="${v}"${filtroDe(g) === v ? " selected" : ""}>${t(x)}</option>`).join("")}</select></div>
            <p class="sitio">${esc(g.sitio || t("(la carpeta elegida)"))}${dark ? ` · ${dark}` : ""}</p></div>`;
        }
        const us = gs.filter(usado);
        if (gs.length > 1) h += `<p class="dato">${t("En total: {} imágenes ({})", `<b>${us.reduce((a, g) => a + g.fotos, 0)}</b>`, duracion(us.reduce((a, g) => a + g.minutos, 0) * 60))}</p>`;
        const tipos = [...new Set(us.map(filtroDe))];
        if (tipos.length > 1) {
          const hayNormal = tipos.includes("normal");
          const opc = [["", "Automático"], ...(hayNormal ? [["natural", "Color natural reforzado con Hα y OIII"]] : []),
            ["hoo", "HOO: hidrógeno en rojo, oxígeno en azul verdoso"], ["sho", "SHO: paleta Hubble (dorado y azul)"]];
          h += `<div class="campo"><label>${t("Filtros distintos: se apila cada uno aparte y se juntan así")}</label>
            <select data-fp>${opc.map(([v, x]) => `<option value="${v}"${P.apilar.paleta === v ? " selected" : ""}>${t(x)}</option>`).join("")}</select></div>`;
        }
      }
      h += `<div class="campo"><label>${t("Carpeta del dark (opcional)")}</label>
        <div class="fila"><input type="text" id="carpeta-dark" value="${esc(P.apilar.darks)}" placeholder="${t("Si no, el que se encuentre dentro")}"><button id="elegir-dark" style="flex:none">${t("Elegir…")}</button>${P.apilar.darks ? `<button id="quitar-dark" style="flex:none" title="${t("No usar esta carpeta")}">×</button>` : ""}</div></div>`;
      if (P.apilar.darks && cuentaDark) {
        h += `<p class="dato">${cuentaDark.darks === 0 ? t("En esa carpeta no hay imágenes de dark") :
          cuentaDark.master ? t("Con su master dark") : cuentaDark.darks === 1 ? t("{} imagen de dark", "<b>1</b>") : t("{} imágenes de dark: se juntarán en una", `<b>${cuentaDark.darks}</b>`)}</p>`;
      }
      h += `<div class="campo"><label>${t("Exigencia con las imágenes malas")}</label>
        <select data-p="apilar" data-k="exigencia">
          <option value="permisiva">${t("Permisiva: usa casi todas")}</option>
          <option value="normal">${t("Normal")}</option>
          <option value="estricta">${t("Estricta: solo las mejores")}</option>
        </select></div>
        <div class="botones"><button class="principal" id="hacer-apilar">${t("Apilar")}</button></div>`;
      if (inf.fichero && !inf.abierto) {
        h += `<div class="rotulo">${t("Resultado")}</div>`;
        if (inf.abierto) h += `<p class="dato">${t("Abierto: {}", `<b>${esc(inf.fichero.split(/[\\/]/).pop())}</b>`)}${inf.usadas ? t(" ({} imágenes)", esc(inf.usadas)) : ""}</p>`;
        else {
          if (inf.filtros) h += `<p class="dato">${t("Filtros: {}", `<b>${esc(trFiltros(inf.filtros))}</b>`)}</p>`;
          h += `<p class="dato">${t("Usadas {} de {} imágenes", `<b>${inf.usadas}</b>`, inf.total)}${inf.sesiones > 1 ? t(" de {} noches", inf.sesiones) : ""} · ${t("{} de exposición", `<b>${duracion(inf.minutos * 60)}</b>`)}<br>
            ${t("Estrellas de {} px", fmt(inf.fwhm, 1))} · ${t("{} % de puntos apartados (satélites, aviones)", fmt(inf.rechazados_pct, 2))}<br>
            ${t("Hecho en {}", duracion(inf.segundos))} · ${t("guardado como {}", `<b>${esc(inf.fichero.split(/[\\/]/).pop())}</b>`)}</p>`;
          if (inf.descartadas && inf.descartadas.length)
            h += `<details><summary>${t("{} imágenes descartadas", inf.descartadas.length)}</summary><ul>${inf.descartadas.map(([n, m]) => `<li>${esc(n)}: ${esc(tr(m))}</li>`).join("")}</ul></details>`;
        }
      }
      return h;
    }
    case "recortar":
      return marca("recortar", "auto", "Quitar solo los bordes con pocas imágenes") + deslizador("recortar", "margen", "Recortar además (%)", 0, 15, 0.5, 1);
    case "fondo": {
      let h = radios("fondo", "metodo", [["ia", "Con IA (GraXpert), recomendado"], ["poli", "Clásico (curva suave)"], ["no", "No tocar"]]);
      if (P.fondo.metodo === "ia") h += falta("fondo") + deslizador("fondo", "suavizado", "Suavizado", 0, 1, 0.05);
      if (P.fondo.metodo === "poli") h += deslizador("fondo", "grado", "Complejidad de la curva", 1, 4, 1, 0);
      if (P.fondo.metodo !== "no") h += marca("fondo", "dividir", "Corregir esquinas oscuras (viñeteo) en vez de luz");
      return h;
    }
    case "color":
      return marca("color", "auto", "Estrellas blancas de media (automático)") +
        deslizador("color", "temperatura", "Temperatura: más azul ← → más cálido", -1, 1, 0.05) +
        deslizador("color", "tinte", "Tinte: más verde ← → más magenta", -1, 1, 0.05) +
        deslizador("color", "verde", "Quitar tono verde", 0, 1, 0.05);
    case "nitidez": {
      let h = radios("nitidez", "metodo", [["no", "No"], ["estrellas", "Solo estrellas"], ["objeto", "Galaxia o nebulosa"], ["ambos", "Las dos cosas"]]);
      if (P.nitidez.metodo !== "no") {
        if (!P.nitidez._fwhm && inf.fwhm) { P.nitidez.fwhm = Math.round(inf.fwhm * 10) / 10; P.nitidez._fwhm = 1; }
        const m = P.nitidez.metodo;
        h += falta(...(m === "ambos" ? ["nitidez_estrellas", "nitidez_objeto"] : [m === "estrellas" ? "nitidez_estrellas" : "nitidez_objeto"])) +
          deslizador("nitidez", "fuerza", "Fuerza", 0, 1, 0.05) + deslizador("nitidez", "fwhm", "Tamaño de las estrellas (px)", 1, 10, 0.1, 1);
        h += `<p class="dato">${t("El cambio es fino: se ve a tamaño real (doble clic en la imagen) manteniendo pulsado «Antes».")}</p>`;
      }
      return h;
    }
    case "ruido":
      return falta("ruido") + marca("ruido", "activo", "Quitar ruido") + deslizador("ruido", "fuerza", "Fuerza", 0, 1, 0.05);
    case "estirar":
      return deslizador("estirar", "fondo", "Brillo del cielo", 0.05, 0.4, 0.01) +
        deslizador("estirar", "fuerza", "Más color en las estrellas", 0, 300, 5, 0) +
        deslizador("estirar", "nucleo", "Proteger el centro brillante", 0, 1, 0.05) +
        deslizador("estirar", "negro", "Corte del negro", 1, 5, 0.1, 1);
    case "estrellas": {
      let h = est.starnet
        ? `<p class="dato">${t("StarNet2 {} instalado.", `<b>${esc(est.starnet.version || "")}</b>`)}</p>`
        : `<p class="dato" style="color:var(--rojo)">${t("StarNet2 no está instalado. Se descarga de su web oficial y se instala aparte, con su licencia.")}</p>
           <div class="botones"><button id="instalar-sn">${t("Instalar StarNet2")}</button><button id="comprobar-sn">${t("Comprobar")}</button></div>`;
      h += radios("estrellas", "modo", [["igual", "Dejarlas como están"], ["reducir", "Más pequeñas y suaves"], ["quitar", "Quitarlas"]]);
      if (P.estrellas.modo === "reducir")
        h += deslizador("estrellas", "tamano", "Encoger (px)", 0, 4, 0.1, 1) + deslizador("estrellas", "intensidad", "Brillo de las estrellas", 0, 1.5, 0.05);
      return h;
    }
    case "ajustes":
      return deslizador("ajustes", "brillo", "Brillo", -1, 1, 0.02) + deslizador("ajustes", "contraste", "Contraste", -1, 1, 0.02) +
        deslizador("ajustes", "saturacion", "Saturación", 0, 3, 0.05) + deslizador("ajustes", "negro", "Negro", 0, 0.3, 0.005, 3) +
        editorCurvas();
    case "exportar": {
      const e = P.exportar;
      if (!e.carpeta && inf.fichero) e.carpeta = inf.fichero.replace(/[\\/][^\\/]*$/, "");
      if (!e.nombre) e.nombre = `${(est.nombre || "astro").replace(/\s+/g, "")}_${new Date().toISOString().slice(0, 10)}`;
      const f = (v, x) => `<label><input type="checkbox" data-fmt="${v}" ${e.formatos.includes(v) ? "checked" : ""}> ${t(x)}</label>`;
      let h = `<div class="campo"><label>${t("Carpeta")}</label><div class="fila"><input type="text" id="exp-carpeta" value="${esc(e.carpeta)}"><button id="exp-elegir" style="flex:none">${t("Elegir…")}</button></div></div>
        <div class="campo"><label>${t("Nombre")}</label><input type="text" id="exp-nombre" value="${esc(e.nombre)}"></div>
        <div class="opciones">${f("jpg", "JPG (para ver y compartir)")}${f("tif", "TIFF de 16 bits (para retocar)")}${f("png", "PNG")}${f("fit", "FIT (datos completos)")}</div>`;
      if (P.estrellas.modo !== "igual") h += marca("exportar", "capas", "Guardar también «sin estrellas» y «solo estrellas»");
      h += `<div class="botones"><button class="principal" id="guardar">${t("Guardar")}</button></div>`;
      if (guardados) h += `<div class="rotulo">${t("Guardado")}</div><div class="lista-hechos">${guardados.map((g) => esc(g.split(/[\\/]/).pop())).join("<br>")}</div>
        <div class="botones"><button id="abrir-carpeta">${t("Abrir la carpeta")}</button></div>`;
      return h;
    }
  }
  return "";
}

function pintar() {
  const ol = $("pasos");
  ol.innerHTML = PASOS.map((p, i) => {
    const hecho = i === 0 ? est.hay_origen : !!est.hechos[i];
    const rehacer = !hecho && fueHecho.has(i);
    const estado = rehacer ? t("rehacer") : "";
    return `<li class="${i === actual ? "activo" : ""} ${i === actual && cerrado ? "cerrado" : ""} ${hecho ? "hecho" : ""}" data-i="${i}">
      <div class="titulo"><span class="num"><span>${i + 1}</span></span>${t(p.nombre)}<span class="estado">${estado}</span></div>
      <div class="cuerpo">${i === actual && !cerrado ? `${p.ayuda ? `<p class="ayuda">${t(p.ayuda)}</p>` : ""}${cuerpo(p.id)}${botonAplicar(p.id)}` : ""}</div></li>`;
  }).join("");
  $("objeto").textContent = est.nombre ? t("Objeto: {}", est.nombre) : "";
  $("atras").disabled = actual === 0 || ocupado;
  $("siguiente").textContent = actual === PASOS.length - 1 ? t("Terminado") : t("Siguiente ›");
  $("siguiente").disabled = actual === PASOS.length - 1 || ocupado;
  enlazar();
}
function botonAplicar(id) {
  if (id === "apilar" || id === "exportar" || id === "color") return "";
  return `<div class="botones"><button id="aplicar">${t("Aplicar")}</button></div>`;
}

function enlazar() {
  document.querySelectorAll("#pasos .titulo").forEach((t) => (t.onclick = () => {
    const i = +t.parentElement.dataset.i;
    if (i === actual) { if (!ocupado) { cerrado = !cerrado; pintar(); } } else irA(i);
  }));
  document.querySelectorAll("[data-p][data-k]").forEach((el) => {
    const { p, k } = el.dataset;
    if (el.tagName === "SELECT") el.value = P[p][k];
    const cambio = () => {
      let v = el.type === "checkbox" ? el.checked : el.type === "range" ? parseFloat(el.value) : el.value;
      P[p][k] = v;
      sucio.add(IDX[p]);
      guardarParams();
      const o = el.closest(".campo")?.querySelector(`output[data-o="${k}"]`);
      if (o) o.textContent = fmt(v, +el.dataset.dec);
      if (el.type === "radio" || el.type === "checkbox") pintar();
      if (p === "color") colorPronto();
      else if (faltaStarnet(p)) aplicar(IDX.estrellas);
      else if (AL_MOMENTO.has(p) || (p === "fondo" && P.fondo.metodo === "poli")) previaPronto();
    };
    el.addEventListener(el.type === "range" ? "input" : "change", cambio);
  });
  document.querySelectorAll("[data-fmt]").forEach((el) => (el.onchange = () => {
    const f = P.exportar.formatos, v = el.dataset.fmt;
    if (el.checked && !f.includes(v)) f.push(v);
    if (!el.checked) P.exportar.formatos = f.filter((x) => x !== v);
  }));
  document.querySelectorAll("[data-reini]").forEach((b) => (b.onclick = (e) => {
    e.preventDefault();
    const [p, k] = b.dataset.reini.split(".");
    P[p][k] = DEF[p][k];
    sucio.add(IDX[p]);
    guardarParams();
    pintar();
    if (p === "color") colorPronto();
    else if (AL_MOMENTO.has(p) || (p === "fondo" && P.fondo.metodo === "poli")) previaPronto();
  }));
  const rz = $("raiz");
  if (rz) rz.onchange = () => { P.apilar.carpeta = rz.value.trim(); P.apilar.fuera = []; P.apilar.filtroGrupo = {}; P.apilar.objeto = ""; guardarParams(); explorarCarpeta(); };
  const ob = document.querySelector("[data-obj]");
  if (ob) ob.onchange = () => { P.apilar.objeto = ob.value; guardarParams(); pintar(); };
  document.querySelectorAll("[data-gu]").forEach((el) => (el.onchange = () => {
    const k = el.dataset.gu;
    P.apilar.fuera = P.apilar.fuera.filter((x) => x !== k);
    if (!el.checked) P.apilar.fuera.push(k);
    guardarParams(); pintar();
  }));
  document.querySelectorAll("[data-gf]").forEach((el) => (el.onchange = () => {
    P.apilar.filtroGrupo[el.dataset.gf] = el.value; sucio.add(0); guardarParams(); pintar();
  }));
  const fp = document.querySelector("[data-fp]");
  if (fp) fp.onchange = () => { P.apilar.paleta = fp.value; sucio.add(0); guardarParams(); };
  const on = (id, fn) => { const b = $(id); if (b) b.onclick = fn; };
  on("elegir-raiz", elegirCarpeta);
  on("aplicar", () => aplicar(actual, true));
  on("elegir-dark", elegirDark);
  on("quitar-dark", () => { P.apilar.darks = ""; cuentaDark = null; guardarParams(); pintar(); });
  const cd = $("carpeta-dark");
  if (cd) cd.onchange = () => { P.apilar.darks = cd.value.trim(); guardarParams(); contarDark(); };
  on("hacer-apilar", hacerApilar);
  on("abrir-fit", () => abrirFit());
  const rf = $("ruta-fit"); if (rf) rf.onchange = () => { const v = rf.value.trim(); if (v) abrirFit(v); };
  document.querySelectorAll("[data-abrir]").forEach((b) => (b.onclick = () => { const c = raiz().replace(/[\\/]+$/, ""); abrirFit(c + (c.includes("\\") ? "\\" : "/") + b.dataset.abrir); }));
  on("instalar-sn", instalarStarnet);
  document.querySelectorAll("[data-descargar]").forEach((b) => (b.onclick = () => descargarIA(b.dataset.descargar)));
  on("comprobar-sn", async () => { await refrescar(); pintar(); });
  on("guardar", guardar);
  on("exp-elegir", async () => {
    const r = await T.dialog.open({ directory: true, defaultPath: P.exportar.carpeta || undefined });
    if (r) { P.exportar.carpeta = r; pintar(); }
  });
  on("abrir-carpeta", () => invoke("mostrar_carpeta", { ruta: P.exportar.carpeta }));
  enlazarCurva();
  const ec = $("exp-carpeta"); if (ec) ec.onchange = () => (P.exportar.carpeta = ec.value.trim());
  const en = $("exp-nombre"); if (en) en.onchange = () => (P.exportar.nombre = en.value.trim());
}

// ---------------------------------------------------------------- curvas (retoque final)
let canalCurva = "rgb";
const COLOR_CURVA = { rgb: "#e6edf3", r: "#e5534b", g: "#3fb950", b: "#539bf5" };
function editorCurvas() {
  const c = P.ajustes.curvas;
  if (!c || !c.rgb) P.ajustes.curvas = JSON.parse(JSON.stringify(DEF.ajustes.curvas));
  const bot = (k, n) => `<button class="canal${canalCurva === k ? " activo" : ""}" data-canal="${k}" style="--c:${COLOR_CURVA[k]}">${n}</button>`;
  return `<div class="campo curvas"><label>${t("Curvas")}<span class="valor"><button class="reini" id="curva-reini" title="${t("Volver a la recta")}">↺</button></span></label>
    <div class="canales">${bot("rgb", "RGB")}${bot("r", "R")}${bot("g", "G")}${bot("b", "B")}</div>
    <canvas id="curva" width="300" height="300"></canvas>
    <p class="ayuda-curva">${t("Clic para añadir un punto y arrástralo; doble clic lo quita.")}</p></div>`;
}
// la misma curva que dibuja el programa (cúbica monótona, sin ondular)
function evalCurva(pts) {
  const p = pts.slice().sort((a, b) => a[0] - b[0]);
  const n = p.length;
  const d = [], m = new Array(n).fill(0);
  for (let i = 0; i < n - 1; i++) d.push((p[i + 1][1] - p[i][1]) / Math.max(p[i + 1][0] - p[i][0], 1e-6));
  m[0] = d[0]; m[n - 1] = d[n - 2];
  for (let i = 1; i < n - 1; i++) m[i] = d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2;
  for (let i = 0; i < n - 1; i++) {
    if (Math.abs(d[i]) < 1e-9) { m[i] = 0; m[i + 1] = 0; continue; }
    const a = m[i] / d[i], b = m[i + 1] / d[i], s = a * a + b * b;
    if (s > 9) { const k = 3 / Math.sqrt(s); m[i] = k * a * d[i]; m[i + 1] = k * b * d[i]; }
  }
  return (x) => {
    if (x <= p[0][0]) return p[0][1];
    if (x >= p[n - 1][0]) return p[n - 1][1];
    let k = 0;
    while (k < n - 2 && x > p[k + 1][0]) k++;
    const h = p[k + 1][0] - p[k][0], u = (x - p[k][0]) / h, u2 = u * u, u3 = u2 * u;
    const y = (2 * u3 - 3 * u2 + 1) * p[k][1] + (u3 - 2 * u2 + u) * h * m[k] + (-2 * u3 + 3 * u2) * p[k + 1][1] + (u3 - u2) * h * m[k + 1];
    return Math.min(1, Math.max(0, y));
  };
}
function dibujarCurva() {
  const cv = $("curva");
  if (!cv) return;
  const g = cv.getContext("2d"), W = cv.width, H = cv.height;
  g.clearRect(0, 0, W, H);
  g.strokeStyle = "#2a3038"; g.lineWidth = 1;
  for (let i = 1; i < 4; i++) {
    g.beginPath(); g.moveTo((i * W) / 4, 0); g.lineTo((i * W) / 4, H); g.stroke();
    g.beginPath(); g.moveTo(0, (i * H) / 4); g.lineTo(W, (i * H) / 4); g.stroke();
  }
  g.strokeStyle = "#3a424c"; g.beginPath(); g.moveTo(0, H); g.lineTo(W, 0); g.stroke();
  // las de los otros canales, tenues
  for (const k of ["rgb", "r", "g", "b"]) {
    const pts = P.ajustes.curvas[k];
    const f = evalCurva(pts);
    g.strokeStyle = COLOR_CURVA[k];
    g.globalAlpha = k === canalCurva ? 1 : 0.25;
    g.lineWidth = k === canalCurva ? 2 : 1;
    g.beginPath();
    for (let x = 0; x <= W; x += 2) { const y = H - f(x / W) * H; x ? g.lineTo(x, y) : g.moveTo(x, y); }
    g.stroke();
  }
  g.globalAlpha = 1;
  g.fillStyle = COLOR_CURVA[canalCurva];
  for (const [x, y] of P.ajustes.curvas[canalCurva]) { g.beginPath(); g.arc(x * W, H - y * H, 5, 0, 7); g.fill(); }
}
function enlazarCurva() {
  const cv = $("curva");
  if (!cv) return;
  dibujarCurva();
  const cambiado = () => { sucio.add(IDX.ajustes); guardarParams(); dibujarCurva(); previaPronto(); };
  const pos = (e) => { const r = cv.getBoundingClientRect(); return [Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), Math.min(1, Math.max(0, 1 - (e.clientY - r.top) / r.height))]; };
  const cerca = (pts, q) => {
    const r = cv.getBoundingClientRect(), tol = 10 / r.width;
    let mejor = -1, dm = tol;
    pts.forEach(([x, y], i) => { const d = Math.hypot(x - q[0], y - q[1]); if (d < dm) { dm = d; mejor = i; } });
    return mejor;
  };
  let arrastre = -1;
  cv.onpointerdown = (e) => {
    const pts = P.ajustes.curvas[canalCurva], q = pos(e);
    let i = cerca(pts, q);
    if (i < 0) { pts.push(q); pts.sort((a, b) => a[0] - b[0]); i = pts.indexOf(q); }
    arrastre = i;
    cv.setPointerCapture(e.pointerId);
    cambiado();
  };
  cv.onpointermove = (e) => {
    if (arrastre < 0) return;
    const pts = P.ajustes.curvas[canalCurva];
    let [x, y] = pos(e);
    const ult = pts.length - 1;
    if (arrastre === 0) x = 0;                         // los extremos solo suben y bajan
    else if (arrastre === ult) x = 1;
    else x = Math.min(pts[arrastre + 1][0] - 0.01, Math.max(pts[arrastre - 1][0] + 0.01, x));
    pts[arrastre] = [x, y];
    cambiado();
  };
  cv.onpointerup = () => { arrastre = -1; };
  cv.ondblclick = (e) => {
    e.stopPropagation();
    const pts = P.ajustes.curvas[canalCurva], i = cerca(pts, pos(e));
    if (i > 0 && i < pts.length - 1) { pts.splice(i, 1); cambiado(); }
  };
  document.querySelectorAll("[data-canal]").forEach((b) => (b.onclick = () => { canalCurva = b.dataset.canal; pintar(); }));
  const ri = $("curva-reini");
  if (ri) ri.onclick = (e) => { e.preventDefault(); P.ajustes.curvas[canalCurva] = [[0, 0], [1, 1]]; cambiado(); };
}

// ---------------------------------------------------------------- acciones
async function refrescar() {
  est = await invoke("estado");
  est.hechos.forEach((h, i) => { if (h) fueHecho.add(i); });
  if (est.hay_origen) fueHecho.add(0);
}

async function irA(i) {
  if (ocupado || i < 0 || i >= PASOS.length) return;
  actual = i;
  cerrado = false;
  sessionStorage.setItem("astro-paso", i);
  pintar();
  await verPaso(i);
}

let previaN = 0, previaT = null, previaPend = false;
function previaPronto() {
  clearTimeout(previaT);
  previaPend = true;
  previaT = setTimeout(previaYa, 90);
}
async function previaYa() {
  clearTimeout(previaT);
  const n = ++previaN;
  try {
    if (!est.hay_origen || ocupado) return;
    const v = await invoke("previa", { paso: actual, params: P[PASOS[actual].id], estirado: P.estirar });
    if (n === previaN && !ocupado) { mostrar(v); vistaEsPrevia = true; }
    if (v.reestirado) { await refrescar(); pintar(); } // el Estirado se ha hecho solo: su ✓ y lo de después
  } catch (e) { /* se verá al aplicar */ } finally { if (n === previaN) previaPend = false; }
}

// Estrellas: StarNet2 se pasa nada más entrar (tarda un poco); luego los mandos se ven al momento
function faltaStarnet(id) {
  return id === "estrellas" && P.estrellas.modo !== "igual" && est.hay_origen && est.starnet && !est.starnet_listo && !ocupado;
}

// el color se aplica a la imagen entera al mover un mando: tarda muy poco
let colorT = null, colorN = 0, colorPend = false;
function colorPronto() {
  clearTimeout(colorT);
  colorPend = true;
  colorT = setTimeout(colorYa, 120);
}
async function colorYa() {
  clearTimeout(colorT);
  const n = ++colorN;
  try {
    if (!est.hay_origen || ocupado || PASOS[actual].id !== "color") return;
    const v = await invoke("aplicar", { paso: IDX.color, params: P.color, estirado: P.estirar });
    if (n !== colorN) return;
    sucio.delete(IDX.color);
    await refrescar();
    mostrar(v);
    pintarMarcas();
  } catch (e) { aviso(e); } finally { if (n === colorN) colorPend = false; }
}
// solo los círculos de hecho / rehacer, sin rehacer los mandos (para no cortar el arrastre)
function pintarMarcas() {
  document.querySelectorAll("#pasos > li").forEach((li) => {
    const i = +li.dataset.i;
    const hecho = i === 0 ? est.hay_origen : !!est.hechos[i];
    li.classList.toggle("hecho", hecho);
    li.querySelector(".estado").textContent = !hecho && fueHecho.has(i) ? t("rehacer") : "";
  });
}

async function aplicar(i, contraer = false) {
  const id = PASOS[i].id;
  if (!est.hay_origen) { aviso("Primero apila las imágenes o abre un apilado."); return false; }
  const lentos = { fondo: "Quitando degradados", nitidez: "Dando nitidez con IA", ruido: "Quitando ruido con IA", estrellas: "Quitando estrellas con StarNet2", color: "Calibrando el color" };
  const nada = (id === "nitidez" && P.nitidez.metodo === "no") || (id === "ruido" && !P.ruido.activo) ||
    (id === "fondo" && P.fondo.metodo !== "ia") || (id === "estrellas" && P.estrellas.modo === "igual");
  esperar(true, (!nada && lentos[id]) || "Aplicando…"); // esperar() lo traduce
  try {
    const v = await invoke("aplicar", { paso: i, params: P[id], estirado: P.estirar });
    sucio.delete(i);
    await refrescar();
    mostrar(v);
    if (contraer) cerrado = true;
    return true;
  } catch (e) {
    aviso(e);
    return false;
  } finally {
    esperar(false);
    pintar();
  }
}

async function siguiente() {
  if (ocupado) return;
  const id = PASOS[actual].id;
  if (id === "apilar") {
    if (!est.hay_origen) { aviso("Primero pulsa «Apilar» o abre un apilado."); return; }
  } else if (id !== "exportar" && (!est.hechos[actual] || sucio.has(actual))) {
    if (!(await aplicar(actual))) return;
  }
  irA(actual + 1);
}

async function elegirCarpeta() {
  const r = await T.dialog.open({ directory: true, defaultPath: raiz() || undefined });
  if (!r) return;
  P.apilar.carpeta = r;
  P.apilar.fuera = [];
  P.apilar.filtroGrupo = {};
  P.apilar.objeto = "";
  guardarParams();
  await explorarCarpeta();
}
// recorre la carpeta elegida y todo lo de dentro (puede tardar unos segundos si hay muchas imágenes)
let explorarN = 0;
async function explorarCarpeta() {
  const n = ++explorarN;
  explorado = null;
  if (!raiz()) { pintar(); return; }
  explorando = true;
  pintar();
  try {
    const r = await invoke("explorar", { carpeta: raiz() });
    if (n === explorarN) explorado = r;
  } catch (e) { if (n === explorarN) aviso(e); }
  if (n === explorarN) { explorando = false; pintar(); }
}
async function elegirDark() {
  const r = await T.dialog.open({ directory: true, defaultPath: P.apilar.darks || raiz() || undefined });
  if (r) { P.apilar.darks = r; guardarParams(); await contarDark(); }
}
async function contarDark() {
  cuentaDark = null;
  if (P.apilar.darks) {
    try { cuentaDark = await invoke("contar_darks", { carpeta: P.apilar.darks }); } catch (e) { aviso(e); }
  }
  pintar();
}
async function hacerApilar() {
  if (!raiz()) { aviso("Elige primero la carpeta de las imágenes sueltas."); return; }
  const gs = gruposDelObjeto().filter(usado);
  if (explorado && !gs.length) { aviso("Marca al menos un grupo de imágenes."); return; }
  esperar(true, "Preparando…");
  try {
    const filtro_grupo = {};
    for (const g of gs) filtro_grupo[g.clave] = filtroDe(g);
    const r = await invoke("apilar", { raiz: raiz(), objeto: objetoElegido() || null, fuera: P.apilar.fuera, filtro_grupo, paleta: P.apilar.paleta || null, darks: P.apilar.darks || null, exigencia: P.apilar.exigencia });
    fueHecho = new Set();
    await refrescar();
    mostrar(r.vista);
    cerrado = true;
    aviso(t("Apilado: {} de {} imágenes.", r.informe.usadas, r.informe.total), true);
  } catch (e) { aviso(e); } finally { esperar(false); pintar(); }
}
async function abrirFit(ruta) {
  const r = typeof ruta === "string" ? ruta : await T.dialog.open({ filters: [{ name: "FIT", extensions: ["fit", "fits", "fts"] }], defaultPath: P.apilar.fit || raiz() || undefined });
  if (!r) return;
  P.apilar.origen = "fit";
  P.apilar.fit = r;
  guardarParams();
  esperar(true, "Abriendo…");
  try {
    const v = await invoke("abrir", { ruta: r });
    fueHecho = new Set();
    await refrescar();
    mostrar(v.vista);
    cerrado = true;
  } catch (e) { aviso(e); } finally { esperar(false); pintar(); }
}
async function descargarIA(m) {
  esperar(true, "Descargando la IA de GraXpert");
  try {
    await invoke("descargar_ia", { modelo: m });
    aviso(t("Ya está la IA de {}.", t(NOMBRE_IA[m])), true);
  } catch (e) { aviso(e); } finally { esperar(false); await refrescar(); pintar(); }
}
async function instalarStarnet() {
  esperar(true, "Descargando StarNet2 de su web oficial");
  try {
    await invoke("instalar_starnet");
    aviso("Se ha abierto el instalador de StarNet2. Acepta su licencia, termina la instalación y pulsa «Comprobar».", true);
  } catch (e) { aviso(e); } finally { esperar(false); pintar(); }
}
async function guardar() {
  const e = P.exportar;
  e.carpeta = $("exp-carpeta").value.trim();
  e.nombre = $("exp-nombre").value.trim() || "astro";
  if (!e.formatos.length) { aviso("Marca al menos un formato."); return; }
  esperar(true, "Guardando…");
  try {
    guardados = await invoke("exportar", { carpeta: e.carpeta, nombre: e.nombre, formatos: e.formatos, capas: !!e.capas });
    aviso(t("Guardado: {} fichero(s).", guardados.length), true);
  } catch (x) { aviso(x); } finally { esperar(false); pintar(); }
}

async function empezarDeNuevo() {
  if (ocupado) return;
  const si = await T.dialog.ask(t("Se olvida la imagen y todos los pasos hechos. Lo que ya está guardado en disco (el apilado y lo exportado) no se borra."),
    { title: t("Empezar de nuevo"), kind: "warning", okLabel: t("Empezar de nuevo"), cancelLabel: t("Cancelar") });
  if (!si) return;
  await invoke("reiniciar");
  // todo como al abrir el programa por primera vez: también las carpetas del paso Apilar
  for (const k of Object.keys(P)) P[k] = JSON.parse(JSON.stringify(DEF[k]));
  guardarParams();
  fueHecho = new Set();
  sucio.clear();
  guardados = null;
  vistaActual = null;
  antesGuardado = null;
  explorado = null;
  cuentaDark = null;
  salirDetalle();
  foto.removeAttribute("src");
  $("vacio").hidden = false;
  await refrescar();
  actual = 0;
  cerrado = false;
  sessionStorage.setItem("astro-paso", 0);
  pintar();
  verPaso(0);
}
$("reiniciar").onclick = empezarDeNuevo;

// ---------------------------------------------------------------- teclado y arranque
$("atras").onclick = () => irA(actual - 1);
$("siguiente").onclick = siguiente;
document.addEventListener("keydown", (e) => {
  const t = e.target;
  if (t && (t.tagName === "INPUT" || t.tagName === "SELECT" || t.tagName === "TEXTAREA")) return;
  if (e.key === "ArrowUp") { e.preventDefault(); irA(actual - 1); }
  if (e.key === "ArrowDown") { e.preventDefault(); irA(actual + 1); }
  if (e.key === "Escape") salirDetalle();
});

// ---------------------------------------------------------------- idioma
function textosFijos() {
  document.documentElement.lang = IDIOMA;
  const pon = (id, txt, titulo) => { const e = $(id); if (txt != null) e.innerHTML = txt; if (titulo) e.title = titulo; };
  pon("atras", t("‹ Atrás"), t("Paso anterior (flecha arriba)"));
  pon("siguiente", null, t("Aplica este paso y pasa al siguiente (flecha abajo)"));
  pon("reiniciar", t("Empezar de nuevo"), t("Olvida la imagen y los pasos hechos para empezar con otra"));
  pon("vacio-texto", t("Elige la carpeta con las imágenes de un objeto<br>(las imágenes sueltas, sin apilar) y pulsa <b>Apilar</b>."));
  pon("comparar", t("Antes"), t("Mantén pulsado para ver la imagen un paso atrás"));
  pon("original", t("Original"), t("Mantén pulsado para ver la imagen recién apilada"));
  pon("pista", t("Doble clic: ver a tamaño real"));
  pon("parar", t("Parar"));
  pon("rotulo-idioma", t("Idioma"));
  const sel = $("idioma");
  sel.innerHTML = Object.entries(LENGUAS).map(([c, n]) => `<option value="${c}"${c === IDIOMA ? " selected" : ""}>${n}</option>`).join("");
}
// Elegido aquí > el del instalador (si es nuevo) > el de Windows; si no es uno de los cinco, inglés
async function elegirIdioma() {
  let inst = null;
  try { inst = await invoke("idioma_instalado"); } catch (x) {}
  const visto = localStorage.getItem("astro-idioma-instalador");
  let ok = localStorage.getItem("astro-idioma");
  if (inst && inst !== visto) { ok = inst; localStorage.setItem("astro-idioma-instalador", inst); localStorage.setItem("astro-idioma", inst); }
  if (!ok) ok = (navigator.language || "es").slice(0, 2).toLowerCase();
  IDIOMA = LENGUAS[ok] ? ok : "en";
}
$("idioma").onchange = (e) => {
  IDIOMA = e.target.value;
  localStorage.setItem("astro-idioma", IDIOMA);
  textosFijos();
  pintar();
};

// ---------------------------------------------------------------- una IA maneja Astro (MCP: src-tauri/src/mcp.rs)
// Cada orden se hace con los mismos botones y mandos que usa el usuario, para que vea lo que hace la IA.
const MANDOS = {
  recortar: { auto: "si", margen: [0, 15] },
  fondo: { metodo: ["ia", "poli", "no"], suavizado: [0, 1], grado: [1, 4, 1], dividir: "si" },
  color: { auto: "si", temperatura: [-1, 1], tinte: [-1, 1], verde: [0, 1] },
  nitidez: { metodo: ["no", "estrellas", "objeto", "ambos"], fuerza: [0, 1], fwhm: [1, 10] },
  ruido: { activo: "si", fuerza: [0, 1] },
  estirar: { fondo: [0.05, 0.4], fuerza: [0, 300], nucleo: [0, 1], negro: [1, 5] },
  estrellas: { modo: ["igual", "reducir", "quitar"], tamano: [0, 4], intensidad: [0, 1.5] },
  ajustes: { brillo: [-1, 1], contraste: [-1, 1], saturacion: [0, 3], negro: [0, 0.3], curvas: "curvas" },
};
const dormir = (ms) => new Promise((r) => setTimeout(r, ms));
const libre = () => !ocupado && !previaPend && !colorPend && !explorando;
async function esperaLibre(ms) {
  const fin = Date.now() + ms;
  await dormir(30);
  while (!libre() && Date.now() < fin) await dormir(200);
  return libre();
}
const hastaLibre = async () => { while (!libre()) await dormir(200); };
const comoVa = () => (ultimoProgreso ? ultimoProgreso.fase + (ultimoProgreso.total > 1 ? ` (${ultimoProgreso.hecho} de ${ultimoProgreso.total})` : "") : "trabajando");
const errorDesde = (t0) => (ultimoAviso && !ultimoAviso.bien && ultimoAviso.t >= t0 ? ultimoAviso.txt : null);
// la imagen, más pequeña: basta para decidir y la IA la recibe antes
function reducida(src, lado = 1200) {
  return new Promise((ok, mal) => {
    const im = new Image();
    im.onload = () => {
      const f = Math.min(1, lado / Math.max(im.naturalWidth, im.naturalHeight));
      const c = document.createElement("canvas");
      c.width = Math.round(im.naturalWidth * f);
      c.height = Math.round(im.naturalHeight * f);
      c.getContext("2d").drawImage(im, 0, 0, c.width, c.height);
      ok(c.toDataURL("image/jpeg", 0.85).split(",")[1]);
    };
    im.onerror = () => mal("No se puede leer la imagen.");
    im.src = src;
  });
}
const imagenVista = async () => (vistaActual ? reducida(vistaActual.imagen) : undefined);
const conImagen = (texto) => async () => ({ texto, imagen: await imagenVista() });
// lo que tarda más de 45 s sigue trabajando: la IA pregunta luego con «esperar»
let ultimoTrabajo = 0;
async function trabajo(prom, alAcabar) {
  const t0 = (ultimoTrabajo = Date.now());
  const acabado = await Promise.race([prom.then(() => true), dormir(45000).then(() => false)]);
  if (!acabado) return { texto: `Sigue trabajando: ${comoVa()}. Llama a «esperar».` };
  const e = errorDesde(t0);
  if (e) throw e;
  return alAcabar ? alAcabar() : { texto: "Hecho." };
}
function estadoIA() {
  return {
    paso_actual: PASOS[actual].id,
    pasos: PASOS.map((p, i) => ({ paso: p.id, nombre: p.nombre, hecho: i === 0 ? est.hay_origen : !!est.hechos[i], cambiado_sin_aplicar: sucio.has(i) || undefined })),
    hay_imagen: est.hay_origen,
    tamano: vistaActual ? `${vistaActual.ancho} × ${vistaActual.alto}` : null,
    objeto: est.nombre || null,
    apilado: est.informe || null,
    mandos: Object.fromEntries(Object.keys(MANDOS).map((k) => [k, P[k]])),
    carpeta: raiz() || null,
    grupos: explorado ? gruposDelObjeto().map((g) => ({ clave: g.clave, fecha: g.fecha, imagenes: g.fotos, exposicion_s: g.exposicion,
      filtro: filtroDe(g), filtro_en_la_imagen: g.filtro || null, dark: g.darks ? g.sitio_dark || "el suyo" : "sin dark", usado: usado(g) })) : null,
    ia_instalada: Object.fromEntries(Object.entries(est.modelos || {}).map(([k, v]) => [k, !!v])),
    starnet_instalado: !!est.starnet,
    trabajando: ocupado ? comoVa() : false,
  };
}
function curvasIA(c) {
  if (!c || typeof c !== "object") throw "curvas va con { rgb, r, g, b: [[x, y], …] }.";
  const out = JSON.parse(JSON.stringify(P.ajustes.curvas));
  for (const [k, pts] of Object.entries(c)) {
    if (!out[k]) throw `Curva desconocida: ${k} (rgb, r, g o b).`;
    if (!Array.isArray(pts) || pts.length < 2 || pts.some((q) => !Array.isArray(q) || q.length !== 2 || q.some((n) => typeof n !== "number" || !isFinite(n))))
      throw `La curva ${k} va con dos puntos o más, [x, y] de 0 a 1.`;
    out[k] = pts.map(([x, y]) => [Math.min(1, Math.max(0, x)), Math.min(1, Math.max(0, y))]).sort((a, b) => a[0] - b[0]);
  }
  return out;
}
const SIEMPRE = new Set(["estado", "ver_imagen", "esperar", "parar"]); // se pueden pedir mientras trabaja
const ORDENES = {
  async estado() {
    if (!ocupado) await refrescar(); // mientras trabaja, el programa no contesta hasta acabar
    return { texto: JSON.stringify(estadoIA(), null, 1) };
  },
  async ver_imagen(a) {
    if (!est.hay_origen) throw "Todavía no hay imagen: apila o abre un FIT.";
    await esperaLibre(5000);
    const modo = a.modo || "actual";
    if (ocupado && (a.zona || modo !== "actual")) throw `Astro está trabajando (${comoVa()}): de momento solo se puede ver la imagen tal como está.`;
    if (a.zona) {
      const z = a.zona, w = Math.min(1200, Math.max(16, z.ancho | 0)), h = Math.min(1200, Math.max(16, z.alto | 0));
      const r = await invoke("detalle", { paso: actual, x: Math.max(0, z.x | 0), y: Math.max(0, z.y | 0), w, h, modo, previa: vistaEsPrevia });
      return { texto: `Trozo a tamaño real desde (${r.x}, ${r.y}), ${w} × ${h}; paso ${PASOS[actual].id}, ${modo}.`, imagen: r.imagen.split(",")[1] };
    }
    let src;
    if (modo === "actual") {
      if (!vistaActual) throw "No hay imagen a la vista.";
      src = vistaActual.imagen;
    } else src = (await invoke("ver", { paso: actual, modo, previa: vistaEsPrevia })).imagen;
    return { texto: `Paso ${PASOS[actual].id}, ${modo}${vistaActual ? `; la imagen completa mide ${vistaActual.ancho} × ${vistaActual.alto}` : ""}.`, imagen: await reducida(src) };
  },
  async explorar_carpeta(a) {
    if (!a.carpeta) throw "Falta la carpeta.";
    if (actual !== 0) await irA(0);
    Object.assign(P.apilar, { origen: "carpetas", carpeta: String(a.carpeta).trim(), fuera: [], filtroGrupo: {}, objeto: "" });
    guardarParams();
    const t0 = Date.now();
    await explorarCarpeta();
    const e = errorDesde(t0);
    if (e) throw e;
    const os = objetos();
    return { texto: JSON.stringify({ carpeta: raiz(), objetos: os.length > 1 ? os : undefined, objeto: objetoElegido() || os[0] || "",
      grupos: estadoIA().grupos, apilados_antes: (explorado && explorado.apilados) || [] }, null, 1) };
  },
  async apilar(a) {
    if (!raiz()) throw "Elige antes la carpeta con «explorar_carpeta».";
    if (actual !== 0) await irA(0);
    P.apilar.origen = "carpetas";
    if (!explorado) await explorarCarpeta();
    if (a.objeto != null) P.apilar.objeto = a.objeto;
    if (Array.isArray(a.fuera)) P.apilar.fuera = a.fuera.map(String);
    if (a.filtros && typeof a.filtros === "object") {
      for (const [k, v] of Object.entries(a.filtros)) {
        if (!FILTROS.some(([f]) => f === v)) throw `Filtro desconocido: ${v}.`;
        P.apilar.filtroGrupo[k] = v;
      }
    }
    if (a.paleta != null) P.apilar.paleta = a.paleta;
    if (a.darks != null) P.apilar.darks = a.darks;
    if (a.exigencia) P.apilar.exigencia = a.exigencia;
    guardarParams();
    pintar();
    return trabajo(hacerApilar(), async () => {
      const i = est.informe || {};
      return { texto: `Apilado: ${i.usadas} de ${i.total} imágenes, ${Math.round(i.minutos || 0)} min${i.filtros ? `, filtros ${i.filtros}` : ""}, estrellas de ${(i.fwhm || 0).toFixed(1)} px; guardado como ${i.fichero}.`, imagen: await imagenVista() };
    });
  },
  async abrir_fit(a) {
    if (!a.ruta) throw "Falta la ruta del FIT.";
    if (actual !== 0) await irA(0);
    return trabajo(abrirFit(String(a.ruta)), async () => ({ texto: `Abierto ${a.ruta}.`, imagen: await imagenVista() }));
  },
  async ir_a_paso(a) {
    const i = IDX[a.paso];
    if (i === undefined) throw `Paso desconocido: ${a.paso}.`;
    await irA(i);
    if (!(await esperaLibre(45000))) return { texto: `Sigue trabajando: ${comoVa()}. Llama a «esperar».` };
    return { texto: `En el paso ${a.paso}.`, imagen: await imagenVista() };
  },
  async ajustar(a) {
    const id = a.paso, m = MANDOS[id];
    if (!m) throw `Ese paso no tiene mandos: ${id}.`;
    const valores = a.valores || {};
    const nuevo = {};
    for (const [k, x] of Object.entries(valores)) {
      const r = m[k];
      if (!r) throw `«${k}» no es un mando de ${id}. Los suyos: ${Object.keys(m).join(", ")}.`;
      if (r === "si") { if (typeof x !== "boolean") throw `${k} va con true o false.`; nuevo[k] = x; }
      else if (r === "curvas") nuevo[k] = curvasIA(x);
      else if (typeof r[0] === "string") { if (!r.includes(x)) throw `${k} va con ${r.join(", ")}.`; nuevo[k] = x; }
      else {
        if (typeof x !== "number" || !isFinite(x)) throw `${k} va con un número de ${r[0]} a ${r[1]}.`;
        const v = Math.min(r[1], Math.max(r[0], x));
        nuevo[k] = r[2] ? Math.round(v) : v;
      }
    }
    const i = IDX[id];
    const t0 = Date.now();
    // primero los valores y luego al paso: así entra ya con ellos (y no pasa StarNet si se dejan las estrellas)
    Object.assign(P[id], nuevo);
    sucio.add(i);
    guardarParams();
    if (i !== actual) await irA(i);
    else pintar();
    if (ocupado) return trabajo(hastaLibre(), conImagen(`Puestos: ${JSON.stringify(P[id])}. Vista previa:`));
    if (id === "color") await colorYa();
    else if (faltaStarnet(id)) return trabajo(aplicar(i), conImagen(`Puestos: ${JSON.stringify(P[id])}. StarNet2 pasado; vista previa:`));
    else if (AL_MOMENTO.has(id) || (id === "fondo" && P.fondo.metodo === "poli")) await previaYa();
    else return { texto: `Puestos: ${JSON.stringify(P[id])}. Este paso no se ve hasta aplicarlo: «aplicar» con paso «${id}».` };
    const e = errorDesde(t0);
    if (e) throw e;
    return { texto: `Puestos: ${JSON.stringify(P[id])}. Vista previa (sin aplicar todavía, salvo en color):`, imagen: await imagenVista() };
  },
  async aplicar(a) {
    const i = IDX[a.paso];
    if (!MANDOS[a.paso]) throw `Ese paso no se aplica: ${a.paso}.`;
    if (!est.hay_origen) throw "Todavía no hay imagen: apila o abre un FIT.";
    if (i !== actual) await irA(i);
    if (!(await esperaLibre(45000))) return { texto: `Sigue trabajando: ${comoVa()}. Llama a «esperar».` };
    return trabajo(aplicar(i, true), conImagen(`Hecho el paso ${a.paso}.`));
  },
  async esperar() {
    if (!(await esperaLibre(45000))) return { texto: `Sigue trabajando: ${comoVa()}.` };
    const e = ultimoTrabajo && errorDesde(ultimoTrabajo);
    if (e) return { texto: `Ha terminado con un error: ${e}` };
    await refrescar();
    return { texto: `Libre. Paso ${PASOS[actual].id}.`, imagen: est.hay_origen ? await imagenVista() : undefined };
  },
  async parar() {
    await invoke("parar");
    return { texto: "Parado." };
  },
  async guardar(a) {
    if (!est.hay_origen) throw "No hay imagen que guardar.";
    if (actual !== IDX.exportar) await irA(IDX.exportar);
    const e = P.exportar;
    if (a.carpeta) e.carpeta = String(a.carpeta);
    if (a.nombre) e.nombre = String(a.nombre);
    if (Array.isArray(a.formatos)) e.formatos = a.formatos.filter((f) => ["jpg", "tif", "png", "fit"].includes(f));
    if (typeof a.capas === "boolean") e.capas = a.capas;
    pintar();
    return trabajo(guardar(), () => ({ texto: `Guardado: ${(guardados || []).join(", ")}` }));
  },
};
const insignia = document.createElement("div");
insignia.className = "ia-insignia";
insignia.hidden = true;
visor.appendChild(insignia);
function avisoIA() {
  insignia.textContent = t("La IA está manejando Astro");
  insignia.hidden = false;
  clearTimeout(avisoIA.t);
  avisoIA.t = setTimeout(() => (insignia.hidden = true), 15000);
}
const escuchaIA = T.event.listen("mcp", async (e) => {
  const { id, accion, args } = e.payload;
  avisoIA();
  let r;
  try {
    const f = ORDENES[accion];
    if (!f) throw `Orden desconocida: ${accion}.`;
    if (ocupado && !SIEMPRE.has(accion)) throw `Astro está trabajando (${comoVa()}). Llama a «esperar».`;
    r = { ok: true, ...(await f(args || {})) };
  } catch (x) {
    r = { ok: false, error: String((x && x.message) || x) };
  }
  invoke("mcp_respuesta", { id, resultado: r });
});

(async () => {
  await elegirIdioma();
  textosFijos();
  await refrescar();
  explorarCarpeta(); // sin esperar: puede tardar si la carpeta tiene muchas imágenes
  if (P.apilar.darks) { try { cuentaDark = await invoke("contar_darks", { carpeta: P.apilar.darks }); } catch (x) {} }
  // si la ventana se recarga a mitad del trabajo, seguir en el mismo paso
  const g = +sessionStorage.getItem("astro-paso") || 0;
  actual = est.hay_origen && g < PASOS.length ? g : 0;
  pintar();
  verPaso(actual);
  await escuchaIA;
  invoke("mcp_lista"); // ya se le pueden dar órdenes
})();
