# 0014 — Alberi: fronde ritagliate, e poche chiome ripetute

**Stato:** proposta (30 dicembre 2026), in attesa che l'autore veda le immagini.

## Il problema

Le chiome erano grumi tondi a pochi triangoli: «palloni», nelle parole
dell'autore. Una chioma credibile ha il contorno frastagliato, il cielo fra
le fronde e i rami che si vedono: con facce piene ci vogliono decine di
migliaia di triangoli. E a Rimini gli alberi sono quasi duemila: una mesh
buona per ognuno (circa 1.200 triangoli) sarebbe una quarantina di megabyte
in più per la pagina, e assai di più nella memoria del gioco.

## La decisione

**Una superficie coi buchi.** `Surface::Fronds` è un foglio solo con sedici
riquadri: rametti di platano, tiglio, leccio, latifoglia, pioppo, pino,
conifera e cipresso, una fronda di palma, la corteccia dei rami. È dipinto in
codice foglia per foglia (`materials/src/sprays.rs`). Il quarto numero di ogni
punto è l'opacità: sotto `CUT` non c'è niente. È l'unica superficie così
(`Surface::cut_out`). Le copie rimpicciolite tengono, riquadro per riquadro,
tanta foglia quanta ne ha l'originale (`Channel::CutOut`): la media semplice
farebbe sparire gli aghi da lontano.

**Una chioma è uno scheletro con le fronde sopra.** `trees/habit.rs` dice,
portamento per portamento, dove sono i palchi e quali rami li portano;
`trees/crown.rs` ci posa le carte. Due su cinque sporgono dal palco (sono
l'orlo frastagliato), le altre lo coprono. Le normali seguono la massa della
chioma e non la carta.

**Le chiome si ripetono, i tronchi no.** Gli alberi dello stesso portamento e
di misura vicina usano la stessa chioma (`Grove`): tre varianti per ogni
classe di misura, e ogni albero la gira a modo suo e la porta **alla sua
misura esatta** (al più un quinto più larga o più stretta del modello). Il
tronco resta un pezzo suo, col suo spessore: è lì che si sbatte.

**Due versioni di ogni chioma**, da vicino e da lontano, sugli stessi palchi.

## Che cosa cambia nei formati

- `World` ha un `Grove` oltre alle celle: **chi legge solo le celle vede i
  tronchi senza chioma**. Chi non sa ripetere un modello usa
  `Grove::as_triangles`.
- `citta.json` ha la voce `alberi`: `modelli` (ognuno `forma`, `vicino`,
  `lontano`, scritti come le altre mesh) e, nel blocco da `da`, `quanti`
  alberi di `numeri` (7) numeri: modello; est, su, sud del punto in cui
  comincia la chioma; giro attorno alla verticale in radianti; quante volte è
  più larga e più alta del modello.
- Una superficie coi buchi ha `soglia` in `superfici` e un'immagine in più,
  `<nome>_a.png`: l'opacità, con le copie rimpicciolite in colonna accanto.
- `Surface::Needles` non c'è più: la usavano solo le vecchie chiome.

## Le siepi e gli arbusti

Sono fatti delle stesse fronde (`worldgen/src/shrubs.rs`), ma **triangoli
qualunque nelle celle** e non modelli ripetuti: una siepe piega col suo
sentiero e segue la pendenza, e in tutta la città ce n'è meno di un
chilometro. Una siepe di 1,3 m x 0,7 costa 69 triangoli al metro nella pagina
(90 nel gioco), un metro quadrato di cespugli 28, di ciuffi 38.
Dentro la siepe c'è un corpo scuro (`foliage`), una spanna più in dentro:
non ci si vede attraverso, e da molto lontano resta lui.

## Le conseguenze

- Rimini intera pesa meno triangoli di prima, e la pagina qualche megabyte in
  più. Da vicino se ne disegnano di più: solo dove si guarda.
- Aggiungere un portamento vuol dire uno scheletro in `habit.rs` e, se le
  foglie sono diverse, un riquadro nel foglio.
- Le carte si vedono di taglio se si guarda dritto in su da sotto un albero.
- Le foglie non si muovono col vento, e nessun albero è spoglio d'inverno.
