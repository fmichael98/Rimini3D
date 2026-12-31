# Il pacchetto della mappa: il contratto

Questa repo costruisce **la mappa**. Chi ci gioca dentro (movimento, regole,
interfaccia) è un altro progetto, con il suo motore, che scarica la mappa da
qui. Il pacchetto è ciò che gli diamo; questo documento dice che cosa
contiene, campo per campo, e che cosa promettiamo.

- **Versione del formato: 1** (`FORMAT` in `crates/tools/src/pack.rs`; sta in
  `pacchetto.json`, in `camminabile.json`, in `luoghi.json`, in `alberi.json`, in
  `sui_tetti.json`, in `luci.json` e in
  `asset.extras.formato` del glTF).
- **Regola**: una modifica che rompe o inganna chi legge **cambia la
  versione** (un campo tolto o rinominato, un'unità o un asse diversi, un
  significato diverso per lo stesso campo, nomi delle mesh fatti in un altro
  modo). Aggiungere un campo, riempire un campo che era `null` o un elenco
  che era vuoto **non** la cambia: chi legge deve ignorare ciò che non
  conosce. Ogni cambio di versione si scrive in fondo a questo documento.

## Come si fa

```sh
cargo run --release -p rimini-tools -- pack \
    --file data/osm/centro-storico.osm.json.gz --materials assets/materials \
    --output pacchetto --commit "$(git rev-parse --short HEAD)" --date "$(date -I)"
```

Senza `--file` impacchetta il borgo di prova (secondi). Le opzioni:

| Opzione | Predefinito | Che cosa fa |
|---|---|---|
| `--detail full\|light` | `full` | `full`: la geometria del gioco. `light`: fronti piatti, circa metà dei triangoli |
| `--textures N` | 1024 | lato delle texture in pixel; il doppio per ciò che copre più di 5 m e per il foglio delle fronde |
| `--zone N` | 2 | lato di una zona in celle da 80 m (2 = 160 m) |
| `--separate` | no | `citta.gltf` + `citta.bin` + `texture/*.jpg` invece di un solo `citta.glb` |
| `--tangents` | no | scrive anche le tangenti: 16 byte in più per vertice. Senza, le calcola il motore |
| `--commit`, `--date` | «sconosciuto», «non detta» | finiscono in `LEGGIMI.md` e `pacchetto.json`. Il comando non legge né l'orologio né git: la stessa mappa dà lo stesso pacchetto, byte per byte |

Il comando **rilegge ciò che ha scritto** e lo confronta col mondo generato;
si ferma con un errore se non torna (vedi «Che cosa è garantito»).

`scripts/pacchetto_mappa.sh [--leggera] [cartella]` fa cartella, zip e somma di
controllo in un colpo. Il flusso `Pacchetto mappa` di GitHub lancia lo stesso
script, **solo a mano**, e tiene il risultato 7 giorni.

## I file

| File | Che cos'è |
|---|---|
| `citta.glb` | la città: glTF 2.0 binario, geometria, materiali e texture dentro |
| `alberi_lontani.glb` | le stesse chiome negli stessi posti, viste da lontano |
| `alberi.json` | la tabella degli alberi: modelli, posti, misure |
| `sui_tetti.json` | comignoli, canne, lucernari, torrini: dove, quanto grandi, e se **visti** o **stimati** |
| `luci.json` | le luci della notte: lampioni, lanterne, fari: dove, quanto alte, colore, portata, e se **della mappa**, **viste** o **stimate** |
| `camminabile.json` | terreno, ostacoli, pavimenti, acqua, dove si può stare |
| `luoghi.json` | luoghi, strade, partenza, origine geografica, confini, sole |
| `pacchetto.json` | versione, commit, data, numeri, elenco e peso dei file |
| `LEGGIMI.md` | come si usa, motore per motore |
| `CREDITI.md` | fonti e licenze, da riportare |

Con `--separate`: `citta.gltf`, `citta.bin`, `texture/<superficie>_colore.jpg`,
`_rilievo.jpg`, `_orm.jpg` al posto di `citta.glb`. Il peso è lo stesso (le
immagini dentro il `.glb` sono gli stessi byte JPEG, non ricodificati): la
variante predefinita è il file solo perché è quella che ogni motore importa
con un gesto e che non si può spaiare.

## Assi e unità (valgono per tutti i file)

