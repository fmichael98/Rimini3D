# 0011 — Camminare: ferma solo ciò che è disegnato

**Stato:** accettata (29 dicembre 2026).

## Il problema

Chi camminava era fermato dal **contorno** degli edifici, e stava sempre sul
terreno. Bastava finché un edificio era una scatola chiusa. Ma palazzo Garampi
e l'Arengo hanno un portico disegnato aperto, con gradini e un pavimento
rialzato: contro gli archi si sbatteva in un muro che non c'era, i gradini non
si salivano. La regola, che vale per tutta la mappa:

> Niente muri finti e niente barriere invisibili. Un muro disegnato ferma; una
> scala si sale, in un portico si cammina, da un'apertura si passa.

## La decisione

**Ferma solo ciò che è disegnato**, e ciò che è disegnato lo dice il nucleo,
in due specie di pezzi (`rimini_domain::floor`):

- un **ostacolo** (`Obstacle`) è un tratto di qualcosa in piedi, con un
  **piede** e una **cima** (`Reach`): sotto il piede si passa (un arco, una
  volta, un balcone, l'architrave di un vano), sopra la cima anche. Dice da
  dove si misurano le sue quote (`Datum`: dal suolo che ha sotto, come una
  siepe, o dal mare, come ciò che è costruito in piano), se ferma il corpo
  intero o solo i piedi (`Against`), e **di che cosa è fatto** (`Matter`: è
  ciò che servirà a un'auto che ci sbatte o a un colpo che lo scheggia);
- un **pavimento** (`Floor`) è una superficie piana col suo contorno e la sua
  quota: pietra fino a terra (`Under::Solid`: un gradino, un podio, il
  pavimento di un portico) o con l'aria sotto (`Under::Open`: un balcone, una
  passerella). Una **scala** è una fila di pavimenti uno sull'altro
  (`floor::flight`).

Le regole del passo stanno in `walk.rs`, con le loro misure:

- si sta sulla **superficie più alta sotto i piedi che un passo raggiunge**
  (`City::support`): il terreno, o un pavimento non più alto di `STEP_RISE`
  (**30 cm**) sopra i piedi. I gradini dei palazzi misurati salgono fino a 25
  cm, un cordolo è 12; una panchina, un parapetto, un muretto cominciano a 40
  e sono muri;
- si **scende** allo stesso modo: un dislivello fino a 30 cm è un gradino, di
  più si cade (con la gravità di sempre);
- il fianco di un pavimento più alto di un passo **ferma i piedi** (non le
  spalle: `TOE`, 15 cm) finché non si salta: allora è un muretto su cui si
  atterra;
- un ostacolo ferma un corpo coi piedi a quota *p* se `p + 0,30 < cima` e
  `piede < p + 1,80` (`Reach::stops`, `BODY_HEIGHT`);
- gli occhi raggiungono i piedi in un attimo, non di scatto (`SETTLE`).

Un edificio che lascia entrare lo dice con un **accesso** (`Access`): i tratti
del suo contorno che non sono murati (`Gap`), i muri e i pavimenti che ha
dentro. Oggi lo ha chi ha una facciata su portico (`floor::portico`): gli
archi sono aperti, fermano i pilastri (con le semicolonne, dove ci sono), le
colonne d'angolo sui piedistalli, le due testate e la parete di fondo (le sue
porte sono disegnate chiuse); reggono i gradini, il pavimento negli archi e
quello del portico. Dentro un edificio si sta solo dove c'è un pavimento.

### Perché dichiarati dal nucleo, e non urti ricavati dalla geometria

- **Il nucleo non conosce i triangoli.** `domain` è puro e viene prima di
  `worldgen`: chi cammina, l'importatore, i test e l'anteprima web chiedono
  alla città, non a quattro milioni di triangoli. L'anteprima rifà le regole
  in JavaScript con poche centinaia di numeri; con la geometria avrebbe
  dovuto portarsi un motore di urti.
- **I triangoli non dicono che cosa sono.** Una cornice, un davanzale, una
  tenda, un'insegna, la faccia interna di una volta sono triangoli come un
  muro; i muri sono a una faccia; il dettaglio «leggero» e quello «pieno»
  hanno triangoli diversi e devono fermare allo stesso modo. Un gradino è un
  gradino perché qualcuno lo ha detto, non perché è basso.
- **Determinismo e costo.** Segmenti e poligoni in una griglia danno lo
  stesso passo su ogni macchina, in un microsecondo.
- **Serve dopo.** Urti e colpi vorranno sapere la materia e la forma grossa
  di ciò che colpiscono: è già lì.

### Come si tengono allineati disegno e passo

