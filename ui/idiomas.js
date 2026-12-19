"use strict";
// Idiomas de Astro. La clave es el texto en español; {} marca un dato que se rellena.
// Orden de las traducciones: inglés, francés, italiano, alemán.
const LENGUAS = { es: "Español", en: "English", fr: "Français", it: "Italiano", de: "Deutsch" };
const LOCALES = { es: "es-ES", en: "en-GB", fr: "fr-FR", it: "it-IT", de: "de-DE" };
const COL = { en: 0, fr: 1, it: 2, de: 3 };
let IDIOMA = "es";

const TXT = {
  // ---- pasos
  "Apilar": ["Stack", "Empiler", "Impila", "Stacken"],
  "Junta todas las imágenes de la noche en una sola, mucho más limpia.": [
    "Combines all the images of the night into a single, much cleaner one.",
    "Réunit toutes les images de la nuit en une seule, beaucoup plus propre.",
    "Unisce tutte le immagini della notte in una sola, molto più pulita.",
    "Fügt alle Bilder der Nacht zu einem einzigen, viel saubereren Bild zusammen."],
  "Recortar bordes": ["Crop edges", "Rogner les bords", "Ritaglia i bordi", "Ränder beschneiden"],
  "Quita los bordes a los que llegan pocas imágenes (el telescopio mueve un poco el encuadre).": [
    "Removes the edges covered by few images (the telescope shifts the framing slightly).",
    "Supprime les bords couverts par peu d'images (le télescope déplace un peu le cadrage).",
    "Toglie i bordi coperti da poche immagini (il telescopio sposta un po' l'inquadratura).",
    "Entfernt die Ränder, die nur wenige Bilder abdecken (das Teleskop verschiebt den Bildausschnitt leicht)."],
  "Quitar degradados": ["Remove gradients", "Supprimer les gradients", "Rimuovi i gradienti", "Gradienten entfernen"],
  "Quita la luz de las farolas o la Luna y el oscurecimiento de las esquinas.": [
    "Removes light from street lamps or the Moon and the darkening of the corners.",
    "Supprime la lumière des lampadaires ou de la Lune et l'assombrissement des coins.",
    "Toglie la luce dei lampioni o della Luna e l'oscuramento degli angoli.",
    "Entfernt das Licht von Straßenlaternen oder dem Mond und die Abdunklung der Ecken."],
  "Color": ["Colour", "Couleur", "Colore", "Farbe"],
  "Deja el cielo neutro y las estrellas con su color de verdad.": [
    "Makes the sky neutral and gives the stars their true colour.",
    "Rend le ciel neutre et donne aux étoiles leur vraie couleur.",
    "Rende il cielo neutro e dà alle stelle il loro vero colore.",
    "Macht den Himmel neutral und gibt den Sternen ihre echte Farbe."],
  "Nitidez (IA)": ["Sharpening (AI)", "Netteté (IA)", "Nitidezza (IA)", "Schärfe (KI)"],
  "Afina estrellas y detalles con la IA de GraXpert. Opcional: tarda un rato.": [
    "Sharpens stars and details with GraXpert's AI. Optional: it takes a while.",
    "Affine les étoiles et les détails avec l'IA de GraXpert. Facultatif : cela prend un moment.",
    "Affina stelle e dettagli con l'IA di GraXpert. Facoltativo: richiede un po' di tempo.",
    "Schärft Sterne und Details mit der KI von GraXpert. Optional: dauert eine Weile."],
  "Quitar ruido (IA)": ["Denoise (AI)", "Réduire le bruit (IA)", "Riduci il rumore (IA)", "Entrauschen (KI)"],
  "Quita el grano con la IA de GraXpert. Tarda unos minutos.": [
    "Removes grain with GraXpert's AI. Takes a few minutes.",
    "Supprime le grain avec l'IA de GraXpert. Prend quelques minutes.",
    "Toglie la grana con l'IA di GraXpert. Richiede qualche minuto.",
    "Entfernt das Rauschen mit der KI von GraXpert. Dauert ein paar Minuten."],
  "Estirado": ["Stretch", "Étirement", "Stretching", "Streckung"],
  "Saca a la luz lo que está oscuro sin quemar el centro de la galaxia.": [
    "Brings out what is dark without burning out the bright centre of the galaxy.",
    "Fait ressortir ce qui est sombre sans brûler le centre de la galaxie.",
    "Fa emergere ciò che è scuro senza bruciare il centro della galassia.",
    "Holt Dunkles hervor, ohne das Zentrum der Galaxie ausbrennen zu lassen."],
  "Estrellas": ["Stars", "Étoiles", "Stelle", "Sterne"],
  "Hace las estrellas más pequeñas o las quita, con StarNet2.": [
    "Makes the stars smaller or removes them, with StarNet2.",
    "Rend les étoiles plus petites ou les supprime, avec StarNet2.",
    "Rende le stelle più piccole o le toglie, con StarNet2.",
    "Macht die Sterne kleiner oder entfernt sie, mit StarNet2."],
  "Retoque final": ["Final touches", "Retouche finale", "Ritocco finale", "Feinschliff"],
  "Brillo, contraste, saturación y quitar el tono verde.": [
    "Brightness, contrast, saturation and green cast removal.",
    "Luminosité, contraste, saturation et suppression de la dominante verte.",
    "Luminosità, contrasto, saturazione e rimozione della dominante verde.",
    "Helligkeit, Kontrast, Sättigung und Entfernen des Grünstichs."],
  "Guardar": ["Save", "Enregistrer", "Salva", "Speichern"],
  "Guarda el resultado en JPG, TIFF o FIT.": [
    "Saves the result as JPG, TIFF or FIT.", "Enregistre le résultat en JPG, TIFF ou FIT.",
    "Salva il risultato in JPG, TIFF o FIT.", "Speichert das Ergebnis als JPG, TIFF oder FIT."],

  // ---- marco de la ventana
  "‹ Atrás": ["‹ Back", "‹ Retour", "‹ Indietro", "‹ Zurück"],
  "Siguiente ›": ["Next ›", "Suivant ›", "Avanti ›", "Weiter ›"],
  "Terminado": ["Finished", "Terminé", "Finito", "Fertig"],
  "Paso anterior (flecha arriba)": ["Previous step (up arrow)", "Étape précédente (flèche haut)", "Passo precedente (freccia su)", "Vorheriger Schritt (Pfeil nach oben)"],
  "Aplica este paso y pasa al siguiente (flecha abajo)": [
    "Applies this step and moves to the next one (down arrow)", "Applique cette étape et passe à la suivante (flèche bas)",
    "Applica questo passo e passa al successivo (freccia giù)", "Wendet diesen Schritt an und geht zum nächsten (Pfeil nach unten)"],
  "Empezar de nuevo": ["Start over", "Recommencer", "Ricomincia", "Neu beginnen"],
  "Olvida la imagen y los pasos hechos para empezar con otra": [
    "Forgets the image and the steps done, to start with another one", "Oublie l'image et les étapes faites pour commencer avec une autre",
    "Dimentica l'immagine e i passi fatti per iniziare con un'altra", "Vergisst das Bild und die erledigten Schritte, um mit einem anderen zu beginnen"],
  "Elige la carpeta con las imágenes de un objeto<br>(las imágenes sueltas, sin apilar) y pulsa <b>Apilar</b>.": [
    "Choose the folder with the images of an object<br>(the individual, unstacked images) and press <b>Stack</b>.",
    "Choisissez le dossier contenant les images d'un objet<br>(les images individuelles, non empilées) et cliquez sur <b>Empiler</b>.",
    "Scegli la cartella con le immagini di un oggetto<br>(le immagini singole, non impilate) e premi <b>Impila</b>.",
    "Wählen Sie den Ordner mit den Bildern eines Objekts<br>(die Einzelbilder, nicht gestackt) und klicken Sie auf <b>Stacken</b>."],
  "Antes": ["Before", "Avant", "Prima", "Vorher"],
  "Mantén pulsado para ver la imagen un paso atrás": [
    "Hold to see the image one step back", "Maintenez appuyé pour voir l'image une étape en arrière",
    "Tieni premuto per vedere l'immagine un passo indietro", "Gedrückt halten, um das Bild einen Schritt zurück zu sehen"],
  "Original": ["Original", "Original", "Originale", "Original"],
  "Mantén pulsado para ver la imagen recién apilada": [
    "Hold to see the freshly stacked image", "Maintenez appuyé pour voir l'image tout juste empilée",
    "Tieni premuto per vedere l'immagine appena impilata", "Gedrückt halten, um das frisch gestackte Bild zu sehen"],
  "Doble clic: ver a tamaño real": ["Double-click: view at actual size", "Double-clic : voir en taille réelle", "Doppio clic: vedi a grandezza reale", "Doppelklick: in Originalgröße ansehen"],
  "Trabajando…": ["Working…", "En cours…", "Al lavoro…", "Wird bearbeitet…"],
  "Parar": ["Stop", "Arrêter", "Ferma", "Anhalten"],
  "Idioma": ["Language", "Langue", "Lingua", "Sprache"],
  "{} de {}": ["{} of {}", "{} sur {}", "{} di {}", "{} von {}"],
  " · quedan unos {}": [" · about {} left", " · environ {} restantes", " · mancano circa {}", " · noch etwa {}"],
  "Objeto: {}": ["Object: {}", "Objet : {}", "Oggetto: {}", "Objekt: {}"],
  "rehacer": ["redo", "à refaire", "da rifare", "neu"],
  "Aplicar": ["Apply", "Appliquer", "Applica", "Anwenden"],

  // ---- mandos e IA
  "Volver al valor de partida ({})": ["Back to the starting value ({})", "Revenir à la valeur de départ ({})", "Torna al valore iniziale ({})", "Zurück zum Ausgangswert ({})"],
  "quitar degradados": ["removing gradients", "suppression des gradients", "rimozione dei gradienti", "Gradientenentfernung"],
  "quitar ruido": ["denoising", "réduction du bruit", "riduzione del rumore", "Entrauschen"],
  "nitidez de galaxias y nebulosas": ["sharpening galaxies and nebulae", "netteté des galaxies et nébuleuses", "nitidezza di galassie e nebulose", "Schärfe für Galaxien und Nebel"],
  "nitidez de estrellas": ["star sharpening", "netteté des étoiles", "nitidezza delle stelle", "Sternschärfe"],
  "Falta la IA de {} (de GraXpert). Se descarga una sola vez.": [
    "The AI for {} (from GraXpert) is missing. It is downloaded only once.", "L'IA de {} (de GraXpert) manque. Elle n'est téléchargée qu'une seule fois.",
    "Manca l'IA di {} (di GraXpert). Si scarica una sola volta.", "Die KI für {} (von GraXpert) fehlt. Sie wird nur einmal heruntergeladen."],
  "Descargar ({} MB)": ["Download ({} MB)", "Télécharger ({} Mo)", "Scarica ({} MB)", "Herunterladen ({} MB)"],

  // ---- apilar
  "Carpetas con las imágenes sueltas (una por noche)": [
    "Folders with the individual images (one per night)", "Dossiers des images individuelles (un par nuit)",
    "Cartelle con le immagini singole (una per notte)", "Ordner mit den Einzelbildern (einer pro Nacht)"],
  "Carpeta con las imágenes sueltas": ["Folder with the individual images", "Dossier des images individuelles", "Cartella con le immagini singole", "Ordner mit den Einzelbildern"],
  "Carpeta de las imágenes sueltas": ["Folder of the individual images", "Dossier des images individuelles", "Cartella delle immagini singole", "Ordner der Einzelbilder"],
  "Elegir…": ["Choose…", "Choisir…", "Scegli…", "Wählen…"],
  "Quitar esta carpeta": ["Remove this folder", "Retirer ce dossier", "Togli questa cartella", "Diesen Ordner entfernen"],
  "{} imágenes": ["{} images", "{} images", "{} immagini", "{} Bilder"],
  "{} imágenes de {} s": ["{} images of {} s", "{} images de {} s", "{} immagini da {} s", "{} Bilder à {} s"],
  "con dark": ["with dark", "avec dark", "con dark", "mit Dark"],
  "sin dark": ["without dark", "sans dark", "senza dark", "ohne Dark"],
  "Filtro": ["Filter", "Filtre", "Filtro", "Filter"],
  "La imagen dice «{}»": ["The image says “{}”", "L'image indique « {} »", "L'immagine dice «{}»", "Das Bild sagt „{}“"],
  "La imagen no dice qué filtro lleva": ["The image does not say which filter was used", "L'image n'indique pas le filtre utilisé", "L'immagine non dice quale filtro è stato usato", "Das Bild gibt keinen Filter an"],
  "Normal (color)": ["Normal (colour)", "Normal (couleur)", "Normale (colore)", "Normal (Farbe)"],
  "Doble banda (Hα + OIII)": ["Dual band (Hα + OIII)", "Double bande (Hα + OIII)", "Doppia banda (Hα + OIII)", "Dualband (Hα + OIII)"],
  "Doble banda (SII + OIII)": ["Dual band (SII + OIII)", "Double bande (SII + OIII)", "Doppia banda (SII + OIII)", "Dualband (SII + OIII)"],
  "La IA está manejando Astro": ["The AI is driving Astro", "L’IA pilote Astro", "L’IA sta usando Astro", "Die KI steuert Astro"],
  "Solo Hα": ["Hα only", "Hα seul", "Solo Hα", "Nur Hα"],
  "Solo OIII": ["OIII only", "OIII seul", "Solo OIII", "Nur OIII"],
  "Solo SII": ["SII only", "SII seul", "Solo SII", "Nur SII"],
  "+ Añadir otra noche": ["+ Add another night", "+ Ajouter une autre nuit", "+ Aggiungi un'altra notte", "+ Weitere Nacht hinzufügen"],
  "En total: {} imágenes ({})": ["In total: {} images ({})", "Au total : {} images ({})", "In totale: {} immagini ({})", "Insgesamt: {} Bilder ({})"],
  "Ojo: las carpetas son de objetos distintos ({}).": [
    "Careful: the folders are of different objects ({}).", "Attention : les dossiers concernent des objets différents ({}).",
    "Attenzione: le cartelle sono di oggetti diversi ({}).", "Achtung: Die Ordner zeigen verschiedene Objekte ({})."],
  "Automático": ["Automatic", "Automatique", "Automatico", "Automatisch"],
  "Color natural reforzado con Hα y OIII": ["Natural colour enhanced with Hα and OIII", "Couleur naturelle renforcée par Hα et OIII", "Colore naturale rinforzato con Hα e OIII", "Natürliche Farbe, verstärkt mit Hα und OIII"],
  "HOO: hidrógeno en rojo, oxígeno en azul verdoso": ["HOO: hydrogen in red, oxygen in teal", "HOO : hydrogène en rouge, oxygène en bleu-vert", "HOO: idrogeno in rosso, ossigeno in verde-azzurro", "HOO: Wasserstoff rot, Sauerstoff blaugrün"],
  "SHO: paleta Hubble (dorado y azul)": ["SHO: Hubble palette (gold and blue)", "SHO : palette Hubble (or et bleu)", "SHO: palette Hubble (oro e blu)", "SHO: Hubble-Palette (Gold und Blau)"],
  "Filtros distintos: se apila cada uno aparte y se juntan así": [
    "Different filters: each one is stacked separately and combined like this", "Filtres différents : chacun est empilé à part puis combiné ainsi",
    "Filtri diversi: ciascuno si impila a parte e si combinano così", "Verschiedene Filter: Jeder wird einzeln gestackt und so kombiniert"],
  "Ya apiladas antes: {}": ["Already stacked: {}", "Déjà empilées : {}", "Già impilate: {}", "Bereits gestackt: {}"],
  "Abrir sin volver a apilar": ["Open without stacking again", "Ouvrir sans empiler à nouveau", "Apri senza impilare di nuovo", "Öffnen, ohne neu zu stacken"],
  "Carpeta del dark (opcional)": ["Dark folder (optional)", "Dossier du dark (facultatif)", "Cartella del dark (facoltativa)", "Dark-Ordner (optional)"],
  "Si no, se usa el de la carpeta de arriba": ["Otherwise the one in the folder above is used", "Sinon, celui du dossier ci-dessus est utilisé", "Altrimenti si usa quello della cartella sopra", "Sonst wird der aus dem Ordner oben verwendet"],
  "No usar esta carpeta": ["Don't use this folder", "Ne pas utiliser ce dossier", "Non usare questa cartella", "Diesen Ordner nicht verwenden"],
  "En esa carpeta no hay imágenes de dark": ["There are no dark images in that folder", "Ce dossier ne contient pas d'images de dark", "In quella cartella non ci sono immagini di dark", "In diesem Ordner sind keine Dark-Bilder"],
  "Con su master dark": ["With its master dark", "Avec son master dark", "Con il suo master dark", "Mit seinem Master-Dark"],
  "{} imagen de dark": ["{} dark image", "{} image de dark", "{} immagine di dark", "{} Dark-Bild"],
  "{} imágenes de dark: se juntarán en una": ["{} dark images: they will be combined into one", "{} images de dark : elles seront combinées en une", "{} immagini di dark: verranno unite in una", "{} Dark-Bilder: Sie werden zu einem zusammengefügt"],
  "Exigencia con las imágenes malas": ["Strictness with bad images", "Exigence envers les mauvaises images", "Severità con le immagini cattive", "Strenge bei schlechten Bildern"],
  "Permisiva: usa casi todas": ["Lenient: uses almost all of them", "Permissive : utilise presque toutes", "Permissiva: usa quasi tutte", "Großzügig: nutzt fast alle"],
  "Normal": ["Normal", "Normale", "Normale", "Normal"],
  "Estricta: solo las mejores": ["Strict: only the best", "Stricte : seulement les meilleures", "Severa: solo le migliori", "Streng: nur die besten"],
  "Abrir un apilado (FIT)…": ["Open a stack (FIT)…", "Ouvrir un empilement (FIT)…", "Apri un'immagine impilata (FIT)…", "Stack öffnen (FIT)…"],
  "Resultado": ["Result", "Résultat", "Risultato", "Ergebnis"],
  "Abierto: {}": ["Opened: {}", "Ouvert : {}", "Aperto: {}", "Geöffnet: {}"],
  " ({} imágenes)": [" ({} images)", " ({} images)", " ({} immagini)", " ({} Bilder)"],
  "Filtros: {}": ["Filters: {}", "Filtres : {}", "Filtri: {}", "Filter: {}"],
  "Usadas {} de {} imágenes": ["{} of {} images used", "{} images utilisées sur {}", "Usate {} di {} immagini", "{} von {} Bildern verwendet"],
  " de {} noches": [" from {} nights", " de {} nuits", " di {} notti", " aus {} Nächten"],
  "{} de exposición": ["{} of exposure", "{} de pose", "{} di esposizione", "{} Belichtung"],
  "Estrellas de {} px": ["Stars of {} px", "Étoiles de {} px", "Stelle di {} px", "Sterne mit {} px"],
  "{} % de puntos apartados (satélites, aviones)": ["{} % of points rejected (satellites, planes)", "{} % de points écartés (satellites, avions)", "{} % di punti scartati (satelliti, aerei)", "{} % der Punkte verworfen (Satelliten, Flugzeuge)"],
  "Hecho en {}": ["Done in {}", "Fait en {}", "Fatto in {}", "Erledigt in {}"],
  "guardado como {}": ["saved as {}", "enregistré sous {}", "salvato come {}", "gespeichert als {}"],
  "{} imágenes descartadas": ["{} images discarded", "{} images écartées", "{} immagini scartate", "{} Bilder verworfen"],

  // ---- demás pasos
  "Quitar solo los bordes con pocas imágenes": ["Remove only the edges with few images", "Supprimer seulement les bords avec peu d'images", "Togli solo i bordi con poche immagini", "Nur Ränder mit wenigen Bildern entfernen"],
  "Recortar además (%)": ["Crop further (%)", "Rogner en plus (%)", "Ritaglia ancora (%)", "Zusätzlich beschneiden (%)"],
  "Con IA (GraXpert), recomendado": ["With AI (GraXpert), recommended", "Avec IA (GraXpert), recommandé", "Con IA (GraXpert), consigliato", "Mit KI (GraXpert), empfohlen"],
  "Clásico (curva suave)": ["Classic (smooth curve)", "Classique (courbe douce)", "Classico (curva morbida)", "Klassisch (sanfte Kurve)"],
  "No tocar": ["Leave as is", "Ne pas toucher", "Non toccare", "Nicht ändern"],
  "Suavizado": ["Smoothing", "Lissage", "Smussatura", "Glättung"],
  "Complejidad de la curva": ["Curve complexity", "Complexité de la courbe", "Complessità della curva", "Kurvenkomplexität"],
  "Corregir esquinas oscuras (viñeteo) en vez de luz": [
    "Correct dark corners (vignetting) instead of light", "Corriger les coins sombres (vignetage) au lieu de la lumière",
    "Correggi gli angoli scuri (vignettatura) invece della luce", "Dunkle Ecken (Vignettierung) statt Licht korrigieren"],
  "Estrellas blancas de media (automático)": ["White stars on average (automatic)", "Étoiles blanches en moyenne (automatique)", "Stelle bianche in media (automatico)", "Im Mittel weiße Sterne (automatisch)"],
  "Temperatura: más azul ← → más cálido": ["Temperature: bluer ← → warmer", "Température : plus bleu ← → plus chaud", "Temperatura: più blu ← → più caldo", "Farbtemperatur: blauer ← → wärmer"],
  "Tinte: más verde ← → más magenta": ["Tint: greener ← → more magenta", "Teinte : plus vert ← → plus magenta", "Tinta: più verde ← → più magenta", "Tönung: grüner ← → magentafarbener"],
  "Brillo, contraste, saturación y curvas.": ["Brightness, contrast, saturation and curves.", "Luminosité, contraste, saturation et courbes.", "Luminosità, contrasto, saturazione e curve.", "Helligkeit, Kontrast, Sättigung und Kurven."],
  "Apilar imágenes sueltas": ["Stack single images", "Empiler des images brutes", "Impila immagini singole", "Einzelbilder stacken"],
  "Abrir un FIT ya apilado": ["Open an already stacked FIT", "Ouvrir un FIT déjà empilé", "Apri un FIT già impilato", "Bereits gestacktes FIT öffnen"],
  "Fichero FIT apilado": ["Stacked FIT file", "Fichier FIT empilé", "File FIT impilato", "Gestackte FIT-Datei"],
  "Primero haz el paso Estirado.": ["Do the Stretch step first.", "Faites d'abord l'étape Étirement.", "Prima fai il passo Stretching.", "Zuerst den Schritt Streckung ausführen."],
  "El cambio es fino: se ve a tamaño real (doble clic en la imagen) manteniendo pulsado «Antes».": [
    "The change is subtle: view at actual size (double-click the image) and hold «Before».",
    "Le changement est fin : regardez en taille réelle (double-clic sur l'image) en maintenant « Avant ».",
    "La modifica è fine: guardala a grandezza reale (doppio clic sull'immagine) tenendo premuto «Prima».",
    "Die Änderung ist fein: in Originalgröße ansehen (Doppelklick aufs Bild) und «Vorher» gedrückt halten."],
  "Carpeta de las imágenes": ["Images folder", "Dossier des images", "Cartella delle immagini", "Bilderordner"],
  "La del objeto, con todo lo de dentro": ["The object's folder, with everything inside", "Celui de l'objet, avec tout son contenu", "Quella dell'oggetto, con tutto il contenuto", "Der Ordner des Objekts, mit allem darin"],
  "Dentro puede haber varias noches, filtros y darks, en subcarpetas: se organizan solos.": [
    "It may hold several nights, filters and darks in subfolders: they are sorted out automatically.",
    "Il peut contenir plusieurs nuits, filtres et darks dans des sous-dossiers : tout est organisé automatiquement.",
    "Può contenere più notti, filtri e dark in sottocartelle: si organizzano da soli.",
    "Er kann mehrere Nächte, Filter und Darks in Unterordnern enthalten: alles wird automatisch sortiert."],
  "Buscando imágenes…": ["Looking for images…", "Recherche des images…", "Ricerca delle immagini…", "Bilder werden gesucht…"],
  "Objeto": ["Object", "Objet", "Oggetto", "Objekt"],
  "sin nombre": ["no name", "sans nom", "senza nome", "ohne Namen"],
  "En esa carpeta no hay imágenes sueltas (FIT).": ["There are no single images (FIT) in that folder.", "Ce dossier ne contient aucune image brute (FIT).", "In quella cartella non ci sono immagini singole (FIT).", "In diesem Ordner gibt es keine Einzelbilder (FIT)."],
  "No existe la carpeta {}": ["Folder {} does not exist", "Le dossier {} n'existe pas", "La cartella {} non esiste", "Der Ordner {} existiert nicht"],
  "dark de «{}»": ["dark from «{}»", "dark de « {} »", "dark da «{}»", "Dark aus «{}»"],
  "con su master dark": ["with its master dark", "avec son master dark", "con il suo master dark", "mit seinem Master-Dark"],
  "sin fecha": ["no date", "sans date", "senza data", "ohne Datum"],
  "(la carpeta elegida)": ["(the chosen folder)", "(le dossier choisi)", "(la cartella scelta)", "(der gewählte Ordner)"],
  "Si no, el que se encuentre dentro": ["Otherwise, the one found inside", "Sinon, celui trouvé à l'intérieur", "Altrimenti, quello trovato dentro", "Sonst das darin gefundene"],
  "Marca al menos un grupo de imágenes.": ["Tick at least one group of images.", "Cochez au moins un groupe d'images.", "Seleziona almeno un gruppo di immagini.", "Mindestens eine Bildgruppe ankreuzen."],
  "Rojo": ["Red", "Rouge", "Rosso", "Rot"],
  "Verde": ["Green", "Vert", "Verde", "Grün"],
  "Azul": ["Blue", "Bleu", "Blu", "Blau"],
  "Quitar tono verde": ["Remove green cast", "Supprimer la dominante verte", "Togli la dominante verde", "Grünstich entfernen"],
  "No": ["No", "Non", "No", "Nein"],
  "Solo estrellas": ["Stars only", "Étoiles seulement", "Solo stelle", "Nur Sterne"],
  "Galaxia o nebulosa": ["Galaxy or nebula", "Galaxie ou nébuleuse", "Galassia o nebulosa", "Galaxie oder Nebel"],
  "Las dos cosas": ["Both", "Les deux", "Entrambi", "Beides"],
  "Fuerza": ["Strength", "Force", "Intensità", "Stärke"],
  "Tamaño de las estrellas (px)": ["Star size (px)", "Taille des étoiles (px)", "Dimensione delle stelle (px)", "Sterngröße (px)"],
  "Quitar ruido": ["Remove noise", "Réduire le bruit", "Riduci il rumore", "Rauschen entfernen"],
  "Brillo del cielo": ["Sky brightness", "Luminosité du ciel", "Luminosità del cielo", "Himmelshelligkeit"],
  "Más color en las estrellas": ["More colour in the stars", "Plus de couleur dans les étoiles", "Più colore nelle stelle", "Mehr Farbe in den Sternen"],
  "Proteger el centro brillante": ["Protect the bright core", "Protéger le centre brillant", "Proteggi il centro luminoso", "Helles Zentrum schützen"],
  "Corte del negro": ["Black point", "Point noir", "Punto del nero", "Schwarzpunkt"],
  "StarNet2 {} instalado.": ["StarNet2 {} installed.", "StarNet2 {} installé.", "StarNet2 {} installato.", "StarNet2 {} installiert."],
  "StarNet2 no está instalado. Se descarga de su web oficial y se instala aparte, con su licencia.": [
    "StarNet2 is not installed. It is downloaded from its official website and installed separately, with its own licence.",
    "StarNet2 n'est pas installé. Il se télécharge depuis son site officiel et s'installe à part, avec sa propre licence.",
    "StarNet2 non è installato. Si scarica dal suo sito ufficiale e si installa a parte, con la sua licenza.",
    "StarNet2 ist nicht installiert. Es wird von seiner offiziellen Website heruntergeladen und separat mit eigener Lizenz installiert."],
  "Instalar StarNet2": ["Install StarNet2", "Installer StarNet2", "Installa StarNet2", "StarNet2 installieren"],
  "Comprobar": ["Check", "Vérifier", "Verifica", "Prüfen"],
  "Dejarlas como están": ["Leave them as they are", "Les laisser telles quelles", "Lasciale come sono", "So lassen"],
  "Más pequeñas y suaves": ["Smaller and softer", "Plus petites et plus douces", "Più piccole e morbide", "Kleiner und weicher"],
  "Quitarlas": ["Remove them", "Les supprimer", "Toglile", "Entfernen"],
  "Encoger (px)": ["Shrink (px)", "Réduire (px)", "Rimpicciolisci (px)", "Verkleinern (px)"],
  "Brillo de las estrellas": ["Star brightness", "Luminosité des étoiles", "Luminosità delle stelle", "Sternhelligkeit"],
  "Brillo": ["Brightness", "Luminosité", "Luminosità", "Helligkeit"],
  "Contraste": ["Contrast", "Contraste", "Contrasto", "Kontrast"],
  "Saturación": ["Saturation", "Saturation", "Saturazione", "Sättigung"],
  "Negro": ["Black", "Noir", "Nero", "Schwarz"],
  "Curvas": ["Curves", "Courbes", "Curve", "Kurven"],
  "Volver a la recta": ["Back to a straight line", "Revenir à la droite", "Torna alla retta", "Zurück zur Geraden"],
  "Clic para añadir un punto y arrástralo; doble clic lo quita.": [
    "Click to add a point and drag it; double-click removes it.", "Cliquez pour ajouter un point et faites-le glisser ; double-clic pour le supprimer.",
    "Clic per aggiungere un punto e trascinalo; doppio clic lo toglie.", "Klicken, um einen Punkt hinzuzufügen, und ziehen; Doppelklick entfernt ihn."],
  "Carpeta": ["Folder", "Dossier", "Cartella", "Ordner"],
  "Nombre": ["Name", "Nom", "Nome", "Name"],
  "JPG (para ver y compartir)": ["JPG (to view and share)", "JPG (pour voir et partager)", "JPG (per vedere e condividere)", "JPG (zum Ansehen und Teilen)"],
  "TIFF de 16 bits (para retocar)": ["16-bit TIFF (for editing)", "TIFF 16 bits (pour retoucher)", "TIFF a 16 bit (per ritoccare)", "16-Bit-TIFF (zum Bearbeiten)"],
  "FIT (datos completos)": ["FIT (full data)", "FIT (données complètes)", "FIT (dati completi)", "FIT (vollständige Daten)"],
  "Guardar también «sin estrellas» y «solo estrellas»": [
    "Also save “starless” and “stars only”", "Enregistrer aussi « sans étoiles » et « étoiles seules »",
    "Salva anche «senza stelle» e «solo stelle»", "Auch „ohne Sterne“ und „nur Sterne“ speichern"],
  "Guardado": ["Saved", "Enregistré", "Salvato", "Gespeichert"],
  "Abrir la carpeta": ["Open the folder", "Ouvrir le dossier", "Apri la cartella", "Ordner öffnen"],

  // ---- avisos de la pantalla
  "Primero apila las imágenes o abre un apilado.": ["First stack the images or open a stack.", "Empilez d'abord les images ou ouvrez un empilement.", "Prima impila le immagini o apri un'immagine impilata.", "Stacken Sie zuerst die Bilder oder öffnen Sie einen Stack."],
  "Quitando degradados": ["Removing gradients", "Suppression des gradients", "Rimozione dei gradienti", "Gradienten werden entfernt"],
  "Dando nitidez con IA": ["Sharpening with AI", "Netteté par IA", "Nitidezza con IA", "Schärfen mit KI"],
  "Quitando ruido con IA": ["Denoising with AI", "Réduction du bruit par IA", "Riduzione del rumore con IA", "Entrauschen mit KI"],
  "Quitando estrellas con StarNet2": ["Removing stars with StarNet2", "Suppression des étoiles avec StarNet2", "Rimozione delle stelle con StarNet2", "Sterne werden mit StarNet2 entfernt"],
  "Calibrando el color": ["Calibrating colour", "Calibrage de la couleur", "Calibrazione del colore", "Farbe wird kalibriert"],
  "Aplicando…": ["Applying…", "Application…", "Applicazione…", "Wird angewendet…"],
  "Primero pulsa «Apilar» o abre un apilado.": ["First press “Stack” or open a stack.", "Cliquez d'abord sur « Empiler » ou ouvrez un empilement.", "Prima premi «Impila» o apri un'immagine impilata.", "Klicken Sie zuerst auf „Stacken“ oder öffnen Sie einen Stack."],
  "Elige primero la carpeta de las imágenes sueltas.": ["First choose the folder of the individual images.", "Choisissez d'abord le dossier des images individuelles.", "Scegli prima la cartella delle immagini singole.", "Wählen Sie zuerst den Ordner der Einzelbilder."],
  "Preparando…": ["Preparing…", "Préparation…", "Preparazione…", "Vorbereitung…"],
  "Apilado: {} de {} imágenes.": ["Stacked: {} of {} images.", "Empilé : {} images sur {}.", "Impilato: {} di {} immagini.", "Gestackt: {} von {} Bildern."],
  "Abriendo…": ["Opening…", "Ouverture…", "Apertura…", "Wird geöffnet…"],
  "Descargando la IA de GraXpert": ["Downloading GraXpert's AI", "Téléchargement de l'IA de GraXpert", "Download dell'IA di GraXpert", "KI von GraXpert wird heruntergeladen"],
  "Ya está la IA de {}.": ["The AI for {} is ready.", "L'IA de {} est prête.", "L'IA di {} è pronta.", "Die KI für {} ist bereit."],
  "Descargando StarNet2 de su web oficial": ["Downloading StarNet2 from its official website", "Téléchargement de StarNet2 depuis son site officiel", "Download di StarNet2 dal suo sito ufficiale", "StarNet2 wird von der offiziellen Website heruntergeladen"],
  "Se ha abierto el instalador de StarNet2. Acepta su licencia, termina la instalación y pulsa «Comprobar».": [
    "The StarNet2 installer has opened. Accept its licence, finish the installation and press “Check”.",
    "L'installateur de StarNet2 s'est ouvert. Acceptez sa licence, terminez l'installation et cliquez sur « Vérifier ».",
    "Si è aperto l'installer di StarNet2. Accetta la licenza, completa l'installazione e premi «Verifica».",
    "Das Installationsprogramm von StarNet2 wurde geöffnet. Akzeptieren Sie die Lizenz, schließen Sie die Installation ab und klicken Sie auf „Prüfen“."],
  "Marca al menos un formato.": ["Tick at least one format.", "Cochez au moins un format.", "Seleziona almeno un formato.", "Wählen Sie mindestens ein Format."],
  "Guardando…": ["Saving…", "Enregistrement…", "Salvataggio…", "Wird gespeichert…"],
  "Guardado: {} fichero(s).": ["Saved: {} file(s).", "Enregistré : {} fichier(s).", "Salvato: {} file.", "Gespeichert: {} Datei(en)."],
  "Se olvida la imagen y todos los pasos hechos. Lo que ya está guardado en disco (el apilado y lo exportado) no se borra.": [
    "The image and all the steps done are forgotten. What is already saved on disk (the stack and the exported files) is not deleted.",
    "L'image et toutes les étapes faites sont oubliées. Ce qui est déjà enregistré sur le disque (l'empilement et les exports) n'est pas supprimé.",
    "Si dimenticano l'immagine e tutti i passi fatti. Ciò che è già salvato su disco (l'immagine impilata e quelle esportate) non viene cancellato.",
    "Das Bild und alle erledigten Schritte werden vergessen. Was bereits gespeichert ist (der Stack und die Exporte), wird nicht gelöscht."],
  "Cancelar": ["Cancel", "Annuler", "Annulla", "Abbrechen"],

  // ---- lo que dice el programa por dentro (avisos, fases y motivos)
  "Juntando las imágenes de dark": ["Combining the dark images", "Combinaison des images de dark", "Unione delle immagini di dark", "Dark-Bilder werden zusammengefügt"],
  "Parado.": ["Stopped.", "Arrêté.", "Fermato.", "Angehalten."],
  "parado": ["stopped", "arrêté", "fermato", "angehalten"],
  "Apilado parado.": ["Stacking stopped.", "Empilement arrêté.", "Impilamento fermato.", "Stacken angehalten."],
  "{} no tiene el mismo tamaño que los demás darks.": ["{} is not the same size as the other darks.", "{} n'a pas la même taille que les autres darks.", "{} non ha le stesse dimensioni degli altri dark.", "{} hat nicht dieselbe Größe wie die anderen Darks."],
  "{} imágenes de dark juntadas": ["{} dark images combined", "{} images de dark combinées", "{} immagini di dark unite", "{} Dark-Bilder zusammengefügt"],
  "Elige al menos una carpeta de imágenes sueltas.": ["Choose at least one folder of individual images.", "Choisissez au moins un dossier d'images individuelles.", "Scegli almeno una cartella di immagini singole.", "Wählen Sie mindestens einen Ordner mit Einzelbildern."],
  "En la carpeta {} no hay imágenes sueltas (FIT).": ["There are no individual images (FIT) in the folder {}.", "Le dossier {} ne contient pas d'images individuelles (FIT).", "Nella cartella {} non ci sono immagini singole (FIT).", "Im Ordner {} sind keine Einzelbilder (FIT)."],
  "Hacen falta al menos dos imágenes sueltas (FIT) para apilar.": ["At least two individual images (FIT) are needed to stack.", "Il faut au moins deux images individuelles (FIT) pour empiler.", "Servono almeno due immagini singole (FIT) per impilare.", "Zum Stacken werden mindestens zwei Einzelbilder (FIT) benötigt."],
  "Las imágenes de {} son de otro tamaño que las de la primera carpeta.": [
    "The images in {} are a different size from those in the first folder.", "Les images de {} n'ont pas la même taille que celles du premier dossier.",
    "Le immagini di {} hanno dimensioni diverse da quelle della prima cartella.", "Die Bilder in {} haben eine andere Größe als die im ersten Ordner."],
  "Midiendo las imágenes": ["Measuring the images", "Mesure des images", "Misurazione delle immagini", "Bilder werden vermessen"],
  "pocas estrellas ({})": ["few stars ({})", "peu d'étoiles ({})", "poche stelle ({})", "wenige Sterne ({})"],
  "estrellas gordas o movidas ({} px)": ["bloated or trailed stars ({} px)", "étoiles grosses ou bougées ({} px)", "stelle grosse o mosse ({} px)", "aufgeblähte oder verwackelte Sterne ({} px)"],
  "cielo con nubes o claridad": ["clouds or bright sky", "ciel nuageux ou clair", "cielo con nuvole o chiarore", "Wolken oder heller Himmel"],
  "Alineando": ["Aligning", "Alignement", "Allineamento", "Ausrichten"],
  "no encaja bien ({} estrellas, error {} px)": ["does not fit well ({} stars, error {} px)", "ne s'aligne pas bien ({} étoiles, erreur {} px)", "non combacia bene ({} stelle, errore {} px)", "passt nicht gut ({} Sterne, Fehler {} px)"],
  "no se pudo alinear": ["could not be aligned", "impossible à aligner", "non è stato possibile allinearla", "konnte nicht ausgerichtet werden"],
  "Quedan menos de dos imágenes válidas: prueba con la exigencia «permisiva».": [
    "Fewer than two valid images remain: try the “lenient” strictness.", "Il reste moins de deux images valides : essayez l'exigence « permissive ».",
    "Restano meno di due immagini valide: prova con la severità «permissiva».", "Es bleiben weniger als zwei gültige Bilder: Versuchen Sie die Strenge „großzügig“."],
  "Sumando (1.ª pasada)": ["Adding up (1st pass)", "Addition (1re passe)", "Somma (1ª passata)", "Summieren (1. Durchgang)"],
  "Sumando {} (1.ª pasada)": ["Adding up {} (1st pass)", "Addition {} (1re passe)", "Somma {} (1ª passata)", "Summieren {} (1. Durchgang)"],
  "Sumando sin satélites (2.ª pasada)": ["Adding up without satellites (2nd pass)", "Addition sans satellites (2e passe)", "Somma senza satelliti (2ª passata)", "Summieren ohne Satelliten (2. Durchgang)"],
  "Sumando {} sin satélites (2.ª pasada)": ["Adding up {} without satellites (2nd pass)", "Addition {} sans satellites (2e passe)", "Somma {} senza satelliti (2ª passata)", "Summieren {} ohne Satelliten (2. Durchgang)"],
  "Del filtro {} quedan menos de dos imágenes válidas.": ["Fewer than two valid images remain for the {} filter.", "Il reste moins de deux images valides pour le filtre {}.", "Del filtro {} restano meno di due immagini valide.", "Für den Filter {} bleiben weniger als zwei gültige Bilder."],
  "Juntando los filtros": ["Combining the filters", "Combinaison des filtres", "Unione dei filtri", "Filter werden kombiniert"],
  "doble banda": ["dual band", "double bande", "doppia banda", "Dualband"],
  "doble banda SII": ["SII dual band", "double bande SII", "doppia banda SII", "SII-Dualband"],
  "normal": ["normal", "normal", "normale", "normal"],
  "paleta Hubble (SHO)": ["Hubble palette (SHO)", "palette Hubble (SHO)", "palette Hubble (SHO)", "Hubble-Palette (SHO)"],
  "color natural reforzado": ["enhanced natural colour", "couleur naturelle renforcée", "colore naturale rinforzato", "verstärkte natürliche Farbe"],
  "{}: cabecera incompleta ({})": ["{}: incomplete header ({})", "{} : en-tête incomplet ({})", "{}: intestazione incompleta ({})", "{}: unvollständiger Header ({})"],
  "{}: no parece un FIT": ["{}: does not look like a FIT file", "{} : ne semble pas être un FIT", "{}: non sembra un FIT", "{}: scheint keine FIT-Datei zu sein"],
  "{}: no es una imagen": ["{}: is not an image", "{} : n'est pas une image", "{}: non è un'immagine", "{}: ist kein Bild"],
  "{}: datos incompletos ({})": ["{}: incomplete data ({})", "{} : données incomplètes ({})", "{}: dati incompleti ({})", "{}: unvollständige Daten ({})"],
  "{}: BITPIX {} no admitido": ["{}: BITPIX {} not supported", "{} : BITPIX {} non pris en charge", "{}: BITPIX {} non supportato", "{}: BITPIX {} nicht unterstützt"],
  "Es una imagen suelta sin revelar: ábrela desde «Apilar», eligiendo su carpeta.": [
    "This is an individual raw image: open it from “Stack”, choosing its folder.", "C'est une image individuelle brute : ouvrez-la depuis « Empiler », en choisissant son dossier.",
    "È un'immagine singola grezza: aprila da «Impila», scegliendo la sua cartella.", "Das ist ein unentwickeltes Einzelbild: Öffnen Sie es über „Stacken“, indem Sie seinen Ordner wählen."],
  "No hay carpeta para guardar los modelos.": ["There is no folder to save the models.", "Il n'y a pas de dossier pour enregistrer les modèles.", "Non c'è una cartella per salvare i modelli.", "Es gibt keinen Ordner zum Speichern der Modelle."],
  "No se pudo descargar la IA: {}": ["The AI could not be downloaded: {}", "Impossible de télécharger l'IA : {}", "Impossibile scaricare l'IA: {}", "Die KI konnte nicht heruntergeladen werden: {}"],
  "No se pudo descargar la IA ({}).": ["The AI could not be downloaded ({}).", "Impossible de télécharger l'IA ({}).", "Impossibile scaricare l'IA ({}).", "Die KI konnte nicht heruntergeladen werden ({})."],
  "Descarga parada.": ["Download stopped.", "Téléchargement arrêté.", "Download fermato.", "Download angehalten."],
  "La descarga se cortó: {}": ["The download was interrupted: {}", "Le téléchargement a été interrompu : {}", "Il download si è interrotto: {}", "Der Download wurde unterbrochen: {}"],
  "La IA descargada no coincide con la original; se ha borrado. Prueba otra vez.": [
    "The downloaded AI does not match the original; it has been deleted. Try again.", "L'IA téléchargée ne correspond pas à l'originale ; elle a été supprimée. Réessayez.",
    "L'IA scaricata non corrisponde all'originale; è stata cancellata. Riprova.", "Die heruntergeladene KI stimmt nicht mit dem Original überein und wurde gelöscht. Versuchen Sie es erneut."],
  "No se pudo cargar el modelo de IA: {}": ["The AI model could not be loaded: {}", "Impossible de charger le modèle d'IA : {}", "Impossibile caricare il modello di IA: {}", "Das KI-Modell konnte nicht geladen werden: {}"],
  "Fallo de la IA: {}": ["AI failure: {}", "Échec de l'IA : {}", "Errore dell'IA: {}", "KI-Fehler: {}"],
  "Guardando el apilado": ["Saving the stack", "Enregistrement de l'empilement", "Salvataggio dell'immagine impilata", "Stack wird gespeichert"],
  "Falta la IA de quitar degradados: descárgala con el botón de este paso.": [
    "The gradient removal AI is missing: download it with this step's button.", "L'IA de suppression des gradients manque : téléchargez-la avec le bouton de cette étape.",
    "Manca l'IA per rimuovere i gradienti: scaricala con il pulsante di questo passo.", "Die KI zur Gradientenentfernung fehlt: Laden Sie sie mit der Schaltfläche dieses Schritts herunter."],
  "Quitando degradados con IA": ["Removing gradients with AI", "Suppression des gradients par IA", "Rimozione dei gradienti con IA", "Gradienten werden mit KI entfernt"],
  "Falta la IA de nitidez de estrellas: descárgala con el botón de este paso.": [
    "The star sharpening AI is missing: download it with this step's button.", "L'IA de netteté des étoiles manque : téléchargez-la avec le bouton de cette étape.",
    "Manca l'IA di nitidezza delle stelle: scaricala con il pulsante di questo passo.", "Die KI für Sternschärfe fehlt: Laden Sie sie mit der Schaltfläche dieses Schritts herunter."],
  "Afinando estrellas con IA": ["Sharpening stars with AI", "Netteté des étoiles par IA", "Nitidezza delle stelle con IA", "Sterne werden mit KI geschärft"],
  "Falta la IA de nitidez: descárgala con el botón de este paso.": [
    "The sharpening AI is missing: download it with this step's button.", "L'IA de netteté manque : téléchargez-la avec le bouton de cette étape.",
    "Manca l'IA di nitidezza: scaricala con il pulsante di questo passo.", "Die Schärfe-KI fehlt: Laden Sie sie mit der Schaltfläche dieses Schritts herunter."],
  "Falta la IA de quitar ruido: descárgala con el botón de este paso.": [
    "The denoising AI is missing: download it with this step's button.", "L'IA de réduction du bruit manque : téléchargez-la avec le bouton de cette étape.",
    "Manca l'IA per ridurre il rumore: scaricala con il pulsante di questo passo.", "Die Entrauschungs-KI fehlt: Laden Sie sie mit der Schaltfläche dieses Schritts herunter."],
  "StarNet2 no está instalado: pulsa «Instalar StarNet2».": ["StarNet2 is not installed: press “Install StarNet2”.", "StarNet2 n'est pas installé : cliquez sur « Installer StarNet2 ».", "StarNet2 non è installato: premi «Installa StarNet2».", "StarNet2 ist nicht installiert: Klicken Sie auf „StarNet2 installieren“."],
  "Primero apila o abre una imagen.": ["First stack or open an image.", "Empilez ou ouvrez d'abord une image.", "Prima impila o apri un'immagine.", "Stacken oder öffnen Sie zuerst ein Bild."],
  "imagen vacía": ["empty image", "image vide", "immagine vuota", "leeres Bild"],
  "No hay imagen que guardar.": ["There is no image to save.", "Il n'y a pas d'image à enregistrer.", "Non c'è un'immagine da salvare.", "Es gibt kein Bild zum Speichern."],
  "Modelo desconocido.": ["Unknown model.", "Modèle inconnu.", "Modello sconosciuto.", "Unbekanntes Modell."],
  "No se pudo arrancar StarNet2: {}": ["StarNet2 could not be started: {}", "Impossible de lancer StarNet2 : {}", "Impossibile avviare StarNet2: {}", "StarNet2 konnte nicht gestartet werden: {}"],
  "StarNet2 no terminó bien.\n{}": ["StarNet2 did not finish properly.\n{}", "StarNet2 ne s'est pas terminé correctement.\n{}", "StarNet2 non è terminato correttamente.\n{}", "StarNet2 wurde nicht korrekt beendet.\n{}"],
  "No se pudo consultar la web de StarNet2: {}": ["The StarNet2 website could not be reached: {}", "Impossible de consulter le site de StarNet2 : {}", "Impossibile consultare il sito di StarNet2: {}", "Die Website von StarNet2 ist nicht erreichbar: {}"],
  "Respuesta rara de la web de StarNet2: {}": ["Unexpected reply from the StarNet2 website: {}", "Réponse inattendue du site de StarNet2 : {}", "Risposta inattesa dal sito di StarNet2: {}", "Unerwartete Antwort der StarNet2-Website: {}"],
  "La web de StarNet2 no ofrece instalador para este sistema.": ["The StarNet2 website offers no installer for this system.", "Le site de StarNet2 ne propose pas d'installateur pour ce système.", "Il sito di StarNet2 non offre un installer per questo sistema.", "Die StarNet2-Website bietet kein Installationsprogramm für dieses System."],
  "Descarga fallida: {}": ["Download failed: {}", "Échec du téléchargement : {}", "Download non riuscito: {}", "Download fehlgeschlagen: {}"],
  "Descarga cortada: {}": ["Download interrupted: {}", "Téléchargement interrompu : {}", "Download interrotto: {}", "Download unterbrochen: {}"],
  "El fichero descargado no coincide con el oficial; no se instala.": ["The downloaded file does not match the official one; it will not be installed.", "Le fichier téléchargé ne correspond pas à l'officiel ; il ne sera pas installé.", "Il file scaricato non corrisponde a quello ufficiale; non viene installato.", "Die heruntergeladene Datei stimmt nicht mit der offiziellen überein und wird nicht installiert."],
  "No se pudo abrir el instalador: {}": ["The installer could not be opened: {}", "Impossible d'ouvrir l'installateur : {}", "Impossibile aprire l'installer: {}", "Das Installationsprogramm konnte nicht geöffnet werden: {}"],
};

