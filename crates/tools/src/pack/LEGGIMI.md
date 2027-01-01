# {{nome}} — pacchetto della mappa

La città in 3D, da aprire in un motore o in un programma di modellazione:
geometria e materiali in glTF 2.0, più i dati per camminarci e per sapere dove
sono le cose. Qui dentro non c'è nessun gioco: solo la mappa.

| | |
|---|---|
| Versione del formato | **{{formato}}** |
| Nato dal commit | `{{commit}}` |
| Costruito il | {{data}} |
| Dati di OpenStreetMap del | {{data_mappa}} |
| Scritto da | {{generatore}} |
| Dettaglio | {{dettaglio}} |

**Provato davvero**: validatore glTF di Khronos, three.js, il lettore glTF che
usa Bevy (senza disegnare). **Non provato**: Unreal Engine, Blender, Godot,
Unity, Bevy a schermo. Le istruzioni per questi vanno verificate: ogni
capitolo dice che cosa guardare.

## Che cosa c'è

{{elenco_file}}

- `{{file_citta}}` — la città: {{triangoli}} triangoli scritti, {{disegnati}}
  disegnati con ogni albero al suo posto; {{vertici}} vertici, {{mesh}} mesh in
  {{zone}} zone, {{materiali}} materiali.
- `alberi_lontani.glb` — le stesse {{chiome}} chiome negli stessi
  {{alberi}} posti, più leggere: da usare **al posto** di quelle di
  `{{file_citta}}` oltre gli 80 m, mai insieme. Se non ti serve, ignoralo.
