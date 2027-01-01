# I materiali

Ogni superficie del gioco è un `Surface` (`crates/materials/src/lib.rs`):
intonaco, mattone, mattone chiaro, pietra, pietra d'Istria a conci, arenaria, marmo,
coppi,
vetro, finestra, persiana, porta, legno, metallo, selciato, lastre, porfido ad
archi (coi giunti di sabbia o di malta), cubetti a file, lastre a spina, mattonelle a lisca, lastre segate, granito, ciottoli, cordolo, asfalto,
ghiaia, cemento, lamiera stirata, corten, letto del binario, erba, acqua, corteccia, fogliame, corteccia chiara a placche,
vernice stradale, fronde, patina, intagli.

Dodici sono le **pavimentazioni fatte apposta** (`crates/materials/src/paving.rs`),
dipinte per un pezzo di suolo più grande di quello delle scansioni perché non
si ripetano a vista: `porphyry` (cubetti di porfido ad archi contrastanti,
quattro archi di 1,6 m), `porphyry_pointed` (gli stessi cubetti, uno per uno,
coi giunti di malta chiara: dove il selciato è stato aperto e richiuso),
`cubes` (cubetti di 10 cm a file dritte, di più colori, dipinti chiari come i
più chiari che ci sono: la tinta fa gli altri),
`flagstone` (lastre di pietra grigia a spina, misurate sul Corso: larghe 32 cm,
a 45°, incastrate l'una nell'altra sull'asse, che è il bordo della texture;
copre 6,3 m), `chevron` (le mattonelle scure del Borgo San Giuliano: a lisca attorno all'asse, che è il bordo della texture, e in una striscia nel mezzo dell'immagine le stesse di traverso, che si ripetono ogni 50 cm e fanno i lati della via; copre 4,9 m; `crates/materials/src/chevron.rs`), `sawn_slabs` (la stessa pietra in lastre lisce a corsi di 52 cm, dipinte chiare come davanti alla stazione: le grigie le fa la tinta), `granite` (grandi lastre a corsi, giunti larghi e storti), `pebbles`
(ciottoli), `split_slabs`, `two_tone_cubes` e `limestone` (vedi sotto) e `kerb` (pietre lunghe di testa, bocciardate, tenute chiare: il
colore lo dà la geometria; cordoli e fasce). Il loro colore medio è scritto in
`worldgen/src/ground.rs` (`PAINTED`) e un test lo confronta col pittore.

Il **cemento** (`concrete`: liscio, a campi di 4 m) e il **grigliato**
(`grating`: lamiera stirata a rombi di 6 cm per 2,5) sono dipinti chiari: il
colore lo dà la geometria. Il **corten** (`corten`) ha il colore suo, ocra e
arancio a nuvole, scuro dove cola l'acqua: un'immagine è una lastra di 2 m col
giunto al bordo. Un **prato**
(`worldgen/src/ground/lawns.rs`) è tagliato in pezzi di 5 m perché abbia chiazze
di paglia di una decina di passi; dove la mappa dice `surface=ground` la tinta passa da
terra a erba in un paio di metri.

Il **letto del binario** (`track`, `crates/materials/src/track.rs`): traverse di
calcestruzzo ogni 60 cm in pietrisco calcareo, larghe 26 cm e lunghe 2,4 m, più
scuro di ruggine e olio lungo le rotaie. L'immagine è larga 3 m come il letto e
corre lungo il binario, che è il suo bordo: le traverse non costano triangoli.
Nell'ortofoto a 20 cm si contano; misure e colore delle pietre sono stimati.

**Il velo d'acqua** (`shallows`, 4 m) è acqua quasi tutta trasparente (alfa 92 su
255) con le increspature basse: sta 5 cm sopra un lastricato, che si vede sotto.
È una pellicola (`Surface::is_film`): non ferma nessuno e non conta come suolo.