// Texto en el idioma elegido; {} (o {0}, {1}…) se rellenan con los datos, en orden.
function t(clave, ...datos) {
  let s = clave;
  if (IDIOMA !== "es") {
    const fila = TXT[clave];
    if (fila && fila[COL[IDIOMA]] != null) s = fila[COL[IDIOMA]];
  }
  let i = 0;
  return s.replace(/\{(\d*)\}/g, (_, n) => String(datos[n === "" ? i++ : +n] ?? ""));
}

// Lo que llega del programa (avisos, fases, motivos): se busca su plantilla y se traduce con sus datos.
const PLANTILLAS = Object.keys(TXT)
  .filter((k) => k.includes("{}"))
  // las más concretas primero: «{} de {}» no debe tragarse a «Del filtro {} quedan…»
  .sort((a, b) => b.replace(/\{\}/g, "").length - a.replace(/\{\}/g, "").length)
  .map((k) => [new RegExp("^" + k.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\\\{\\\}/g, "(.+?)") + "$", "s"), k]);
function tr(msg) {
  msg = String(msg ?? "");
  if (IDIOMA === "es" || !msg) return msg;
  if (TXT[msg]) return t(msg);
  for (const [re, k] of PLANTILLAS) {
    const m = msg.match(re);
    if (m) return t(k, ...m.slice(1).map((x) => (TXT[x] ? t(x) : x)));
  }
  return msg;
}
// «doble banda + normal → color natural reforzado»
function trFiltros(s) {
  return String(s || "").split(" → ").map((parte) => parte.split(" + ").map(tr).join(" + ")).join(" → ");
}