Dichiarare vuol dire poter sbagliare: un muro disegnato senza ostacolo, un
ostacolo senza muro. Due difese:

1. **Una fonte sola dove si può.** Gradini, terrazze e pavimenti di un
   portico li dà la facciata (`ArcadeFront::treads`), i gradini di una scala
   contro un muro li dà la scala (`Flight::climb`), quelli del Teatro
   `floor::theatre::steps`, i parapetti dei ponti stradali `City::parapets`:
   il disegno e il passo leggono gli stessi. Ciò che nessun altro disegna
   (`scale`, `pavimenti`) lo disegna `worldgen/src/floors.rs` da
   `City::walkways`. Le misure in comune (plinti, piedistalli, pali, vasche)
   sono costanti del nucleo, usate da tutti e due.
2. **Un controllo automatico** sul mondo generato (`rimini_worldgen::audit`,
   comando `rimini-tools cammino`): lungo ogni ostacolo, all'altezza di una
   persona, c'è geometria disegnata; dove c'è un muro disegnato all'altezza
   di una persona e ci si può stare, c'è un ostacolo; ogni pavimento ha la
   sua superficie disegnata alla sua quota. Gira nei test sui borghi di prova
   e sui dati veri, ed elenca le discordanze edificio per edificio.

### Tutto ciò che ferma sta in un posto

`rimini_domain::stops` dice di ogni cosa della città (edificio, muro, ponte,
monumento, lampione) che cosa ferma e che cosa regge. Chi insegna al mondo a
disegnare qualcosa di nuovo lo dice lì.

### I gradini arrivano a terra

Una facciata sta in piano; una piazza no. La quota di un edificio la dice
`standing::level` (una sola funzione per disegno e passo). Fra due pilastri
la rampa parte dal suolo che ha davanti; gradoni e gradini del Teatro sono in
piano e, dove il suolo è più basso di dove sono stati misurati, **continuano
a scendere** con la stessa alzata finché lo toccano (al più 12 in più). È una
stima dichiarata: quanti gradini ci sono davvero lo dirà una fotografia.

## Conseguenze

- `Obstacle` ha `reach`, `datum`, `against`, `matter` al posto di `height`;
  `City::push_out` e `is_free` hanno la firma di prima. `Walker` ha in più
  `feet()`; `ground()` è la quota di ciò che regge i piedi (suolo o
  pavimento), `eye()` come prima. Il client non cambia.
- L'esportazione porta `pavimenti` (contorno, quota, sotto, materia) e dieci
  numeri per ostacolo (piede, cima, tre bit, materia): il contratto di questi
  dati, per chi li leggerà da un altro programma, è in
  `docs/CAMMINABILITA.md`. L'anteprima web cammina con le stesse regole
  (`web/app.js`: `ferma`, `sostegno`, `appoggia`) e serve a **provare i
  dati**, non è il gioco. Il volo libero resta com'è.
- Dal 29 dicembre 2026 questa repo costruisce solo la mappa: movimento e
  gioco stanno altrove e leggono questi dati. Le regole del passo in
  `walk.rs` restano come **riferimento** con cui i dati sono pensati e
  controllati.
- Fontane e statue fermano dove sono disegnate: ogni vasca e ogni tamburo
  col suo bordo alla sua altezza (un bordo alto fino a 30 cm si scavalca),
  lo zoccolo della statua basso e largo, il fusto più stretto sopra, la
  cornice e la figura sopra le teste. Le mura, che sono spesse, fermano
  alle loro facce e non lungo l'asse.
- Dal 31 dicembre 2026 **le foglie non fermano**: siepi e cespugli si
  attraversano. E **sui tetti si cammina**: i muri di un edificio finiscono
  alla gronda, e lassù reggono i triangoli disegnati (vedi
  `docs/CAMMINABILITA.md`).
- Un muro che ha un pavimento dell'edificio subito dietro ferma dai due lati
  (non «risputa fuori» chi gli sta alle spalle).

## Che cosa resta fuori

- **Aperture nella parete di fondo** di un portico: oggi porte e portali sono
  disegnati chiusi e fermano. Quando una sarà disegnata aperta diventerà un
  `Gap` della parete.
- **Interni**: un pavimento per sala, i muri come ostacoli, le porte come
  varchi; la stessa `Access`.
- **Due livelli nello stesso punto** si reggono già (un pavimento con l'aria
  sotto), ma il suolo resta una pelle sola (ADR 0008): sottopassi e
  sovrappassi vogliono pavimenti dichiarati.
- **Urti e colpi**: un ostacolo dice già la sua materia; manca chi la usa.
