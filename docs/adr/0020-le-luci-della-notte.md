# 0020 — Le luci della notte: dati della mappa, resa di chi disegna

**Stato**: accettata.

## Contesto

Una fotografia dell'Arco d'Augusto di sera fa da riferimento: cielo blu scuro,
fari dal basso, lampioni caldi sulle case, finestre accese.
Questa repo costruisce la mappa e il gioco starà altrove (ADR 0012): se la notte
fosse solo un trucco della pagina di anteprima, andrebbe rifatta. E la pagina
gira su un telefono, con milioni di triangoli: le luci vere che regge si contano
sulle dita.

Sulla mappa di Rimini ci sono 134 lampioni, quasi tutti in piazza Tre Martiri,
alla stazione e lungo due viali; in piazza Cavour e al ponte di Tiberio nessuno.

## Decisione

- **Una luce è un dato** (`rimini_domain::light::Light`): che cos'è (lampione,
  lanterna su un muro, faro), dove, quanto è alta, da che parte guarda, di che
  colore, fin dove arriva, e **chi lo dice** (`Known`): la mappa
  (`OnTheMap`), qualcuno che l'ha vista accesa o ne ha visto l'effetto
  (`Seen`), nessuno (`Estimated`). Come i comignoli (ADR 0017).
- **Quelle viste** si scrivono in `correzioni.json` con le parole della mappa
  (`light_source=floodlight|lantern`, `light:*`). I lampioni della mappa danno
  luce perché ci sono.
- **Dove nessuno ha guardato, stimate** (`light::of_the_town`): una lanterna sul
  muro di una casa ogni 26 m, da una parte e dall'altra, prima attorno alle
  piazze; lungo una carreggiata senza case, un lampione alto 8 m sul bordo. Mai
  vicino a una luce che c'è già. Sempre le stesse, col seme della strada.
- **Di giorno non si disegna niente per una luce stimata.** Un palo dove nessuno
  l'ha visto sarebbe un oggetto inventato. Di notte la pagina mette sotto le
  lampade stimate lungo le strade un palo sottile, o starebbero per aria.
- **Come si vede la notte non è un dato**: cielo, luce d'ambiente, aloni, quali
  finestre sono accese stanno in `web/app.js`. Il pacchetto porta `luci.json` e
  nient'altro: chi ha un motore vero le accende come sa.

## Come la pagina regge oltre mille luci

- Ciò che i lampioni illuminano è **calcolato una volta, visto dall'alto**
  (`worldgen::lamplight`): quadrati di un metro e mezzo che dicono quanta luce
  arriva, da che parte e da che quota. Un punto disegnato interroga il quadrato
  che ha davanti: **una lettura**, che i lampioni siano dieci o duemila. Con
  direzione e quota si illuminano anche i muri, i portici e i rilievi, ognuno per
  come è girato. Le case fermano la luce.
- **La luce passa sotto i portici**, dovunque si cammina, e le lampade di un
  portico rischiarano la strada davanti. I tetti sopra non la prendono: la pianta
  è una sola, e lo shader guarda se il punto sta sopra la lampada.
- **I fari dei monumenti** e quelli che illuminano piazza Cavour dai merli si
  calcolano uno per uno nello shader, i sedici più vicini, e solo dentro il cerchio che illuminano.
- **Gli aloni** sono una sola chiamata di disegno; le finestre un numero per
  finestra, deciso dal posto in cui sta.
- **La potenza è del palo, e le somme si smorzano.** Due lampade sullo stesso
  palo si dividono la luce di una (portata 14,1 m invece di 20: la forza va col
  quadrato). Dove le pozze di più lampioni si sovrappongono la luce si somma
  fino a 0,15 e poi sempre meno, mai oltre 0,3 (e 0,4 a terra, dove sotto una
  lampada bassa ne arriva di più): come fa l'occhio, che si regola
  su ciò che è acceso. La soglia viene dalle foto serali libere: il suolo più
  chiaro sotto i lampioni è 196 176 124 (davanti al Duomo). Una prova guarda
  Rimini intera: nessuna chiazza chiara più larga di 400 m² (piazza Tre Martiri
  coi suoi pali a due bracci ne faceva una di 2.100).
- **Tutto sta dietro `#ifdef NOTTE`** e l'immagine (`notte-1.bin`) si scarica solo
  a chi preme il bottone: di giorno lo shader è lo stesso di prima, e le catture
  sono identiche punto per punto.

## Scartate

- **Luci vere di three.js** (`PointLight`, `SpotLight`): ogni luce si paga su ogni
  punto dello schermo; con otto un telefono è già in ginocchio, e otto non
  illuminano una piazza.
- **Luce cotta nei colori dei vertici**: un muro ha quattro vertici in venti metri;
  una pozza di luce non ci sta.
- **Una mappa di luce per ogni superficie** (lightmap): servirebbero altre UV e
  decine di megabyte.

## Conseguenze

- La luce dei lampioni non fa ombre, e quella dei fari attraversa ciò che ha
  davanti (una colonna non fa ombra sul muro dietro).
- Due lampade di colore diverso vicine: la pagina usa un colore solo per tutti i
  lampioni. Nei dati ognuna ha il suo.
- Chi fotografa una piazza di sera può sostituire le stime: ogni luce vista
  allontana quelle stimate (17 m).
- Costo misurato senza scheda video (854 × 480): qualità leggera, +22 % all'Arco e
  +9 % in piazza Cavour rispetto al giorno; qualità alta, meno del giorno, perché
  di notte non ci sono ombre. Su un telefono vero **non è stato provato**. Chi
  accende la notte scarica 2,2 MB in più (Rimini intera).
