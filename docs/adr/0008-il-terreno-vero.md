# 0008 — Il terreno vero

**Stato:** accettata (28 dicembre 2026). Supera lo 0003 (il mondo piatto).

## Il problema

Tutto stava a quota zero, con l'acqua 3 metri più sotto. Ma Rimini non è
piatta quanto sembra: il centro sta su un rialzo a 4–7 m sul mare, il vecchio
alveo del Marecchia (oggi parco) è a 1 m, il canale è al livello del mare fra
banchine alte, e i quartieri verso la stazione scendono a 2 m. A piedi si
sente: dal ponte di Tiberio al parco si scendono più di tre metri.

## La decisione

**Il suolo è un reticolo di triangoli** (`rimini_domain::terrain::Terrain`):
celle quadrate con una quota a ogni angolo, ognuna tagliata in due lungo la
diagonale da sud-est a nord-ovest. Dentro un triangolo il suolo è un piano.
Le quote sono metri sul mare; oltre il reticolo il suolo continua com'è al
bordo. `City::ground(punto)` dice la quota ovunque; una città senza rilievi
ha `Terrain::flat()` e tutto resta com'era.

### Da dove viene

Dal modello del terreno della Regione (`data/regione/terreno.json.gz`,
celle di 2 m), pulito all'importazione (`crates/osm/src/terrain.rs`) su un
reticolo di **10 m**:

1. ogni angolo prende il valore di mezzo delle 25 celle intorno;
2. gli angoli sull'acqua e quelli accanto si dimenticano: le banchine sono
   muri, e il rilievo le disegna come scarpate;
3. una buca più stretta di due celle si riempie (rampe dei garage, trincee
   dei sottopassi: finché i sottopassi non ci sono, una strada non ci cade);
4. gli angoli dimenticati prendono la quota della terra più vicina: il suolo
   continua da sponda a sponda, alla quota delle banchine, dove passano i
   ponti;
5. una passata che ammorbidisce.
6. (dal 30 dicembre) dove qualcuno ha scritto che la sponda non è un muro
   (`sponde_naturali`, `docs/DATI.md`) gli angoli riprendono la quota del
   rilievo: il prato scende all'acqua, e le sue scale hanno qualcosa da salire.

Il **livello dell'acqua** è un dato a parte (`Area::level`): ciò che il
rilievo dice dentro lo specchio d'acqua, fra le celle più basse. Il canale
risulta a −0,2 m.

### Come ci si appoggia il mondo

- **Ciò che è steso** (pavimentazioni, asfalto, cordoli, segnaletica, prati)
  viene tagliato lungo le linee del reticolo (`worldgen/src/relief.rs`):
  ogni pezzo sta dentro un triangolo, cioè su un piano, e ogni suo angolo
  sale alla quota del suolo. Due pezzi che si toccano in pianta si toccano
  anche in rilievo, chiunque li abbia tagliati: **niente fessure**. Dove i
  pezzi riempiono un triangolo del reticolo torna il triangolo intero; dove
  insieme fanno un pezzo convesso tornano quello.
- **Ciò che sta in piedi da solo** (edifici, alberi, lampioni, l'arco) è
  costruito in piano e poi alzato tutto insieme. Un edificio sta alla quota
  di mezzo del suolo lungo i suoi muri: a monte il suolo gli copre il piede,
  a valle spunta uno **zoccolo** di pietra fino a terra.
- **Ciò che segue il suolo** (mura, recinzioni, siepi, ponti): ogni angolo
  sale della quota del suolo sotto di sé; le mura si piegano dove si piega
  il reticolo.
- **L'acqua** sta al suo livello, fra sponde che vanno dal suolo al fondo.
- **Chi cammina** ha i piedi sul suolo (`Walker::ground`), e volando la sua
  quota è sopra il suolo che ha sotto. La pagina web riceve il reticolo e
  fa lo stesso conto.

## Conseguenze

- Rimini: terreno da −0,1 a 9,8 m; 4,65 milioni di triangoli (erano 4,21: il
  suolo tagliato sul reticolo ne costa il 10% in più), generazione in 5 s.
- Con un reticolo di 6 m i triangoli diventavano 5,5 milioni senza che a
  occhio cambiasse nulla: una città di pianura non ha pendii più corti di
  dieci metri. Chi lo vuole più fine cambi `STEP` e guardi `stats`.
- Le scarpate vere (il bordo delle mura, gli argini) diventano pendii larghi
  qualche cella.
- Un edificio lungo su un pendio resta in piano: i corpi (ADR 0006) lo
  spezzano già in gradini; un isolato intero non diviso può avere mezzo
  metro di zoccolo.

## Che cosa resta fuori

- **Sottopassi e trincee**: riempiti (punto 3). Vanno scavati lungo le
  strade `tunnel=*` e coperti: compito in roadmap.
- **Ponti stradali**: l'impalcato è il suolo che continua sull'acqua;
  soletta, parapetti e pile gli si aggiungono sotto e accanto
  (`worldgen/src/bridges.rs`). Il ponte di Tiberio ha i suoi archi.
- **Passaggi a più livelli** (sopra e sotto nello stesso punto): il suolo è
  una superficie sola.