- Lunghezze in **metri**; quote in metri **sul livello del mare**.
- **Pianta** (file JSON): `x` = **est**, `y` = **nord**, dall'origine della
  mappa (`luoghi.json` → `origine`). I contorni girano in senso antiorario.
- **Mondo** (glTF): **X = est, Y = su, Z = sud**. Destrorso, Y in alto, come
  vuole glTF; il nord è verso −Z. Un punto della pianta `(x, y)` a quota `q`
  è `(x, q, −y)`.
- Angoli di bussola in gradi da nord in senso orario.

## `citta.glb`

glTF 2.0 **senza estensioni** (`extensionsUsed` non c'è): solo ciò che ogni
importatore legge.

### Scena e nodi

```
scena «Rimini»
└─ nodo «Rimini»
   ├─ nodo zona_e00n00           extras: {zona, ovest, sud, est, nord}
   │  ├─ nodo e00n00_plaster_plaster   → mesh omonima, extras: {materia, superficie, zona}
   │  ├─ nodo e00n00_plaster_stone
   │  └─ …
   ├─ nodo zona_o01n00
   └─ …
```

- I nodi delle zone e dei pezzi non hanno trasformazioni: le posizioni sono già
  nel mondo. Ce l'hanno solo gli alberi.
- **Zona**: un quadrato di `--zone` × 80 m. Il nome: `e`/`o` e due cifre =
  quante zone a est/ovest dell'origine, `n`/`s` = a nord/sud (`e00` va da 0 a
  160 m a est, `o01` da −160 a 0). Gli `extras` del nodo danno il quadrato in
  metri di pianta. Un edificio sta tutto nella zona del suo centro: la
  geometria può sporgere dal quadrato di qualche metro.
- **Pezzo**: dentro una zona, una mesh per ogni coppia (superficie, materia).
  Un nodo, una mesh, **una primitiva, un materiale**.
- **Nome** di nodo e mesh: `zona_superficie_materia`
  (`e01s02_pale_brick_brick`). Zona e materia non contengono `_`: il primo
  pezzo è la zona, l'ultimo la materia, ciò che resta la superficie. Solo
  lettere minuscole, cifre e `_`: nessun motore deve rinominare.
- **`extras`** di nodo e mesh (uguali): `materia`, `superficie`, `zona`.
- **Alberi**: per ogni chioma una mesh `chioma012_fronds_foliage` (`extras`:
  `materia`, `superficie`, `modello`, `forma`); per ogni albero un nodo
  `albero0123_fronds_foliage`, figlio della sua zona, con `translation`,
  `rotation` e `scale`, che mostra una di quelle mesh (`extras` della mesh più
  `zona`). Più nodi mostrano la stessa mesh: sono istanze. Il tronco è nelle
  mesh `bark` e `pale_bark` della zona.

### Superficie e materia

La **superficie** è come una cosa è disegnata (è anche il nome del suo
materiale); la **materia** è che cos'è, per colpi, urti, suoni, shader
(`docs/MATERIALI.md`).

- Superfici: l'elenco è `Surface::ALL` in `crates/materials/src/lib.rs`, e
  quelle presenti sono i nomi dei materiali del file.
- Materie (15): `plaster`, `brick`, `stone`, `marble`, `terracotta`,
  `glass`, `wood`, `iron`, `bronze`, `paving`, `asphalt`, `gravel`, `earth`,
  `water`, `foliage`. `glass`, `water` e `foliage` non fermano un corpo
  (`Matter::stops`).

Un elenco che cresce (una superficie o una materia nuova) non cambia la
versione: chi legge deve avere un caso «altro».

### Vertici

| Attributo | Tipo | Note |
|---|---|---|
| `POSITION` | VEC3 float | metri, nel mondo; `min`/`max` veri |
| `NORMAL` | VEC3 float | lunghezza uno |
| `TANGENT` | VEC4 float | solo con `--tangents`: lunghezza uno, `w` = ±1 (bitangente = `cross(normale, tangente) · w`) |
| `TEXCOORD_0` | VEC2 float | **già in scala**: 1 = una ripetizione dell'immagine; `v` cresce verso il basso, come in glTF |
| `COLOR_0` | VEC4 unsigned byte normalizzato | la **tinta** (lineare) che moltiplica il colore di base; opacità 1, tranne in `stains`. Assente nelle mesh in cui ogni vertice è bianco |
| indici | unsigned short se la mesh ha meno di 65 535 vertici, altrimenti unsigned int | triangoli antiorari visti da fuori |