**Le lastre a spacco non sono un foglio, sono una scorta** (`split_slabs`,
`crates/materials/src/split.rs`): l'immagine (4,6 m) tiene una sessantina di
lastre di arenaria grigia, ognuna con la sua faccia sfogliata e metà dei giunti
che ha attorno, in corsi di tre larghezze (47, 37,5 e 18 cm). Il suolo
(`worldgen/src/ground/slabs.rs`) le prende **una per una, a sorte, dritte o
girate**, ognuna con la sua tinta, coi giunti lontani da quelli del corso
accanto, e le taglia dove incontrano una fascia, una griglia o un muro. Così
non c'è niente che si ripeta e niente che si stiri. Costa due triangoli a
lastra più i tagli. Formati e colori sono misurati sulle fotografie di piazza
Tre Martiri raddrizzate (`docs/DATI.md`). `two_tone_cubes` sono i cubetti di
14 cm della stessa piazza, grigi e chiari: un foglio di trenta file, con le
prime tre quasi tutte grigie per la striscia fra due fasce. I chiari stanno a
gruppi, com'erano nel mucchio, e la malta c'è o non c'è a chiazze.

**Un pezzo unico si costruisce come tale.** Ciò che in città c'è una volta sola
(il sole di piazza Tre Martiri, il cerchio del Tempietto) non ha fogli che
tornano:

- `limestone` (`crates/materials/src/limestone.rs`) è una faccia di calcare
  crema **senza giunti**, da cui si ritaglia una lastra di qualunque forma, e
  in cima all'immagine il bordo di una lastra: dal mezzo del giunto alla
  faccia. Chi posa (`worldgen/src/ground/blocks.rs`) dà a ogni lastra un posto
  suo dell'immagine, un verso, una tinta, e il bordo tutt'attorno: il giunto è
  dipinto, quindi da lontano sfuma e non sfarfalla. Metà dell'immagine è
  lucidata dai passi, metà ha i pori aperti (nella pagina web la ruvidezza è
  una sola per materiale: lì la differenza è nei pori).
- Il **sole** (`ground/sun.rs`) è tagliato come quello vero: un tondo, quattro
  quarti, una lastra per ogni mezza fiamma, e nelle fiamme un giunto lungo
  l'asse e gli altri su cerchi comuni a tutte. L'**anello** ha 72 conci di 5°.
- I **cubetti in cerchio** (`ground/rounds.rs`) sono presi a uno a uno dalla
  scorta di `two_tone_cubes`: 864, dritti o girati, ognuno con la sua tinta, i
  giunti lontani da quelli della fila accanto, tagliati contro fiamme e anello.

**I cubetti di porfido sono posati, non calcolati** (`crates/materials/src/cubes.rs`):
prima si mettono giù uno per uno, filare per filare, ognuno in squadra col suo
filare; poi si dipinge chiedendo a ogni punto su quale cubetto cade. La prima
versione cercava il cubetto con una formula, e i giunti venivano dritti da un
capo all'altro dell'immagine: sui fianchi degli archi, dove i filari corrono a
trenta e più gradi, i cubetti erano rombi, lunghi fino al doppio della
larghezza. Ora un test guarda l'immagine dipinta e misura ogni cubetto: metà
stanno entro un ottavo dal quadrato (prima erano più lunghi che larghi di oltre
quattro decimi). La mano del selciatore sta in `hand`: archi non tutti larghi e
pieni uguali, filari che ondeggiano, giunti da cinque a undici millimetri,
cubetti storti di qualche millimetro, ogni tanto uno più lungo o uno più corto.
Sui fianchi i filari si stringono e i cubetti si fanno più piccoli, come nel
vero: il porfido si vende a due misure (8/10) per questo. Sul suolo, poi, gli
archi sbandano di una spanna ogni nove metri (`worldgen/src/ground/waves.rs`),
così le file non sembrano tirate col righello; nessun cubetto si allunga per
questo più di qualche centesimo, e anche questo è un test
(`worldgen/src/ground/arcs.rs`). La deriva si calcola ai vertici dei triangoli:
perciò lì non sono più lunghi di 1,6 m, o lungo il lato fra due triangoli i
cubetti si spezzano (si vedeva davanti al teatro).

