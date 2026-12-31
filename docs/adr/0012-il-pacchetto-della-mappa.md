# 0012 — La mappa esce come pacchetto: glTF 2.0 e dati in JSON

**Stato**: accettata (decisione dell'autore del 29/12/2026: questa repo
costruisce solo la mappa; movimento e gioco stanno in un altro progetto, con
un motore non ancora scelto).

## Contesto

Fin qui la città usciva in due modi, tutti e due nostri: le mesh passate a
Bevy dentro lo stesso programma, e il formato dell'anteprima web (ADR 0005:
un indice JSON e un blocco binario compatto, fatto per una pagina sola). Un
altro progetto, in un'altra repo e forse con un altro motore, non può leggere
né l'uno né l'altro senza riscrivere un lettore.

## Decisione

- `rimini-tools pack` scrive una cartella: la città in **glTF 2.0 binario**,
  più tre file JSON e due testi (`docs/PACCHETTO.md` è il contratto, campo
  per campo, con un numero di versione).
- Il glTF è **senza estensioni**: posizioni, normali e UV in float,
  UV già in scala nei vertici, materiali metallo-ruvidezza semplici, uno per
  superficie, una primitiva per mesh. Tutto ciò che un importatore qualunque
  (Bevy, Godot, Unity, Unreal, Blender, three.js) legge senza opzioni.
- La città è tagliata in **zone quadrate**; in ogni zona una mesh per
  superficie e per materia. La materia sta negli `extras` **e nel nome**
  (`zona_superficie_materia`): non tutti gli importatori conservano gli
  `extras`, tutti conservano i nomi.
- Ciò che serve a camminare e a sapere dov'è una cosa sta **fuori** dal glTF,
  in JSON semplice (`camminabile.json`, `luoghi.json`): si legge in ogni
  linguaggio senza una libreria 3D.
- Il comando **rilegge ciò che scrive** e fallisce se non torna; non legge
  orologio né git (commit e data li passa chi lo lancia): la stessa mappa dà
  lo stesso pacchetto.
- **Una dipendenza in più**, `sha2`, già usata da `rimini-web`: le somme di
  controllo dei file. Per il resto nessuna: il documento glTF si scrive con `serde_json`,
  il contenitore binario sono venti byte d'intestazione, le immagini con
  `jpeg-encoder` che c'era già. Il crate `gltf` non serve per scrivere.
- Il flusso `Pacchetto mappa` lo costruisce su GitHub **solo a mano** e lo
  tiene 7 giorni come artefatto: niente release, niente etichette.
- **Le chiome sono istanze**: un nodo per albero, con posto, giro e misura, che
  mostra una mesh in comune. È glTF puro. Stese in triangoli
  (`Grove::as_triangles`) sarebbero oltre due milioni di triangoli in più nel
  file invece di 133 mila.
- **Vicino e lontano in due file.** glTF da solo non sa dire «questo o
  quello»: `MSFT_lod` è un'estensione che pochi leggono, e nello stesso file
  tutti i motori mostrerebbero le due chiome insieme. `alberi_lontani.glb` ha
  gli stessi nodi con gli stessi nomi.
- **Il peso si toglie senza estensioni**: niente tangenti (glTF chiede al
  motore di calcolarle), numeri arrotondati sotto il visibile, vertici uguali
  scritti una volta, tinte a 8 bit. Si perde qualcosa solo sulla carta.

## Alternative scartate

- **Il formato dell'anteprima web**: 16 byte per vertice invece di 36, ma è
  nostro: ogni motore avrebbe bisogno di un lettore scritto apposta.
- **`KHR_mesh_quantization`** (stessi 16 byte, dentro glTF): è un'estensione
  *obbligatoria* per chi legge, e Bevy 0.20 non la ha
  (`bevy_gltf-0.20.1/src/lib.rs`, tabella delle estensioni).
- **`KHR_texture_transform`** per la ripetizione delle texture: facoltativa,
  e Bevy 0.20 la applica solo al colore di base. Le UV in scala non chiedono
  niente a nessuno.
- **Draco / meshopt**: comprimono molto, ma servono un decodificatore nel
  motore e un crate qui. Lo zip del pacchetto fa già buona parte del lavoro.
- **FBX, USD**: formati di scambio più ricchi, ma chiusi o molto più grandi
  da scrivere a mano; glTF è lo standard aperto che tutti importano.
- **Un nodo per edificio**: comodo per chi vuole abbattere una casa, ma sono
  migliaia di nodi per decine di materiali: centinaia di migliaia di oggetti
  da disegnare. Le zone tengono i pezzi nell'ordine delle migliaia.

## Conseguenze

- Il pacchetto pesa: i float costano. Rimini intera sta nelle centinaia di
  megabyte (i numeri sono in `docs/PACCHETTO.md`); chi vuole meno ha
  `--detail light` e `--textures`.
- La città esce in tre modi (Bevy, web, pacchetto) dalla stessa
  `rimini_worldgen::build`: una modifica al mondo si vede in tutti e tre, ma
  una modifica ai materiali va riportata in `client/src/look.rs`,
  `web/app.js` e `tools/src/pack/gltf.rs`.
- Il contratto ha una versione: cambiare un nome o un asse non è più una
  modifica locale.
- Le fronde a due facce hanno le normali della chioma: dove il motore le gira
  per chi vede il retro, qualche fronda ai bordi annerisce. Raddoppiare le
  facce lo eviterebbe, ma darebbe facce coincidenti a chi poi accende le due
  facce nel suo motore. Il rimedio è scritto nel LEGGIMI.