- `alberi.json` — la tabella degli alberi, per chi li pianta da codice.
- `sui_tetti.json` — comignoli, canne, lucernari, torrini: dove sono e se
  qualcuno li ha **visti** sulla foto aerea o sono **stimati** (messi dove di
  solito ce n'è uno). La geometria è già in `{{file_citta}}`.
- `luci.json` — le luci della notte (lampioni, lanterne sui muri, fari dei
  monumenti): dove, quanto alte, colore, portata, e se vengono dalla mappa, se
  qualcuno le ha **viste** o se sono **stimate**. Nella geometria non c'è luce.
- `camminabile.json` — per camminare e urtare senza leggere i triangoli:
  terreno, ostacoli, pavimenti, acqua, dove si può stare, misure del passo.
- `luoghi.json` — luoghi con nome e punto in cui comparire, strade, partenza,
  origine geografica, confini, sole.
- `pacchetto.json` — versione, commit, date, conteggi, che cosa succede a ogni
  materia quando la si colpisce, e il SHA-256 di ogni file.
- `CREDITI.md` — fonti e licenze: **vanno riportati** in ciò che pubblichi.

## Assi e unità

- **Metri.** Quote in metri sul livello del mare.
- **Nel glTF: X = est, Y = su, Z = sud.** Il **nord è verso −Z**. Destrorso,
  come vuole glTF.
- **Nei file JSON** la pianta è `x` = est, `y` = nord, dalla stessa origine:
  il punto `(x, y)` a quota `q` nel glTF è `(x, q, −y)`.
- L'origine è a lat {{origine_lat}}, lon {{origine_lon}} (WGS84); i metri per
  grado sono in `luoghi.json`.
- La città sta nei `confini` di `luoghi.json`. L'ingombro del file è molto più
  largo (chilometri per lato): è il prato fino all'orizzonte.

## Com'è fatta la città

- **Zone** di {{lato_zona}} m: ognuna è un nodo `zona_e01n02` (`e`/`o` = zone a
  est/ovest dell'origine, `n`/`s` = a nord/sud), col suo quadrato negli
  `extras`. Si possono nascondere, esportare o scambiare una per una.
- **Dentro ogni zona una mesh per superficie e per materia**, col nome
  `zona_superficie_materia`: `e01n02_plaster_stone` è disegnata come intonaco
  ed è fatta di pietra. Il primo pezzo è la zona, **l'ultimo è la materia**.
- **Materia anche negli `extras`** di nodo e mesh:
  `{"materia": "stone", "superficie": "plaster", "zona": "e01n02"}`. Le
  materie: plaster, brick, stone, marble, terracotta, glass, wood, iron,
  bronze, paving, asphalt, gravel, earth, water, foliage. Come cede ognuna
  (si scheggia, va in frantumi…) e se ferma un corpo: `pacchetto.json`,
  `materie`.
- **Alberi**: {{chiome}} chiome (`chioma012_fronds_foliage`) mostrate da
  {{alberi}} nodi (`albero0123_fronds_foliage`), ognuno con posto, giro e
  misura suoi: sono istanze, glTF puro. I **tronchi** sono uno per albero,
  dentro le mesh `bark` e `pale_bark` della zona.
- **Materiali**: uno per superficie, metallo-ruvidezza, nessuna estensione.
  Texture di {{lato_texture}} px (il doppio per i lastricati grandi e le
  fronde), ripetute: la scala è già nelle UV.
- **Le tinte sono nei vertici** (`COLOR_0`, lineare): il colore di ogni casa
  moltiplica una texture chiara. Un motore che ignora i colori dei vertici
  mostra la città tutta chiara.
- **Patina** (`stains`): sporco e colature, un velo semitrasparente
  (`alphaMode: BLEND`) 6 mm davanti ai muri; l'opacità è quella dell'immagine
  per quella dei vertici. Senza ombra. Si può non caricarla: la città resta
  intera, più pulita.
- **Insegne** (`lettering`, `lit_lettering`): le scritte, un velo come la
  patina, lettera per lettera; la loro tavola è `board` (o `lit_board`). Quelle col
  nome che comincia per `lit_` di notte sono accese: date loro luce propria del
  colore che hanno (`extras.luminosa` nel materiale). Si possono non caricare.
- **Fronde** (`fronds`): ritagliate (`alphaMode: MASK`) e a due facce.
- **Tangenti**: {{tangenti}}.
- I muri hanno una faccia sola: da dentro un edificio non si vedono.

## Aprirla

### Blender (non provato)

1. File → Importa → glTF 2.0 → `{{file_citta}}`. Converte da sé a Z in alto:
   X = est, Y = nord, Z = su.
2. Il file è grande: aspettati una lunga attesa e molta memoria occupata.
3. Guarda: un palazzo è alto metri; le case hanno colori diversi (se no, nel
   materiale mancano i colori dei vertici); gli alberi hanno la chioma.
4. Per vedere fino all'orizzonte alza *Clip End* della vista (per esempio
   10 000 m).

### Unreal Engine 5 (non provato)

1. Prova prima su un progetto vuoto. File → **Import Into Level** →
   `{{file_citta}}` (importatore Interchange): così gli alberi prendono posto,
   giro e misura dai loro nodi. Trascinando il file nel Content Browser si
   importano le mesh, ma le chiome vanno poi piantate da `alberi.json`.
2. **Texture deformate sui lastricati**: accendi *Use Full Precision UVs* per
   le Static Mesh. Le UV sono tenute vicine a zero apposta, ma una piazza
   grande resta lunga.
3. **Unità**: glTF è in metri, Unreal in centimetri; dovrebbe convertire da
   solo. L'Arco d'Augusto deve misurare più di mille unità, non dieci.
4. **Nord**: verificalo con due luoghi di `luoghi.json`. L'attesa, da
   controllare, è X = est, Y = sud, Z = su, in centimetri.
5. **Tinte**: se le case sono tutte chiare, nel materiale va moltiplicato il
   *Vertex Color* per il colore di base.
6. **Rilievi al contrario**: le normali sono in convenzione OpenGL (verde in
   su); se sembrano scavati, inverti il canale verde delle texture `_rilievo`.
7. **Fronde**: per il materiale `fronds` prova *Two Sided Foliage*. Se restano
   foglie nere, moltiplica la normale per *TwoSidedSign* (vedi «Fronde
   scure»). Se da lontano le chiome si diradano, nella texture
   `fronds_colore` va conservata la copertura dell'alfa nelle mip.
8. **Collisioni**: *Use Complex Collision As Simple* sulle Static Mesh (usa i
   triangoli), oppure muri e pavimenti da `camminabile.json`. I materiali
   fisici si attaccano per nome: l'ultimo pezzo del nome è la materia.
9. **Livelli di dettaglio**: Nanite, o quelli automatici. Per le chiome c'è già
   il modello lontano: `lontana012` è `chioma012` visto da oltre 80 m.

### Godot 4 (non provato)

Copia `{{file_citta}}` nel progetto e istanzialo. Assi e unità sono già i suoi
(Y in alto, metri, nord verso −Z). Se i lastricati tremano, nelle opzioni di
importazione disattiva la compressione delle mesh. Collisioni: da
`camminabile.json`, o generate dalle mesh.

### Bevy 0.20 (letto col suo lettore, non provato a schermo)

```rust
commands.spawn(WorldAssetRoot(
    asset_server.load(GltfAssetLabel::Scene(0).from_asset("{{file_citta}}")),
));
```

- Servono le funzioni `jpeg` e `png`, oltre al caricatore glTF. Assi già
  giusti: lascia spenta la conversione delle coordinate.
- Gli `extras` arrivano come `GltfExtras` e `GltfMeshExtras` (testo JSON).
- Bevy non fa da sé le copie rimpicciolite delle texture JPEG e PNG: da
  lontano sfarfallano finché non le generi.
- Per le fronde come nella nostra anteprima: `double_sided = false` e
  `cull_mode = None` sul materiale `fronds`.

### three.js (provato)

```js
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
new GLTFLoader().load('{{file_citta}}', (gltf) => {
  scene.add(gltf.scene);
  gltf.scene.traverse((o) => { if (o.isMesh) console.log(o.name, o.userData.materia); });
});
```

## Fronde scure

Le normali delle fronde dicono come gira la **massa della chioma**, non la
singola foglia. Un materiale glTF a due facce gira la normale a chi guarda il
retro: ai bordi e da sotto qualche fronda risulta quasi nera. Non è un errore
del file: si toglie dicendo al motore di non girarla (vedi sopra).

## Camminare e urtare

- `terreno`: reticolo di quote, riga per riga da sud-ovest, passo `lato`; ogni
  cella è tagliata lungo la diagonale da sud-est a nord-ovest.
- `ostacoli.valori`: segmenti verticali, dieci numeri ciascuno (l'ordine è in
  `campi`): due capi, normale verso il lato libero, `piede`, `cima`, `bit`,
  `materia` (posto nell'elenco `materie`). `piede` nullo = da terra in giù;
  `cima` nulla = non si scavalca. I bit si sommano: **1** si può stare da tutti
  e due i lati; **2** ferma solo i piedi (il fianco di un pavimento); **4**
  piede e cima sono quote **sul mare**, senza sono **dal suolo** in quel punto.
- `pavimenti`: ciò che regge sopra il suolo (gradini, portici, podi), con
  contorno, quota sul mare e `sotto` (nullo = pieno fino a terra). Dove si
  sovrappongono vale il più alto che un passo raggiunge.
- Con i piedi a quota *p*: un ostacolo ferma se `p + alzata < cima` e
  `piede < p + corpo` (le misure sono in `passo`).
- `soccorso`: chi supera un ostacolo a un lato solo di meno di così torna
  davanti. Il raggio del tuo corpo deve essere più grande di `soccorso`.
- **Carreggiate**: l'asfalto è disegnato 12 cm più in basso di `terreno`. Per
  avere i piedi sull'asfalto prendi la quota dalla mesh.
- `liberi`: celle in cui un corpo può comparire (`1`), righe da sud a nord.

## Che cosa è misurato e che cosa è stimato

- **Misurato**: pianta di edifici, strade e acqua (OpenStreetMap); quote del
  terreno, altezze di edifici e alberi dove c'è un rilievo, colore dei tetti
  (Regione). Alcuni monumenti e palazzi — Arco d'Augusto, ponte di Tiberio,
  piazza Cavour, parte del Corso — da fotografie con licenza libera e
  ortofoto; anche lì ciò che le foto non mostrano è stimato.
- **Stimato**: le facciate di quasi tutte le altre case (finestre, porte,
  colori), le altezze che nessuno ha misurato, molte specie d'albero e i loro
  tronchi, retri e cortili. È verosimile, non vero.
- Voce per voce, con la fonte accanto, è scritto nella repo della mappa.

## Limiti noti

- Niente interni; porte e portoni sono disegnati chiusi e fermano. Si passa
  sotto i portici misurati e nei passaggi della mappa.
- Le scale della mappa senza misure sono un piano inclinato.
- Niente luci precalcolate né livelli di dettaglio per gli edifici.
- Vetri e acqua sono opachi: riflessi e trasparenze li fa il motore.
- Un edificio sta nella zona del suo centro: può sporgerne di qualche metro.
- Le poche discordanze note fra disegno e passo sono elencate nella repo
  (`docs/CAMMINABILITA.md`).

## Crediti da mostrare

> {{crediti}}

Gli obblighi, per esteso, in `CREDITI.md`.