Un'immagine che copre più di 5 m (porfido, listelli a spina) nell'anteprima web
è scritta al doppio dei punti delle altre: altrimenti sarebbe la sola sfocata.

Quattro sono fatte apposta per ciò che una sola scansione non sa rendere, e sono
dipinte in codice: il **mattone chiaro** (`pale_brick`: corsi e giunti veri,
quasi bianco, prende il colore scritto per ogni palazzo: il paglierino di
palazzo Garampi, il rosato di un altro) e la **pietra d'Istria a conci**
(`ashlar`: blocchi segati lisci a giunti stretti, con le colature della
pioggia: ponte di Tiberio, Arco d'Augusto) e il **marmo** (`marble`: un
pezzo solo senza giunti, vene grigie sottili, la pelle un po' zuccherina e le
strisce dell'acqua: fontana della Pigna, basamento del monumento a Paolo V).

**I mattoni di una rocca** (`old_brick`, `worn_brick`, `crates/materials/src/ramparts.rs`)
sono due fogli di 3,12 m, 44 corsi di 7,1 cm. Il primo è il muro sopra il
cordone: mattoni di molti toni, giunti larghi, macchie di bianco dove la calce è
colata o è rimasta; il secondo è la scarpa: mattoni mangiati, spigoli tondi,
qualche mattone che manca, terra e verde nei giunti. Sono dipinti attorno a un
grigio medio (`ramparts::MIXED`): il colore lo dà la tinta di ogni opera, letta
sulle fotografie. I toni e la quantità di bianco sono stimati a occhio sulle
fotografie dell'autore (piazza Malatesta), i corsi contati lì.
I corsi sono dritti apposta: chi disegna li fa scorrere uno per uno (ADR 0023,
`TRAME`), e il taglio deve cadere in un giunto.

**I mattoni messi insieme con quel che c'era** (`patched_brick`,
`crates/materials/src/patchwork.rs`): le mura accanto all'Arco d'Augusto e
l'attico coi merli, rappezzati per mille anni. Stessi corsi e stesso foglio dei
mattoni della rocca (14 corsi al metro, contati sulle foto raddrizzate), ma
mattoni rossi, bruciati, arancio, sbiaditi, paglia e quasi bianchi, i chiari a
gruppi, in una calce chiara che riempie i giunti. Tarato sulle fotografie
dell'autore: a 25 m la luce di un punto si scosta dalla media di 25 su 255
(`old_brick`: 18), e un quinto del muro è molto più rosso, un quinto quasi
bianco. Il colore medio lo porta il muro, campione per campione. Il nucleo
scoperto e il rudere sono `worn_brick`; i conci sono di `marble`, senza giunti:
i giunti sono geometria, come a Porta Montanara.

Una superficie la cui immagine è più scura di ciò che mostra può avere una tinta
più chiara di 1, fino a `Surface::lightest()`: 1/`MIXED` per i mattoni di queste
due famiglie, 1,25 per il marmo (la pietra d'Istria lavata dalla pioggia, al
sole). Senza questo margine il rosso si taglia da solo e il muro diventa
verdastro.

La quarta è l'**arenaria** (`sandstone`, `crates/materials/src/paint.rs`):
senza giunti, perché ogni concio è geometria; gli strati teneri scavati dalla
pioggia, i buchi del sale a chiazze, la sabbia, un po' di ruggine. Colore e
croste scure li porta ogni concio (Porta Montanara).