- Le facce hanno **un lato solo**, tranne le fronde (`doubleSided`), i cui
  triangoli hanno il davanti dalla parte in cui guardano le loro normali.
- **Numeri arrotondati**: posizioni a 1/4096 m, UV a 1/8192 di ripetizione,
  normali a 1/8192. Non si vede, e lo zip pesa meno.
- **Niente vertici doppi**: due vertici uguali in tutto si scrivono una volta.
- **UV vicine a zero**: ogni pezzo connesso è spostato di ripetizioni intere.
  Servono ai motori che le tengono a 16 bit (con le UV contate dall'origine
  una casa a mezzo chilometro avrebbe le texture spappolate).
- **Nessun triangolo senza area**: quelli del generatore sotto 10⁻⁹ m² non vengono scritti, e nemmeno i
  vertici che solo loro usavano. `pacchetto.json` dice quanti.
- **Perché le UV in scala e non `KHR_texture_transform`**: la geometria è
  mappata sul lato «di progetto» di ogni superficie (`Surface::tile_metres`),
  ma un set fotografico può coprire un lato diverso. Il rapporto è
  moltiplicato nelle UV al momento dell'esportazione. L'estensione avrebbe
  lasciato lo stesso file ma è facoltativa: Bevy 0.20 la applica solo al
  colore di base (non a rilievo e ruvidezza), Unreal e Unity dipendono
  dall'importatore. Le UV in scala le leggono tutti.
- **Perché float e non numeri compatti** (`KHR_mesh_quantization`): l'anteprima
  web impacchetta a 16 byte per vertice, ma è un formato nostro. Nel glTF la
  compattazione è un'estensione *obbligatoria* per chi legge, e Bevy 0.20 non
  la ha. Si paga in peso (vedi sotto), non in compatibilità.

### Materiali

Uno per superficie presente nella città, col nome della superficie.
`pbrMetallicRoughness` semplice:

