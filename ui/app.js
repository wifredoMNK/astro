"use strict";
const T = window.__TAURI__;
const invoke = T.core.invoke;
const $ = (id) => document.getElementById(id);

// ---------------------------------------------------------------- pasos
const PASOS = [
  { id: "apilar", nombre: "Apilar", ayuda: "Junta todas las imágenes de la noche en una sola, mucho más limpia." },
  { id: "recortar", nombre: "Recortar bordes", ayuda: "Quita los bordes a los que llegan pocas imágenes (el telescopio mueve un poco el encuadre)." },
  { id: "fondo", nombre: "Quitar degradados", ayuda: "Quita la luz de las farolas o la Luna y el oscurecimiento de las esquinas." },
  { id: "color", nombre: "Color", ayuda: "Deja el cielo neutro y las estrellas con su color de verdad." },
  { id: "nitidez", nombre: "Nitidez (IA)", ayuda: "Afina estrellas y detalles con la IA de GraXpert. Opcional: tarda un rato." },
  { id: "ruido", nombre: "Quitar ruido (IA)", ayuda: "Quita el grano con la IA de GraXpert. Tarda unos minutos." },
  { id: "estirar", nombre: "Aclarar", ayuda: "Saca a la luz lo que está oscuro sin quemar el centro de la galaxia." },
  { id: "estrellas", nombre: "Estrellas", ayuda: "Hace las estrellas más pequeñas o las quita, con StarNet2." },
  { id: "ajustes", nombre: "Retoque final", ayuda: "Brillo, contraste, saturación y quitar el tono verde." },
  { id: "exportar", nombre: "Guardar", ayuda: "Guarda el resultado en JPG, TIFF o FIT." },
];
const IDX = Object.fromEntries(PASOS.map((p, i) => [p.id, i]));
// pasos que se ven al momento al mover un mando (los demás se ven al pulsar «Aplicar»)
const AL_MOMENTO = new Set(["recortar", "color", "estirar", "estrellas", "ajustes"]);

const P = {
  apilar: { carpetas: [""], filtros: [], paleta: "", darks: "", exigencia: "normal" },
  recortar: { auto: true, margen: 0 },
  fondo: { metodo: "ia", grado: 2, suavizado: 0, dividir: false },
  color: { auto: true, r: 1, g: 1, b: 1, verde: 0.5 },
  nitidez: { metodo: "no", fuerza: 0.5, fwhm: 4 },
  ruido: { activo: true, fuerza: 0.5 },
  estirar: { fuerza: 0, fondo: 0.2, negro: 2.8, nucleo: 0.5 },
  estrellas: { modo: "reducir", tamano: 1, intensidad: 0.8 },
  ajustes: { negro: 0, brillo: 0, contraste: 0.1, saturacion: 1.3, verde: 0.3 },
  exportar: { carpeta: "", nombre: "", formatos: ["jpg", "tif", "fit"], capas: false },
};

const DEF = JSON.parse(JSON.stringify(P)); // valores de partida (para reiniciar)
try {
  const g = JSON.parse(localStorage.getItem("astro-params") || "{}");
  for (const k of Object.keys(P)) if (g[k]) Object.assign(P[k], g[k]);
} catch (x) {}
// antes había una sola carpeta
if (P.apilar.carpeta !== undefined) {
  if (P.apilar.carpeta && !(P.apilar.carpetas || []).some(Boolean)) P.apilar.carpetas = [P.apilar.carpeta];
  delete P.apilar.carpeta;
}
if (!Array.isArray(P.apilar.carpetas) || !P.apilar.carpetas.length) P.apilar.carpetas = [""];
if (!Array.isArray(P.apilar.filtros)) P.apilar.filtros = [];
const FILTROS = [["normal", "Normal (color)"], ["doble", "Doble banda (Hα + OIII)"], ["ha", "Solo Hα"], ["oiii", "Solo OIII"], ["sii", "Solo SII"]];
const filtroDe = (i) => P.apilar.filtros[i] || (cuentas[i] && cuentas[i].tipo) || "normal";
// las carpetas con algo escrito y su filtro, en el mismo orden
const conFiltro = () => P.apilar.carpetas.map((c, i) => [c.trim(), filtroDe(i)]).filter(([c]) => c);
const carpetas = () => P.apilar.carpetas.map((c) => c.trim()).filter(Boolean);
const guardarParams = () => localStorage.setItem("astro-params", JSON.stringify(P));
let actual = 0;
let est = { hechos: [], hay_origen: false, modelos: {}, starnet: null, informe: null, nombre: "" };
let fueHecho = new Set();
const sucio = new Set();
let cuentas = []; // recuento de cada carpeta de imágenes
let cerrado = false; // el paso activo, contraído tras terminarlo
let cuentaDark = null; // recuento de la carpeta del dark
let guardados = null;
let ocupado = false;
let vistaActual = null; // {imagen, ancho, alto}