Una è di **intagli** (`carving`, `crates/materials/src/carving.rs`): un foglio di
4,88 m con ciò che uno scalpellino del Quattrocento ha scolpito sul Tempio
Malatestiano, ridisegnato guardando le fotografie: quattro tratti di fregio
(ghirlande, nastri, rose, acanto), due ghirlande di frutta attorno a un tondo,
una corona d'alloro, festoni, una conchiglia, girali, tre righe di segni che non
sono lettere, ovoli, foglie, dentelli; e due marmi colorati, il porfido rosso e
la breccia verde. Ogni pezzo sa dov'è sul foglio (`Carving::at`); il colore
della pietra lo dà la geometria, lo sporco è già nei cavi. Chi costruisce mette
la forma grossa (l'anello, il fascio, il capitello) e il foglio ci mette il
rilievo fine: dal vicino si legge, e costa due triangoli dove prima ne servivano
cento. È scritto al doppio dei punti delle altre superfici.

Due sono degli alberi, dipinte in codice. La **corteccia chiara a placche**
(`pale_bark`: chiazze irregolari dai bordi sfrangiati, più chiare dove la
placca è caduta; prende la tinta dell'albero: crema e oliva per il platano,
grigio per il pioppo, bruno rosso per il pino). E le **fronde** (`fronds`,
`crates/materials/src/sprays.rs`), l'unica superficie **coi buchi**
(`Surface::cut_out`): un foglio solo coi rametti di ogni specie, dipinti
foglia per foglia, con l'opacità nel quarto numero di ogni punto. Le foglie di
ogni riquadro hanno lo stesso colore medio (`SPRAY_MEAN`): il verde lo dà
l'albero. Per guardarle: `rimini-tools textures --only fronds --size 2048`.
Il foglio è scritto al doppio dei punti delle altre superfici. Come si
disegnano: ADR 0014. Anche le siepi e gli arbusti sono di fronde
(`worldgen/src/shrubs.rs`); il **fogliame** (`foliage`) è il corpo scuro dentro
una siepe, che si intravede fra le foglie.

La **patina** (`stains`, `crates/materials/src/stains.rs`) non è un materiale: è
ciò che il tempo lascia sugli altri, un velo che si stende sopra
(`Surface::is_film`, ADR 0021). Un foglio solo di 6,24 m, che si ripete da
sinistra a destra, con sei strisce (`Stain`): mattoni di un'altra infornata (nei
corsi esatti di `pale_brick`, giunto su giunto), colature, macchie, umido,
scaglie, crosta. Quanto copre un punto è nel quarto numero; il colore lo dà la
geometria, tranne ai mattoni, che portano il loro. Per guardarlo:
`rimini-tools textures --only stains --size 1024`. Come si dice dove va:
`docs/DATI.md`, «Superfici vissute».

Le **lettere** (`lettering`, `crates/materials/src/letters.rs`, ADR 0031) sono un
foglio solo con ogni carattere che un'insegna può volere, in Lato, Lato grassetto e
Cardo, dipinto dai contorni dei file in `assets/fonts`: bianco, col disegno nel
quarto numero. È un velo come la patina; ogni lettera è un ritaglio, tinto dal
vertice. Si scrive al doppio dei punti delle altre superfici, come le fronde. La
**faccia di un'insegna** (`board`) è liscia e d'un colore solo. `lit_lettering` e
`lit_board` sono le stesse due con una lampada dentro: usano le stesse immagini
(`Surface::pictured_as`) e di notte fanno luce. Per guardarlo:
`rimini-tools textures --only lettering --size 2048`.

L'**erba** è una sola immagine, ma la tinta va da verde a consunta a chiazze di
una ventina di metri (`lawn`, `worldgen/src/ground.rs`), senza triangoli in
più. Le due tinte sono scelte a occhio sull'ortofoto, le chiazze non sono posti
veri.

Intonaco, mattone chiaro, pietra d'Istria, marmo, legno, metallo, coppi, corteccia chiara, vernice,
lettere e facce delle insegne sono **colorati dalla geometria**:
la texture è tenuta chiara (`PALE`) e porta solo la grana, il colore lo dà
ogni muro, tetto o striscia (`Surface::coloured_by_geometry`).

## Di che cosa è fatto (la materia)

Una superficie dice **come appare** una cosa; la sua **materia**
(`rimini_domain::matter::Matter`) dice **che cos'è**, per ciò che le succede
nel gioco: un colpo, un urto, uno shader che la bagna o la scheggia. Le
materie: intonaco, mattone, pietra, marmo, cotto, vetro, legno, ferro, bronzo,
lastricato, asfalto, ghiaia, terra, acqua, fogliame. Ognuna sa come cede
(`Matter::breaks`: si scheggia, si sbriciola, va in frantumi, si scheggia in
schegge di legno, si ammacca, si sparge, lascia passare) e se ferma un corpo
(`Matter::stops`).