- `baseColorTexture`: il colore (sRGB). Per le superfici **colorate dalla
  geometria** (`extras.tinta_dai_vertici`: intonaco, mattone chiaro, pietra
  d'Istria, marmo, legno, metallo, coppi, vernice) l'immagine è tenuta chiara
  e porta solo la grana: il colore è in `COLOR_0`.
- `metallicRoughnessTexture` e `occlusionTexture`: **la stessa immagine**
  (rosso = occlusione, verde = ruvidezza, blu = metallo: la disposizione che
  glTF chiede). Dove ruvidezza e occlusione sono uniformi su tutta l'immagine
  non c'è immagine: solo `roughnessFactor`.
- `metallicFactor` = 0 per tutte: come nel gioco, nessuna superficie è
  trattata da metallo.
- `normalTexture`: il rilievo, convenzione OpenGL (verde = su), dove
  l'immagine ne ha uno.
- `baseColorFactor` solo per `glass` (il vetro scuro del gioco).
- `extras`: `superficie`, `lato_metri` (quanti metri copre una ripetizione
  dell'immagine), `tinta_dai_vertici`.
- Un solo `sampler`: ripetizione sui due assi, filtro trilineare.
- Immagini JPEG quadrate (PNG per il colore delle fronde e della patina).

**`fronds`** è l'unica ritagliata: `alphaMode: MASK`, `alphaCutoff: 0.5`,
`doubleSided: true`, colore in PNG con l'opacità. Le sue normali seguono la
massa della chioma: un motore che le gira per chi vede il retro annerisce
qualche fronda ai bordi (rimedi nel LEGGIMI).

**`stains`** è la patina: sporco, colature, umido, un velo 6 mm davanti al muro
su cui sta. `alphaMode: BLEND`, colore in PNG; l'opacità è quella dell'immagine
per quella di `COLOR_0`. La sua `materia` è quella del muro sotto. Non deve fare
ombra; chi non vuole trasparenze può non caricarla (le mesh si chiamano
`…_stains_…`) e la città resta intera, solo più pulita. Un motore con una
profondità poco precisa le dia un piccolo spostamento verso chi guarda.

**`lettering`** e **`lit_lettering`** sono le scritte delle insegne, delle targhe e
dei civici: `alphaMode: BLEND`, un'immagine sola per tutte e due (un foglio di
lettere, bianco, PNG con l'opacità), il colore in `COLOR_0`. Ogni lettera è un
quadretto pochi millimetri davanti alla faccia dell'insegna (`board`, `lit_board`) o
al muro. Niente ombra. Chi non le carica ha la città senza scritte.

**`lit_…`** (`extras.luminosa: true`) è acceso di notte: il motore gli dia come luce
propria il colore che ha di giorno (`COLOR_0` × colore di base). La stessa insegna è
anche una riga di `luci.json`.

Nessun'altra trasparenza: vetri e acqua sono opachi. Riflessi di vetri e
acqua, sole, cielo e nebbia sono affare del motore.

### Non far vedere che si ripete

Una texture copre da uno a cinque metri e torna uguale: su una facciata o un
tetto si vede. Nel pacchetto le immagini sono quelle semplici, che si leggono con
qualunque motore; la varietà la fa lo **shader** di chi gioca, senza immagini in
più. L'anteprima web lo fa così (ADR 0023), sulle UV già scritte nel file:

1. un numero a caso che dipende **solo dal posto** (UV intere), così la città è
   sempre la stessa;
2. **trame libere** (`plaster`, `grass`, `asphalt`, `gravel`, `pebbles`, `marble`,
   `sandstone`, `metal`, `water`, `shallows`): un rumore largo due riquadri divide il piano in
   strati; ogni strato legge l'immagine spostata a caso, e fra uno strato e l'altro
   si sfuma. Due letture. `asphalt`, `gravel` e `pebbles` si possono anche girare di
   90 gradi (girando indietro il rilievo);
3. **corsi**: la fascia fra due `linee` (o una delle `righe` tutte uguali, dalla
   `fase`) prende un'altra fascia alta quasi uguale (entro il 12%), a partire da uno
   dei suoi `giunti`, e cambia ogni `tratto`. Senza `giunti`, lo scorrimento è a caso
   e si sfuma su `sfuma`. `dritti`: i corsi vanno lungo V invece che lungo U;
   `fermi`: pezzi tutti uguali, ognuno resta al suo posto nella griglia; `solo`: un
   corso unico (un cordolo);
4. **coppi**: `colonne` e `file` dicono dove comincia ognuna delle 66 tegole
   dell'immagine; ogni tegola del tetto ne prende una intera;
5. **niente spostamenti** per `porphyry`, `porphyry_pointed`, `flagstone`, `chevron`,
   `split_slabs`, `grating`, `track`, né per ciò che è un pezzo solo (`window`,
   `door`, `shutter`, `fronds`, `stains`, `lettering`, `board` e i loro `lit_`);
6. su tutto una variazione lenta di tono, su 3-10 metri, dal 5 al 10%.

Dove il posto salta fra un pixel e il vicino servono i gradienti delle UV di prima
(`textureGrad`), o sugli orli compaiono righe sfocate. Misure in frazioni
dell'immagine (0-1, anche `tratto` e `sfuma`), da U = 0 e da V = 0; con
`--textures` non cambiano:

```json
{
"brick": {"righe":30,"fase":0.0038,"tratto":1.3,"sfuma":0.02,"salta":true},
"pale_brick": {"righe":24,"fase":-0.0008,"tratto":1.3,"sfuma":0.02,"salta":true},
"old_brick": {"righe":44,"fase":0,"tratto":1.3,"sfuma":0.012,"salta":true},
"worn_brick": {"righe":44,"fase":0,"tratto":1.3,"sfuma":0.012,"salta":true},
"patched_brick": {"righe":44,"fase":0,"tratto":1.3,"sfuma":0.012,"salta":true},
"cubes": {"dritti":true,"righe":40,"fase":0,"tratto":1.3,"sfuma":0.012,"salta":true},
"two_tone_cubes": {"righe":30,"fase":0,"tratto":1.3,"sfuma":0.012,"salta":true},
"sett": {"linee":[0.0166,0.1221,0.2041,0.3066,0.4102,0.5137,0.6074,0.708,0.8086,0.917],"salta":true,"tratto":1,"giunti":[[0.113,0.237,0.349,0.471,0.619],[0.04,0.188,0.322,0.73,0.908],[0.22,0.343,0.44,0.664,0.88],[0.301,0.434,0.528,0.641,0.776],[0.201,0.341,0.536,0.771,0.931],[0.074,0.569,0.655,0.857,0.946],[0.154,0.252,0.464,0.8,0.92],[0.041,0.156,0.372,0.609,0.812],[0.486,0.583,0.722,0.842,0.939],[0.077,0.215,0.479,0.877,0.971]]},
"wood": {"linee":[0,0.124,0.25,0.372,0.471,0.575,0.694,0.797,0.899],"salta":true,"tratto":1.7,"sfuma":0.004},
"roof_tiles": {"pezzo":0.09,"colonne":[0.0586,0.1523,0.2432,0.3389,0.4287,0.5264,0.6113,0.7051,0.793,0.8818,0.9717],"file":[[0.0635,0.0684,0.0625,0.0713,0.0684,0.0664,0.0635,0.0625,0.0742,0.0615,0.0771],[0.2324,0.2256,0.2275,0.2295,0.2266,0.2305,0.2344,0.2285,0.2227,0.2305,0.2285],[0.3857,0.3838,0.3857,0.3848,0.3779,0.3828,0.3867,0.3857,0.3779,0.3838,0.3848],[0.5566,0.5518,0.5479,0.5586,0.5596,0.5566,0.5557,0.5674,0.5605,0.5547,0.5566],[0.7246,0.7227,0.7246,0.7227,0.7168,0.7207,0.7256,0.7246,0.7168,0.7227,0.7227],[0.8916,0.8867,0.8848,0.8955,0.8965,0.8945,0.8916,0.9043,0.8984,0.8926,0.8955]]},
"ashlar": {"righe":6,"fase":0,"tratto":0.3333333333333333,"salta":true,"fermi":true,"giunti":[[0.003,0.337,0.67],[0.145,0.478,0.811],[0.003,0.337,0.669],[0.171,0.504,0.837],[0.012,0.345,0.678],[0.15,0.483,0.817]]},
"stone": {"linee":[0.0117,0.1621,0.3174,0.4707,0.627,0.7441,0.8574],"salta":true,"tratto":1,"giunti":[[0.024,0.23,0.411,0.644,0.852],[0.295,0.768,0.976],[0.136,0.315,0.496,0.672,0.919],[0.128,0.351,0.43,0.624,0.904],[0.014,0.196,0.407,0.573,0.734],[0.119,0.345,0.416,0.812],[0.172,0.502,0.725,0.897]]},
"slabs": {"linee":[0.022,0.287,0.533,0.776],"salta":true,"tratto":1,"giunti":[[0.03,0.111,0.334,0.559,0.693,0.807],[0.147,0.373,0.461,0.584,0.818],[0.024,0.545,0.69,0.912],[0.151,0.374,0.508,0.624,0.955]]},
"sawn_slabs": {"linee":[0.001,0.1211,0.251,0.373,0.498,0.623,0.7559,0.873],"salta":true,"tratto":1,"giunti":[[0.047,0.228,0.358,0.557,0.726,0.875],[0.057,0.204,0.431,0.575,0.74,0.881],[0.121,0.327,0.447,0.599,0.808,0.954],[0.023,0.23,0.387,0.516,0.718,0.884],[0.146,0.286,0.439,0.597,0.773,0.989],[0.056,0.285,0.402,0.637,0.751,0.934],[0.079,0.291,0.445,0.633,0.744,0.93],[0.056,0.238,0.379,0.58,0.74,0.937]]},
"granite": {"dritti":true,"righe":5,"fase":0,"salta":true,"tratto":1,"giunti":[[0.153,0.401,0.65,0.994],[0.211,0.498,0.688,0.938],[0.142,0.358,0.684,0.898],[0.196,0.434,0.653,0.972],[0.022,0.288,0.619,0.893]]},
"kerb": {"righe":1,"solo":true,"fase":0,"tratto":1,"giunti":[[0.298,0.498,0.701,0.998]]}
}
```

## `camminabile.json`

Per camminare e urtare **senza leggere i triangoli**. Che cosa
significano e che cosa se ne garantisce lo dice **`docs/CAMMINABILITA.md`**,
che vince su questa tabella; qui c'è solo la forma. Due cose sono dette con le
parole di JSON: una quota senza fine è `null` (`−∞` per il piede, `+∞` per la
cima) e `liberi` è fatto di righe di caratteri invece che di bit.

| Campo | Che cos'è |
|---|---|
| `formato` | la versione |
| `nome` | il nome della città |
| `terreno` | il suolo: `x`, `y` (angolo sud-ovest), `lato` (passo), `colonne`, `righe`, `quote` (`colonne × righe` numeri, riga per riga da sud-ovest, al decimo di millimetro). Ogni cella è tagliata in due triangoli lungo la diagonale **da sud-est a nord-ovest**; dentro un triangolo il suolo è un piano; fuori dal reticolo continua com'è al bordo. È `Terrain::height_at` del nucleo. Una città piatta ha una sola quota. `banchine`: dove il suolo è più basso del reticolo e vale al suo posto, una lista per banchina di triangoli `est, nord, quota` × 3 (vedi `docs/CAMMINABILITA.md`) |
| `materie` | i nomi delle materie, nell'ordine a cui si riferiscono gli ostacoli |
| `ostacoli.campi` | i nomi dei numeri di ogni riga, nell'ordine: `ax, ay, bx, by, nx, ny, piede, cima, bit, materia` |
| `ostacoli.valori` | una riga per ostacolo: un **segmento verticale** tra `(ax, ay)` e `(bx, by)`; `(nx, ny)` normale unitaria verso il lato su cui si può stare; `piede` e `cima` le quote che occupa (`null` = senza limite: `piede` nullo «da terra in giù», `cima` nulla «non si scavalca»); `bit`: **1** si può stare da tutti e due i lati (un muro libero), senza solo dal lato della normale (il contorno di un edificio); **2** ferma i piedi e non il corpo (il fianco di un pavimento); **4** `piede` e `cima` sono quote sul mare, senza sono **dal suolo** in quel punto; `materia`: il posto in `materie` |
| `ostacoli.quanti` | quante righe |
| `ostacoli.soccorso` | fino a che profondità dietro un ostacolo a un lato solo un corpo viene rimesso fuori (metri) |
| `pavimenti` | ciò che regge **sopra il suolo** (gradini, pianerottoli, pavimenti dei portici, podi): per ognuno `contorno` (`[x, y, x, y, …]`, antiorario), `quota` (sul mare, superficie piana), `sotto` (`null` = pieno fino a terra; un numero = la quota dell'intradosso, sotto si passa), `materia` (nome). Dove più pavimenti si sovrappongono vale il più alto |
| `acqua` | gli specchi d'acqua: `nome`, `contorno`, `isole`, `livello` (sul mare, `null` se non misurato) |
| `liberi` | dove un corpo di raggio `raggio` può stare: celle di lato `lato` da `(x, y)`, `righe` stringhe di `colonne` caratteri da sud a nord, `1` = libero al centro della cella. Per posare qualcuno, non per gli urti |
| `passo` | le misure di chi cammina con cui i dati sono pensati (raggio del corpo, altezza degli occhi, velocità…): le stesse dell'anteprima web |

## `alberi.json`

`file_vicino`, `file_lontano`; `lontano_da_metri` (80: da dove l'anteprima
passa al modello lontano); `modelli`: per ognuno il nome della mesh nei due
file (`vicino`, `lontano`), `forma`, `raggio` e `altezza` in metri; `alberi`:
`campi` (`modello, x, y, quota, giro, larga, alta`), `quanti`, `valori`. La
riga *n* è il nodo `albero` *n*. `quota` è dove comincia la chioma; `giro` è in
radianti, antiorario visto dall'alto; `larga` e `alta` quante volte il modello.

## `sui_tetti.json`

Ciò che sta sui tetti. La geometria è già in `citta.glb`, nelle mesh della sua
zona: questa tabella serve a chi deve distinguere un fatto da una stima (ADR
0017).

| Campo | Che cos'è |
|---|---|
| `formato` | la versione |
| `visti`, `stimati` | quante righe dell'uno e dell'altro tipo |
| `campi` | i nomi dei valori di ogni riga, nell'ordine: `cosa, x, y, largo, profondo, alto, bussola, da` |
| `valori` | una riga per cosa. `cosa`: `comignolo`, `canna`, `abbaino`, `lucernario`, `altana`, `terrazzino`, `torrino`, `impianto`; `x`, `y`: il centro, in pianta; `largo` e `profondo` in metri, di traverso e lungo il verso in cui guarda; `alto`: la cima sopra i coppi (0 per ciò che è a filo); `bussola`: il verso, in gradi; `da`: `visto` (qualcuno l'ha letto sulla foto aerea) o `stimato` (messo dove di solito ce n'è uno) |

## `luci.json`

Le luci della città di notte (ADR 0020). Sono **dati**: nella geometria non c'è
luce precalcolata, e per una luce stimata non c'è nemmeno un palo o una lanterna
(quelle della mappa e quelle viste invece ci sono, col loro palo o braccio).
Chi ha un motore le accende come sa.

| Campo | Che cos'è |
|---|---|
| `formato` | la versione |
| `dalla_mappa`, `viste`, `stimate` | quante di ciascun tipo |
| `campi` | i nomi dei valori di ogni riga, nell'ordine: `tipo, x, y, alto, quota, bussola, alzo, apertura, colore, portata, da` |
| `valori` | una riga per luce. `tipo`: `lampione` (su palo), `lanterna` (sul muro di una casa, o appesa sotto un portico), `faro` (illumina un monumento, o una piazza dall'alto), `insegna` (un'insegna luminosa: la sua luce sul marciapiede; di suo è la mesh `lit_…`); `x`, `y`: in pianta; `alto`: metri dal suolo; `quota`: metri sul mare; `bussola`: da che parte guarda, in gradi (una lanterna: da che parte guarda il suo muro; `null` per un lampione); `alzo`: di un faro, gradi sopra l'orizzonte (negativi: guarda in giù); `apertura`: di un faro, l'angolo del cono da un lato all'altro; `colore`: `#rrggbb`, sRGB; `portata`: metri oltre i quali non si vede più: dice anche quanto è forte (va col quadrato: due lampade sullo stesso palo arrivano a 14,1 m invece di 20, insieme fanno la luce di una); `da`: `mappa`, `visto` o `stimato` |

## `luoghi.json`

| Campo | Che cos'è |
|---|---|
| `formato`, `nome` | versione e nome della città |
| `origine` | `lat`, `lon` (WGS84) del punto `(0, 0)` della pianta; `metri_per_grado_est`, `metri_per_grado_nord`: `x = (lon − lon0) · est`, `y = (lat − lat0) · nord`. Entro due chilometri l'errore è di centimetri |
| `confini` | `ovest`, `sud`, `est`, `nord`: il rettangolo che contiene tutto, con un po' di vuoto attorno |
| `partenza` | `x`, `y`, `quota`: un buon punto libero da cui cominciare |
| `sole` | il sole delle anteprime (1° ottobre, 12:36 ora solare: 41° sull'orizzonte, da sud): `verso_il_sole` (unitario, nel mondo glTF), `altezza_gradi`, `bussola_gradi`, `giorno_dell_anno`, `ora`. **Nella geometria non c'è luce precalcolata**: è un suggerimento |
| `luoghi` | per ognuno `nome`, `tipo` (`piazza`, `monumento`, `chiesa`, `altro`), `x`, `y`, `quota` del suolo, `guarda_da` (`x`, `y`, `quota`, `bussola_gradi`: dove comparire per averlo davanti, e verso dove girarsi) |
| `strade` | per ogni tratto `nome` (o `null`), `tipo` (`principale`, `locale`, `pedonale`, `servizio`, `sentiero`, `ciclabile`, `scalinata`), `fondo` (il nome della superficie), `larghezza`, `ponte`, `punti` (`[x, y, x, y, …]`, la linea di mezzo). Una via è fatta di più tratti con lo stesso nome |

## `pacchetto.json`

`formato`, `nome`, `generatore`, `commit`, `data`, `dati_openstreetmap_del`;
`citta`: `file`, `dettaglio`, `triangoli` (scritti), `triangoli_disegnati`
(con ogni albero), `triangoli_senza_area_scartati`, `vertici`, `mesh`, `zone`,
`materiali`, `immagini`, `lato_zona_metri`, `lato_texture_pixel`, `tangenti`,
`scatola`; `alberi`: `quanti`, `chiome`; `materie`: per ognuna `nome`, `cede`
(`si_scheggia`, `si_sbriciola`, `va_in_frantumi`, `schegge_di_legno`,
`si_ammacca`, `si_sparge`, `lascia_passare`), `ferma_un_corpo`, `triangoli`;
`file`: nome, byte e `sha256` di ogni file (tranne questo).

## Che cosa è garantito

`pack` rilegge il file scritto (`crates/tools/src/pack/check.rs`) e fallisce
se una di queste cose non è vera; ognuna ha il suo test
(`crates/tools/src/pack/tests.rs`, sui due borghi di prova; su Rimini intera
il test `rimini_itself_packs_and_reads_back_whole`, lento, lanciato a mano
con `cargo test --release -p rimini-tools -- --ignored`, e lo stesso
controllo dentro `pack` a ogni giro del flusso):

1. intestazione, lunghezze e pezzi del file binario tornano con i byte;
2. ogni vista sta nel buffer, ogni accessor nella sua vista, su un confine
   di quattro byte;
3. ogni triangolo nomina vertici che esistono e ha un'area; indici a 32 bit
   solo dove 16 non bastano;
4. `min`/`max` delle posizioni sono quelli veri; nessun numero che non sia
   un numero;
5. normali e tangenti di lunghezza uno, `w` = ±1;
6. ogni mesh ha una primitiva, il materiale della sua superficie, e dice
   materia e superficie negli `extras` e nel nome; il suo nodo dice lo stesso;
7. ogni nodo fa parte della scena una volta; ogni pezzo è mostrato una volta,
   ogni chioma almeno una;
8. ogni immagine è un JPEG o un PNG che c'è;
9. superficie per superficie e materia per materia, i triangoli riletti più
   quelli senza area scartati sono quelli del generatore; gli alberi sono
   tanti quanti; la scatola attorno a tutto è la stessa (entro 1 cm);
10. la stessa mappa dà lo stesso pacchetto, byte per byte.

## Che cosa non è garantito

- Che ogni motore lo mostri identico: vedi «Che cosa è stato provato».
- Livelli di dettaglio, occlusione, luci precalcolate, collisioni già pronte
  per un motore: non ci sono.
- Interni: negli edifici non si entra.
- Le tinte: sono nei vertici. Un importatore che li ignora mostra la città
  chiara.
- La stabilità dei *numeri* (quante zone, quanti triangoli) fra un commit e
  l'altro: la mappa cresce. Stabili sono i nomi, gli assi, i campi.

## Che cosa è stato provato

Versione 1, 30/12/2026, su Rimini intera (codice di `insieme` 756c665):

| Con che cosa | Esito |
|---|---|
| il controllo di `pack` | riletto e uguale al mondo generato |
| validatore glTF di Khronos (`gltf-validator` 2.0.0-dev.3.10, in locale) | `citta.glb` e `alberi_lontani.glb`: **0 errori**; un avviso per ogni mesh con un rilievo, sempre lo stesso («le tangenti le calcola il motore: può non venire identico ovunque») |
| three.js (`GLTFLoader`, senza ritocchi) in Chrome senza schermo | aperta in 5 s; mesh, triangoli, alberi, materie e scatola come dichiarati. Guardate piazza Cavour, ponte di Tiberio, Arco, la città dall'alto e sette alberi da vicino; tre viste confrontate con l'anteprima web: tornano. Sulle chiome qualche fronda scura (vedi «Materiali») |
| crate `gltf` 1.4.1, il lettore di Bevy | tutti gli array, materiali e alberi letti; Bevy **a schermo** non provato |
| `camminabile.json` contro `citta.glb` | il 99,5 % dei capi dei muri a un lato solo (4.000 presi a caso) sta entro 35 cm da un vertice disegnato; specchiando il nord, il 6 % |
| flusso `Pacchetto mappa` su GitHub | **mai lanciato** |
| Unreal Engine, Blender, Godot, Unity | **non provati** |

## Peso e tempi

Rimini intera; macchina a due core, condivisa. «Prima» è il primo pacchetto
(29/12, mai consegnato), su una città con meno cose:

| | Prima | Ora | Leggera (`--detail light --textures 512`) |
|---|---|---|---|
| `citta.glb` | 585,7 MB | **368,5 MB** | 240,3 MB |
| zip | 130 MB | circa 125 MB | circa 76 MB |
| tempo di `pack` | 34 s | 57 s | 26 s |

Di `citta.glb`: posizioni 100 MB, normali 100, UV 67, tinte 33, indici 28
(tutti a 16 bit), immagini 37, documento 3,5. Lo zip scende poco perché le
tangenti e le cifre inutili si comprimevano già, e le immagini sono raddoppiate.

Sotto questa misura, senza togliere geometria, si va solo con estensioni
(numeri a 16 bit, meshopt, Draco, KTX2) che non tutti i motori leggono: non le
scriviamo. Chi ha scelto il motore può farsele dal `.glb` (per esempio con
`gltfpack`).

## Storia delle versioni

- **1** (30/12/2026): la prima consegnata.
  Senza cambio di versione: `sui_tetti.json`, `luci.json` (30/12/2026); superfici
  `lettering`, `lit_lettering`, `board`, `lit_board`, `extras.luminosa` nei materiali e
  tipo `insegna` in `luci.json` (31/12/2026).