// ---------------------------------------------------------------- utilidades
const fmt = (v, d = 2) => Number(v).toLocaleString("es-ES", { minimumFractionDigits: d, maximumFractionDigits: d });
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
function duracion(seg) {
  seg = Math.round(seg);
  if (seg < 60) return `${seg} s`;
  const m = Math.floor(seg / 60), s = seg % 60;
  if (m < 60) return `${m} min ${s} s`;
  return `${Math.floor(m / 60)} h ${m % 60} min`;
}
function aviso(txt, bien = false) {
  const a = $("aviso");
  a.textContent = String(txt);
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
  $("fase").textContent = fase;
  $("barra").style.width = "0";
  $("cuenta").textContent = "";
  inicio = Date.now();
  document.querySelectorAll(".nav button").forEach((b) => (b.disabled = si));
}
let fantasma = false; // espera que no lanzó esta ventana (se recargó a mitad de un trabajo)
T.event.listen("progreso", async (e) => {
  const p = e.payload;
  if (!p.fase) {
    if (fantasma) { fantasma = false; esperar(false); await refrescar(); pintar(); verPaso(actual); }
    return;
  }
  if (!ocupado) { fantasma = true; esperar(true, p.fase); }
  $("fase").textContent = p.fase;
  const f = p.total ? p.hecho / p.total : 0;
  $("barra").style.width = `${Math.round(f * 100)}%`;
  const seg = (Date.now() - inicio) / 1000;
  let txt = p.total > 1 ? `${p.hecho} de ${p.total}${p.fase.startsWith("Descargando") ? " MB" : ""}` : "";
  if (f > 0.05 && f < 1) txt += ` · quedan unos ${duracion((seg / f) * (1 - f))}`;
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
      const v = await invoke("ver", { paso: actual, modo, previa: vistaEsPrevia });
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
    ? `<button class="reini" data-reini="${paso}.${k}" title="Volver al valor de partida (${fmt(DEF[paso][k], dec)})">↺</button>` : "";
  return `<div class="campo"><label>${rotulo}<span class="valor"><output data-o="${k}">${fmt(v, dec)}</output>${reini}</span></label>
    <input type="range" data-p="${paso}" data-k="${k}" data-dec="${dec}" min="${min}" max="${max}" step="${salto}" value="${v}"></div>`;
}
function radios(paso, k, lista) {
  return `<div class="opciones">${lista.map(([v, t]) => `<label><input type="radio" name="${paso}-${k}" data-p="${paso}" data-k="${k}" value="${v}" ${P[paso][k] === v ? "checked" : ""}> ${t}</label>`).join("")}</div>`;
}
function marca(paso, k, rotulo) {
  return `<label class="marca"><input type="checkbox" data-p="${paso}" data-k="${k}" ${P[paso][k] ? "checked" : ""}> ${rotulo}</label>`;
}
const NOMBRE_IA = { fondo: "quitar degradados", ruido: "quitar ruido", nitidez_objeto: "nitidez de galaxias y nebulosas", nitidez_estrellas: "nitidez de estrellas" };
function falta(...modelos) {
  return modelos.filter((m) => !(est.modelos && est.modelos[m])).map((m) =>
    `<p class="dato">Falta la IA de ${NOMBRE_IA[m]} (de GraXpert). Se descarga una sola vez.</p>
     <div class="botones"><button class="principal" data-descargar="${m}">Descargar (${fmt(((est.megas || {})[m] || 0), 0)} MB)</button></div>`).join("");
}

function cuerpo(id) {
  const inf = est.informe || {};
  switch (id) {
    case "apilar": {
      const cs = P.apilar.carpetas;
      let h = `<div class="rotulo-campo">${cs.length > 1 ? "Carpetas con las imágenes sueltas (una por noche)" : "Carpeta con las imágenes sueltas"}</div>`;
      cs.forEach((c, i) => {
        const n = cuentas[i];
        h += `<div class="campo"><div class="fila"><input type="text" data-ci="${i}" value="${esc(c)}" placeholder="Carpeta de las imágenes sueltas"><button data-elegir="${i}" style="flex:none">Elegir…</button>${cs.length > 1 ? `<button data-quitar="${i}" style="flex:none" title="Quitar esta carpeta">×</button>` : ""}</div>`;
        if (n) h += `<p class="dato"><b>${n.fotos}</b> imágenes${n.exposicion ? ` de ${fmt(n.exposicion, 0)} s` : ""} (${duracion(n.minutos * 60)})` +
          `${P.apilar.darks ? "" : ` · ${n.darks ? "con dark" : "sin dark"}`}${n.objeto ? ` · <b>${esc(n.objeto)}</b>` : ""}</p>` +
          `<div class="fila filtro"><span>Filtro</span><select data-fi="${i}" title="${n.filtro ? `La imagen dice «${esc(n.filtro)}»` : "La imagen no dice qué filtro lleva"}">${FILTROS.map(([v, t]) => `<option value="${v}"${filtroDe(i) === v ? " selected" : ""}>${t}</option>`).join("")}</select></div>`;
        h += `</div>`;
      });
      h += `<div class="botones"><button id="otra-carpeta">+ Añadir otra noche</button></div>`;
      const vs = cuentas.filter(Boolean);
      if (vs.length > 1) {
        h += `<p class="dato">En total: <b>${vs.reduce((a, n) => a + n.fotos, 0)}</b> imágenes (${duracion(vs.reduce((a, n) => a + n.minutos, 0) * 60)})</p>`;
        const objs = [...new Set(vs.map((n) => n.objeto).filter(Boolean))];
        if (objs.length > 1) h += `<p class="dato" style="color:var(--rojo)">Ojo: las carpetas son de objetos distintos (${objs.map(esc).join(", ")}).</p>`;
      }
      const tipos = [...new Set(P.apilar.carpetas.map((c, i) => (c.trim() && cuentas[i] ? filtroDe(i) : null)).filter(Boolean))];
      if (tipos.length > 1) {
        const hayNormal = tipos.includes("normal");
        const opc = [["", "Automático"], ...(hayNormal ? [["natural", "Color natural reforzado con Hα y OIII"]] : []),
          ["hoo", "HOO: hidrógeno en rojo, oxígeno en azul verdoso"], ["sho", "SHO: paleta Hubble (dorado y azul)"]];
        h += `<div class="campo"><label>Filtros distintos: se apila cada uno aparte y se juntan así</label>
          <select data-fp>${opc.map(([v, t]) => `<option value="${v}"${P.apilar.paleta === v ? " selected" : ""}>${t}</option>`).join("")}</select></div>`;
      }
      const c0 = cuentas[0];
      if (c0 && c0.apilados && c0.apilados.length) {
        h += `<p class="dato">Ya apiladas antes: ${c0.apilados.map((n) => `<button class="enlace" data-abrir="${esc(n)}" title="Abrir sin volver a apilar">${esc(n)}</button>`).join(" ")}</p>`;
      }
      h += `<div class="campo"><label>Carpeta del dark (opcional)</label>
        <div class="fila"><input type="text" id="carpeta-dark" value="${esc(P.apilar.darks)}" placeholder="Si no, se usa el de la carpeta de arriba"><button id="elegir-dark" style="flex:none">Elegir…</button>${P.apilar.darks ? `<button id="quitar-dark" style="flex:none" title="No usar esta carpeta">×</button>` : ""}</div></div>`;
      if (P.apilar.darks && cuentaDark) {
        h += `<p class="dato">${cuentaDark.darks === 0 ? "En esa carpeta no hay imágenes de dark" :
          cuentaDark.master ? "Con su master dark" : cuentaDark.darks === 1 ? "<b>1</b> imagen de dark" : `<b>${cuentaDark.darks}</b> imágenes de dark: se juntarán en una`}</p>`;
      }
      h += `<div class="campo"><label>Exigencia con las imágenes malas</label>
        <select data-p="apilar" data-k="exigencia">
          <option value="permisiva">Permisiva: usa casi todas</option>
          <option value="normal">Normal</option>
          <option value="estricta">Estricta: solo las mejores</option>
        </select></div>
        <div class="botones"><button class="principal" id="hacer-apilar">Apilar</button><button id="abrir-fit">Abrir un apilado (FIT)…</button></div>`;
      if (inf.fichero) {
        h += `<div class="rotulo">Resultado</div>`;
        if (inf.abierto) h += `<p class="dato">Abierto: <b>${esc(inf.fichero.split(/[\\/]/).pop())}</b>${inf.usadas ? ` (${esc(inf.usadas)} imágenes)` : ""}</p>`;
        else {
          if (inf.filtros) h += `<p class="dato">Filtros: <b>${esc(inf.filtros)}</b></p>`;
          h += `<p class="dato">Usadas <b>${inf.usadas}</b> de ${inf.total} imágenes${inf.sesiones > 1 ? ` de ${inf.sesiones} noches` : ""} · <b>${duracion(inf.minutos * 60)}</b> de exposición<br>
            Estrellas de ${fmt(inf.fwhm, 1)} px · ${fmt(inf.rechazados_pct, 2)} % de puntos apartados (satélites, aviones)<br>
            Hecho en ${duracion(inf.segundos)} · guardado como <b>${esc(inf.fichero.split(/[\\/]/).pop())}</b></p>`;
          if (inf.descartadas && inf.descartadas.length)
            h += `<details><summary>${inf.descartadas.length} imágenes descartadas</summary><ul>${inf.descartadas.map(([n, m]) => `<li>${esc(n)}: ${esc(m)}</li>`).join("")}</ul></details>`;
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
        deslizador("color", "r", "Rojo", 0.5, 1.5, 0.01) + deslizador("color", "g", "Verde", 0.5, 1.5, 0.01) +
        deslizador("color", "b", "Azul", 0.5, 1.5, 0.01) + deslizador("color", "verde", "Quitar tono verde", 0, 1, 0.05);
    case "nitidez": {
      let h = radios("nitidez", "metodo", [["no", "No"], ["estrellas", "Solo estrellas"], ["objeto", "Galaxia o nebulosa"], ["ambos", "Las dos cosas"]]);
      if (P.nitidez.metodo !== "no") {
        if (!P.nitidez._fwhm && inf.fwhm) { P.nitidez.fwhm = Math.round(inf.fwhm * 10) / 10; P.nitidez._fwhm = 1; }
        const m = P.nitidez.metodo;
        h += falta(...(m === "ambos" ? ["nitidez_estrellas", "nitidez_objeto"] : [m === "estrellas" ? "nitidez_estrellas" : "nitidez_objeto"])) +
          deslizador("nitidez", "fuerza", "Fuerza", 0, 1, 0.05) + deslizador("nitidez", "fwhm", "Tamaño de las estrellas (px)", 1, 10, 0.1, 1);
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
        ? `<p class="dato">StarNet2 <b>${esc(est.starnet.version || "")}</b> instalado.</p>`
        : `<p class="dato" style="color:var(--rojo)">StarNet2 no está instalado. Se descarga de su web oficial y se instala aparte, con su licencia.</p>
           <div class="botones"><button id="instalar-sn">Instalar StarNet2</button><button id="comprobar-sn">Comprobar</button></div>`;
      h += radios("estrellas", "modo", [["igual", "Dejarlas como están"], ["reducir", "Más pequeñas y suaves"], ["quitar", "Quitarlas"]]);
      if (P.estrellas.modo === "reducir")
        h += deslizador("estrellas", "tamano", "Encoger (px)", 0, 4, 0.1, 1) + deslizador("estrellas", "intensidad", "Brillo de las estrellas", 0, 1.5, 0.05);
      return h;
    }
    case "ajustes":
      return deslizador("ajustes", "brillo", "Brillo", -1, 1, 0.02) + deslizador("ajustes", "contraste", "Contraste", -1, 1, 0.02) +
        deslizador("ajustes", "saturacion", "Saturación", 0, 3, 0.05) + deslizador("ajustes", "negro", "Negro", 0, 0.3, 0.005, 3) +
        deslizador("ajustes", "verde", "Quitar tono verde", 0, 1, 0.05);
    case "exportar": {
      const e = P.exportar;
      if (!e.carpeta && inf.fichero) e.carpeta = inf.fichero.replace(/[\\/][^\\/]*$/, "");
      if (!e.nombre) e.nombre = `${(est.nombre || "astro").replace(/\s+/g, "")}_${new Date().toISOString().slice(0, 10)}`;
      const f = (v, t) => `<label><input type="checkbox" data-fmt="${v}" ${e.formatos.includes(v) ? "checked" : ""}> ${t}</label>`;
      let h = `<div class="campo"><label>Carpeta</label><div class="fila"><input type="text" id="exp-carpeta" value="${esc(e.carpeta)}"><button id="exp-elegir" style="flex:none">Elegir…</button></div></div>
        <div class="campo"><label>Nombre</label><input type="text" id="exp-nombre" value="${esc(e.nombre)}"></div>
        <div class="opciones">${f("jpg", "JPG (para ver y compartir)")}${f("tif", "TIFF de 16 bits (para retocar)")}${f("png", "PNG")}${f("fit", "FIT (datos completos)")}</div>`;
      if (P.estrellas.modo !== "igual") h += marca("exportar", "capas", "Guardar también «sin estrellas» y «solo estrellas»");
      h += `<div class="botones"><button class="principal" id="guardar">Guardar</button></div>`;
      if (guardados) h += `<div class="rotulo">Guardado</div><div class="lista-hechos">${guardados.map((g) => esc(g.split(/[\\/]/).pop())).join("<br>")}</div>
        <div class="botones"><button id="abrir-carpeta">Abrir la carpeta</button></div>`;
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
    const estado = rehacer ? "rehacer" : "";
    return `<li class="${i === actual ? "activo" : ""} ${i === actual && cerrado ? "cerrado" : ""} ${hecho ? "hecho" : ""}" data-i="${i}">
      <div class="titulo"><span class="num"><span>${i + 1}</span></span>${p.nombre}<span class="estado">${estado}</span></div>
      <div class="cuerpo">${i === actual && !cerrado ? `<p class="ayuda">${p.ayuda}</p>${cuerpo(p.id)}${botonAplicar(p.id)}` : ""}</div></li>`;
  }).join("");
  $("objeto").textContent = est.nombre ? `Objeto: ${est.nombre}` : "";
  $("atras").disabled = actual === 0 || ocupado;
  $("siguiente").textContent = actual === PASOS.length - 1 ? "Terminado" : "Siguiente ›";
  $("siguiente").disabled = actual === PASOS.length - 1 || ocupado;
  enlazar();
}
function botonAplicar(id) {
  if (id === "apilar" || id === "exportar" || id === "color") return "";
  return `<div class="botones"><button id="aplicar">Aplicar</button></div>`;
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
  document.querySelectorAll("[data-ci]").forEach((el) => (el.onchange = () => {
    P.apilar.carpetas[+el.dataset.ci] = el.value.trim(); P.apilar.filtros[+el.dataset.ci] = ""; guardarParams(); contarFotos();
  }));
  document.querySelectorAll("[data-fi]").forEach((el) => (el.onchange = () => {
    P.apilar.filtros[+el.dataset.fi] = el.value; sucio.add(0); guardarParams(); pintar();
  }));
  const fp = document.querySelector("[data-fp]");
  if (fp) fp.onchange = () => { P.apilar.paleta = fp.value; sucio.add(0); guardarParams(); };
  document.querySelectorAll("[data-elegir]").forEach((b) => (b.onclick = () => elegirCarpeta(+b.dataset.elegir)));
  document.querySelectorAll("[data-quitar]").forEach((b) => (b.onclick = () => {
    P.apilar.carpetas.splice(+b.dataset.quitar, 1); P.apilar.filtros.splice(+b.dataset.quitar, 1); cuentas.splice(+b.dataset.quitar, 1); guardarParams(); pintar();
  }));
  const on = (id, fn) => { const b = $(id); if (b) b.onclick = fn; };
  on("otra-carpeta", () => elegirCarpeta(P.apilar.carpetas.length));
  on("aplicar", () => aplicar(actual, true));
  on("elegir-dark", elegirDark);
  on("quitar-dark", () => { P.apilar.darks = ""; cuentaDark = null; guardarParams(); pintar(); });
  const cd = $("carpeta-dark");
  if (cd) cd.onchange = () => { P.apilar.darks = cd.value.trim(); guardarParams(); contarDark(); };
  on("hacer-apilar", hacerApilar);
  on("abrir-fit", () => abrirFit());
  document.querySelectorAll("[data-abrir]").forEach((b) => (b.onclick = () => { const c = carpetas()[0].replace(/[\\/]+$/, ""); abrirFit(c + (c.includes("\\") ? "\\" : "/") + b.dataset.abrir); }));
  on("instalar-sn", instalarStarnet);
  document.querySelectorAll("[data-descargar]").forEach((b) => (b.onclick = () => descargarIA(b.dataset.descargar)));
  on("comprobar-sn", async () => { await refrescar(); pintar(); });
  on("guardar", guardar);
  on("exp-elegir", async () => {
    const r = await T.dialog.open({ directory: true, defaultPath: P.exportar.carpeta || undefined });
    if (r) { P.exportar.carpeta = r; pintar(); }
  });
  on("abrir-carpeta", () => invoke("mostrar_carpeta", { ruta: P.exportar.carpeta }));
  const ec = $("exp-carpeta"); if (ec) ec.onchange = () => (P.exportar.carpeta = ec.value.trim());
  const en = $("exp-nombre"); if (en) en.onchange = () => (P.exportar.nombre = en.value.trim());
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

let previaN = 0, previaT = null;
function previaPronto() {
  clearTimeout(previaT);
  previaT = setTimeout(async () => {
    if (!est.hay_origen || ocupado) return;
    const n = ++previaN;
    try {
      const v = await invoke("previa", { paso: actual, params: P[PASOS[actual].id] });
      if (n === previaN && !ocupado) { mostrar(v); vistaEsPrevia = true; }
    } catch (e) { /* se verá al aplicar */ }
  }, 90);
}

// el color se aplica a la imagen entera al mover un mando: tarda muy poco
let colorT = null, colorN = 0;
function colorPronto() {
  clearTimeout(colorT);
  colorT = setTimeout(async () => {
    if (!est.hay_origen || ocupado || PASOS[actual].id !== "color") return;
    const n = ++colorN;
    try {
      const v = await invoke("aplicar", { paso: IDX.color, params: P.color });
      if (n !== colorN) return;
      sucio.delete(IDX.color);
      await refrescar();
      mostrar(v);
      pintarMarcas();
    } catch (e) { aviso(e); }
  }, 120);
}
// solo los círculos de hecho / rehacer, sin rehacer los mandos (para no cortar el arrastre)
function pintarMarcas() {
  document.querySelectorAll("#pasos > li").forEach((li) => {
    const i = +li.dataset.i;
    const hecho = i === 0 ? est.hay_origen : !!est.hechos[i];
    li.classList.toggle("hecho", hecho);
    li.querySelector(".estado").textContent = !hecho && fueHecho.has(i) ? "rehacer" : "";
  });
}

async function aplicar(i, contraer = false) {
  const id = PASOS[i].id;
  if (!est.hay_origen) { aviso("Primero apila las imágenes o abre un apilado."); return false; }
  const lentos = { fondo: "Quitando degradados", nitidez: "Dando nitidez con IA", ruido: "Quitando ruido con IA", estrellas: "Quitando estrellas con StarNet2", color: "Calibrando el color" };
  const nada = (id === "nitidez" && P.nitidez.metodo === "no") || (id === "ruido" && !P.ruido.activo) ||
    (id === "fondo" && P.fondo.metodo !== "ia") || (id === "estrellas" && P.estrellas.modo === "igual");
  esperar(true, (!nada && lentos[id]) || "Aplicando…");
  try {
    const v = await invoke("aplicar", { paso: i, params: P[id] });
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

async function elegirCarpeta(i) {
  const r = await T.dialog.open({ directory: true, defaultPath: P.apilar.carpetas[i] || carpetas()[0] || undefined });
  if (!r) return;
  P.apilar.carpetas[i] = r;
  P.apilar.filtros[i] = ""; // carpeta nueva: el filtro, el que diga su cabecera
  const quedan = P.apilar.carpetas.map((c, k) => c || k === 0);
  P.apilar.filtros = P.apilar.carpetas.map((c, k) => P.apilar.filtros[k] || "").filter((f, k) => quedan[k]);
  P.apilar.carpetas = P.apilar.carpetas.filter((c, k) => quedan[k]);
  guardarParams();
  await contarFotos();
}
async function contarFotos() {
  cuentas = await Promise.all(P.apilar.carpetas.map(async (c) => {
    if (!c.trim()) return null;
    try { return await invoke("contar", { carpeta: c.trim() }); } catch (e) { aviso(e); return null; }
  }));
  pintar();
}
async function elegirDark() {
  const r = await T.dialog.open({ directory: true, defaultPath: P.apilar.darks || carpetas()[0] || undefined });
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
  if (!carpetas().length) { aviso("Elige primero la carpeta de las imágenes sueltas."); return; }
  esperar(true, "Preparando…");
  try {
    const r = await invoke("apilar", { carpetas: conFiltro().map((x) => x[0]), filtros: conFiltro().map((x) => x[1]), paleta: P.apilar.paleta || null, darks: P.apilar.darks || null, exigencia: P.apilar.exigencia });
    fueHecho = new Set();
    await refrescar();
    mostrar(r.vista);
    cerrado = true;
    aviso(`Apilado: ${r.informe.usadas} de ${r.informe.total} imágenes.`, true);
  } catch (e) { aviso(e); } finally { esperar(false); pintar(); }
}
async function abrirFit(ruta) {
  const r = typeof ruta === "string" ? ruta : await T.dialog.open({ filters: [{ name: "FIT", extensions: ["fit", "fits", "fts"] }], defaultPath: carpetas()[0] || undefined });
  if (!r) return;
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
    aviso(`Ya está la IA de ${NOMBRE_IA[m]}.`, true);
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
    aviso(`Guardado: ${guardados.length} fichero(s).`, true);
  } catch (x) { aviso(x); } finally { esperar(false); pintar(); }
}

async function empezarDeNuevo() {
  if (ocupado) return;
  const si = await T.dialog.ask("Se olvida la imagen y todos los pasos hechos. Lo que ya está guardado en disco (el apilado y lo exportado) no se borra.",
    { title: "Empezar de nuevo", kind: "warning", okLabel: "Empezar de nuevo", cancelLabel: "Cancelar" });
  if (!si) return;
  await invoke("reiniciar");
  for (const k of Object.keys(P)) {
    if (k === "apilar") continue;
    P[k] = JSON.parse(JSON.stringify(DEF[k]));
  }
  guardarParams();
  fueHecho = new Set();
  sucio.clear();
  guardados = null;
  vistaActual = null;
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

(async () => {
  await refrescar();
  cuentas = await Promise.all(P.apilar.carpetas.map(async (c) => { try { return c.trim() ? await invoke("contar", { carpeta: c.trim() }) : null; } catch (x) { return null; } }));
  if (P.apilar.darks) { try { cuentaDark = await invoke("contar_darks", { carpeta: P.apilar.darks }); } catch (x) {} }
  // si la ventana se recarga a mitad del trabajo, seguir en el mismo paso
  const g = +sessionStorage.getItem("astro-paso") || 0;
  actual = est.hay_origen && g < PASOS.length ? g : 0;
  pintar();
  verPaso(actual);
})();