Ogni pezzo di geometria porta la sua materia: di solito è quella che la
superficie mostra (`worldgen::mesh::matter_of`), ma chi costruisce una cosa
disegnata in un modo e fatta in un altro lo dice con `Chunk::made_of` (le
cornici, i davanzali e i marcapiani di una facciata sono disegnati con la grana
dell'intonaco e sono pietra: la superficie «pietra» è un muro di blocchi a
spacco, larga 3 m, e su una cornice di 12 cm sembrava roccia rotta). `Chunk::pieces` dà superficie, materia e geometria; l'anteprima
web scrive la materia di ogni mesh in `citta.json` (`"materia"`);
`rimini-tools stats` conta i triangoli anche per materia.

Non ancora: la materia negli ostacoli di chi cammina o guida (`Obstacle`),
lo strato sotto l'intonaco (mattone o pietra), la materia delle singole parti
di una finestra (oggi telaio e vetro sono una texture sola: vetro).

Per ognuna servono tre immagini: **colore**, **rilievo** (mappa delle normali)
e **occlusione/ruvidezza**. Possono venire da due parti.

## Dipinte in codice

`crates/materials/src/paint.rs`: una funzione per materiale, deterministica.
Ci sono sempre, per tutti i materiali: se manca un set fotografico, o con
`--painted`, il gioco usa queste. `cargo run -p rimini-tools -- textures`
le salva come PNG per guardarle.

Finestra, persiana e porta sono «un'anta per immagine»: telaio, traverse e
vetri sono nella texture, così una finestra è un solo rettangolo.

## Fotografiche

Scansioni di superfici vere, da Poly Haven (CC0). Stanno in
`assets/materials/<superficie>/`:

| File | Che cos'è |
|---|---|
| `colore.jpg` | il colore |
| `normale.jpg` | il rilievo (convenzione OpenGL) |
| `arm.jpg` | occlusione, ruvidezza, metallo nei tre canali |
| `fonte.json` | nome, autori, pagina, quanti metri copre, tinta |

`assets/materials/elenco.json` dice quale materiale di Poly Haven usare per
ogni superficie. Per cambiarne uno:

1. `python3 scripts/texture_polyhaven.py --anteprime slabs:paving,flagstone`
   (da un PC collegato) salva in `assets/materials/_anteprime/` il colore dei
   dodici più scaricati con quelle parole: si guardano e si sceglie.
2. Si scrive il nome in `elenco.json`.
3. Su GitHub: **Actions → Texture → Run workflow** (oppure lo stesso script
   senza argomenti). Scarica i file e li salva nella repo.

Due cose che il gioco fa da sé quando legge un set (`crates/scans`):

- **Intonaco, legno e metallo vengono schiariti**: il colore di ogni casa lo
  dà la geometria, la foto dà solo la grana.
- **`tinta`** (in `elenco.json`, tre numeri: rosso, verde, blu) moltiplica il
  colore: serve ad avvicinare una scansione fatta altrove ai materiali di
  qui. I coppi, per esempio, sono riportati verso il rosso.

`lato_metri` dice quanto è grande il pezzo fotografato: il gioco ripete la
texture con il passo giusto, qualunque sia.

## Come si giudica un materiale

In scena, non nel file: con il sole, da un metro e da cento
(`docs/STRUMENTI.md`, catture). I difetti tipici: ripetizione che si vede
dall'alto (macchie troppo riconoscibili), colore che non lega con i vicini,
grana fuori scala.

## Foto proprie

Per avere proprio i muri di Rimini servono foto fatte lì: di fronte, in
ombra o con cielo coperto, senza persone né targhe. Diventano un set come gli
altri (colore; rilievo e ruvidezza si ricavano). È un compito della roadmap.
