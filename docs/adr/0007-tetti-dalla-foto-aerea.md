# 0007 — I tetti come si vedono dall'alto

**Stato:** accettata (28 dicembre 2026)

## Il problema

La mappa non dice di che colore è un tetto (in tutta Rimini `roof:colour` non
c'è mai) né di che cosa è coperto. Il gioco tirava a sorte fra i colori dei
coppi: ogni tetto era a falde e di cotto, anche le terrazze grigie dei palazzi
del Novecento. Dall'alto la città sembrava un'altra.

## La decisione

L'ortofoto della Regione (`data/regione/ortofoto.jpg`, un punto al metro, con
`ortofoto.json` che dice dove sta: vedi `DATI.md`) viene **guardata
all'importazione**, edificio per edificio e corpo per corpo
(`crates/osm/src/photo.rs`):

1. **Via la foschia.** Canale per canale, ciò che mostrano i punti più scuri
   (5 su mille) diventa nero e ciò che mostrano i più chiari (1 su mille)
   bianco. Senza, i coppi escono rosa pallido: fra l'aereo e la città c'è
   aria. Solo numeri interi: stessa foto, stessi colori su ogni macchina.
2. **Dentro il contorno**, a un metro e mezzo dai muri (in una foto i muri
   pendono e lungo il bordo si vede la strada), ogni punto è: ombra (non dice
   niente), chioma d'albero (neanche), **cotto** (più rosso che blu di almeno
   un decimo) o **altro** (grigi, bianchi, neri).
3. **Vince la maggioranza**, e il colore del tetto è il valore di mezzo dei
   soli punti di quel tipo: mescolando cotto e grigio verrebbe un fango che
   nessun tetto ha.
4. Il colore va in `roof_colour`. Se non si vede cotto, la mappa non dice la
   forma e l'edificio è una casa o un palazzo, il tetto è una **terrazza**
   (`RoofShape::Flat`) di quel colore; chiese, torri e fortezze tengono la
   loro forma.

Ciò che scrive la mappa (o `correzioni.json`) vince sempre: la foto riempie
solo i silenzi. La foto **non si vede nel gioco**: se ne ricavano colori.

Su Rimini: 5.632 tetti visti su 5.689 (3.958 a coppi, 1.674 d'altro);
l'importazione resta sui 3 secondi.

## Dipendenze

`rimini-osm` legge il JPEG con `jpeg-decoder`, che la repo usava già per le
texture (`rimini-scans`). Gli si chiede la variante `platform_independent`:
il determinismo (regola 5) vale anche per i colori letti da una foto, e le
versioni vettoriali del decodificatore possono dare un'unità in più o in meno
da un processore all'altro.

## Limiti accettati

- **Un colore per corpo.** I corpi vengono dalle altezze (ADR 0006), non dai
  colori: un corpo metà cotto e metà terrazza prende il colore della
  maggioranza. Dividere anche per colore è in roadmap.
- **«Niente cotto» = terrazza** è una stima: un capannone con la lamiera a
  due falde diventa piatto. Dove conta si corregge con `roof:shape` in
  `correzioni.json`.
- **Un punto al metro.** Baracche e tettoie sotto i 20 m² si giudicano su
  quattro punti. Il servizio ha anche i 20 cm: servono per la segnaletica e
  gli stalli a terra, non per il colore di un tetto.
- La foto pesa 2,4 MB dentro il programma. Va bene così.

## Alternative scartate

- **Stendere la foto sui tetti come texture.** Le ombre di quel giorno
  resterebbero dipinte, i muri che pendono finirebbero sulle falde, e da
  vicino un punto al metro è una macchia. Il colore vero su una texture
  pulita rende meglio a ogni distanza.
- **Calcolare i colori nello script Python** e salvarli per edificio: i corpi
  nascono in Rust all'importazione, lo script non li conosce.
