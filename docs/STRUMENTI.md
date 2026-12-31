# Strumenti

## 1. I controlli

```sh
cargo xtask check --core   # formato, clippy, test, architettura — senza Bevy
cargo xtask check          # lo stesso con client e programma, come la CI
cargo xtask arch           # solo la regola delle dipendenze
```

## 2. `rimini-tools`

```sh
cargo run -p rimini-tools -- stats  [--file MAPPA]   # edifici, strade, triangoli per materiale, tempi
cargo run -p rimini-tools -- map    [--file MAPPA] [--output pianta.svg]
cargo run -p rimini-tools -- places [--file MAPPA]   # luoghi con le coordinate per --start
cargo run -p rimini-tools -- check  MAPPA            # il rapporto dell'importazione
cargo run -p rimini-tools -- above  --file MAPPA [--output target/dall-alto]   # il mondo visto dall'alto, per scripts/controllo_modello.py
cargo run -p rimini-tools -- textures [--size 512] [--only fronds] [--output cartella]
cargo run -p rimini-tools -- web    --file MAPPA [--materials assets/materials] [--output web/dati]
cargo run -p rimini-tools -- pack   --file MAPPA [--materials assets/materials] [--output pacchetto]
```

`web` scrive i dati dell'anteprima nel browser (`docs/adr/0005`). Per
guardarla: `python3 -m http.server --directory web` e aprire la pagina; con
`?prova` nell'indirizzo la pagina espone `window.rimini` (mettersi in un
punto, camminare, scattare), che è ciò che usano le prove senza schermo.
`scripts/pacchetto_web.sh` fa lo zip per il server di casa. Oltre alla città
(`citta.json`, `citta-N-impronta.bin`) scrive la luce dei lampioni vista dall'alto
(`notte-N-….bin`): la pagina la chiede solo a chi preme «Notte» (tasto N). `cielo-N-….bin`
(quanto cielo vede ogni punto, e l'ombra delle case) serve di giorno e si scarica subito. Con
`?prova` la notte si accende con `await rimini.notte(true)`.

`pack` scrive il **pacchetto della mappa** per un altro programma: la città
in glTF 2.0 (`citta.glb`), i dati per camminarci (`camminabile.json`), i
luoghi (`luoghi.json`), `LEGGIMI.md` e `CREDITI.md`. Il formato, le opzioni
(`--detail`, `--textures`, `--zone`, `--separate`, `--tangents`,
`--commit`, `--date`) e ciò che è garantito sono in `docs/PACCHETTO.md`. Il
comando rilegge ciò che ha scritto e fallisce se non torna.

Senza `--file` lavorano sul quartiere di prova inventato (`domain/src/fixtures.rs`),
che è anche quello dei test. La mappa vera è
`data/osm/centro-storico.osm.json.gz`.

### `appoggi`: ciò che non tocca terra

```sh
cargo run --release -p rimini-tools -- appoggi --file data/osm/centro-storico.osm.json.gz
cargo run --release -p rimini-tools -- appoggi --file … --around -135 -12 90 --every
```

Guarda il piede di tutto ciò che sta in piedi (gradini, basi, pilastri, muri,
panche, monumenti), ogni mezzo metro lungo il suo bordo, contro ciò che è
**disegnato** lì sotto: `sospesi` (oltre 2 cm si vede luce sotto), `affondati`
(un piano che dovrebbe vedersi sta più di 5 cm sotto il suolo), `fessure` (il
selciato non arriva fino al piede), `aperti` (un
pavimento finisce nel vuoto e il suo fianco non è disegnato fino a terra: il
capo di una gradinata, il bordo di un podio). Luogo per luogo, i peggiori per
primi.

Alla fine dice anche dove **si guarda dentro un edificio** (`muri che
mancano`): da mezzo metro fuori si guarda dritto ogni muro, ogni 25 cm in
lungo e ogni metro in alto, dovunque lì davanti ci sia aria (per la strada, in
un cortile, sopra il tetto del vicino), e qualcosa deve mostrare la faccia. Ciò
che è aperto apposta (archi, portici, passaggi, logge) lo sa da
`floor::access_of`. Una prova tiene il numero a **zero su Rimini intera**: se
torna a salire, quasi sempre un muro è stato preso per muro di confine con un
vicino che invece è aperto, più basso, o finisce prima.

I muri di confine li taglia `runs_of` (`worldgen/src/building.rs`): dove il
vicino finisce il taglio è al centimetro, sopra il vicino il muro parte dalla
gronda **di lui, alla quota di lui** (in salita le due case non stanno allo
stesso livello), una fessura oltre i 20 cm ha i suoi due muri, e ciò che si
vede prosegue un palmo dietro ciò che nasconde il resto. Lo zoccolo è una
lastra davanti al muro: il muro gli scende dietro, o dall'alto e dagli
spigoli si guarda dentro.

La regola che lo tiene a zero: ciò che si costruisce in piano e si alza al
suolo passa anche da `Chunk::root_since`, che fa scendere i suoi piedi di
30 cm nel terreno (`DUG_IN`). Accanto a una carreggiata l'asfalto è un cordolo
più basso del suolo: senza radici lì tutto resta a mezz'aria di 12 cm. Un
primo gradone che muore nel selciato in salita è giusto così (è come nel vero)
e resta fra gli `affondati`, come le soglie delle case in pendenza: la casa sta
in piano (ADR 0008) e a monte il marciapiede copre il gradino della porta. La prova: `crates/tools/tests/rests.rs`.

### `cammino`: dove disegno e passo non coincidono

```sh
cargo run --release -p rimini-tools -- cammino --file data/osm/centro-storico.osm.json.gz
cargo run --release -p rimini-tools -- cammino --file … --around -133 5 120 --close
```

Genera il mondo e ci stende sopra ciò che ferma e ciò che regge
(`rimini_worldgen::audit`, ADR 0011): conta le **barriere invisibili** (un
ostacolo senza niente di disegnato), i **muri attraversabili** (disegnato
all'altezza di una persona, senza ostacolo), i **pavimenti senza
superficie**, i **piedi fuori dal disegno** (per quanti centimetri), ed
elenca i luoghi edificio per edificio, con un punto d'esempio (pianta e
latitudine/longitudine). Sulla città intera campiona (un punto ogni 4 m, un
muro su 7); con `--around EST NORD RAGGIO --close` guarda un posto solo, ogni
metro e ogni muro. `--every` scrive ogni punto, uno per riga. Che cosa garantiscono i dati che passano il controllo è in
`docs/CAMMINABILITA.md`.

## 3. Il gioco da riga di comando

```sh
cargo run -- --windowed --quality medium
cargo run -- --windowed --start=-110,-5,250,4,0 --hours 18
cargo run -- --test-district --painted
```

`--start` vuole metri a est, metri a nord (come li stampa `places`),
direzione in gradi da nord, sguardo in su, metri da terra (più di zero: in
volo). Scritto con `=` perché i numeri negativi non sembrino opzioni.

## 4. I flussi su GitHub

| Flusso | Quando parte | Che cosa fa |
|---|---|---|
| `CI` | a ogni pull request e su `main` | i controlli, in due lavori: nucleo e client |
| `Dati OSM` | a mano, o se cambia la richiesta in un ramo | scarica l'istantanea e la salva nella repo |
| `Dati Regione` | a mano, o se cambia lo script in un ramo | prende terreno, altezze e ortofoto dai servizi della Regione e li salva in `data/regione/` (niente, se i servizi non rispondono fino in fondo) |
| `Dettagli Regione` | a mano, o se cambia `data/regione/dettagli.json` in un ramo | per ogni luogo dell'elenco salva l'ortofoto della Regione a 20 cm in `data/regione/dettagli/` |
| `Fonti Regione` | a mano, o se cambia lo script in un ramo | chiede ai servizi della Regione che cosa pubblicano e se copre Rimini (solo testo): `data/regione/servizi.json` |
| `DBTR Regione` | a mano, o se cambia lo script in un ramo | prende dal database topografico case, strade, verde e ponti: `data/regione/dbtr-*.json.gz`. Ciò che c'è già non si riscarica |
| `Infrarosso Regione` | a mano, o se cambia lo script in un ramo | prende l'infrarosso del volo 2023-24: `data/regione/infrarosso*` e `vegetazione.json.gz` |
| `Rive Regione` | a mano, o se cambia lo script in un ramo | prende le quote ogni mezzo metro attorno all'acqua: `data/regione/rive.json.gz` |
| `Comune Rimini` | a mano, o se cambia lo script in un ramo | prende dai dati aperti del Comune edifici, monumenti e parchi: `data/comune/`. Ciò che c'è già non si riscarica |
| `Texture` | a mano, o se cambia l'elenco in un ramo | scarica i set fotografici e li salva nella repo |
| `Release` | a mano, o con un'etichetta `v*` | costruisce il gioco per Windows |
| `Pacchetto mappa` | **solo a mano** | impacchetta Rimini intera (`scripts/pacchetto_mappa.sh`) e lascia lo zip come artefatto per 7 giorni. Non pubblica e non scrive niente nella repo |

## 5. Catture senza schermo

Dove non c'è una scheda video (CI, sessioni cloud) il gioco si guarda così:

```sh
sudo apt-get install -y libasound2-dev libudev-dev libwayland-dev \
    libxkbcommon-dev mesa-vulkan-drivers xvfb
cargo build
xvfb-run -a target/debug/rimini --assets assets --quality medium \
    --size 1280x720 --start=-110,-5,250,4,0 \
    --capture catture --capture-at 1 --capture-fps 2
```

Salva `catture/shot-01-001.0s.png` ed esce. Con `--capture` il tempo di gioco
avanza di un passo fisso per fotogramma (`--capture-fps`), gli shader si
compilano prima di disegnare e il mouse non viene catturato: la stessa
riga dà sempre la stessa immagine.

Da sapere:

- Rimini intera su rendering software impiega circa un minuto e occupa
  qualche gigabyte: **una cattura alla volta**.
- `--quality low` non ha né cielo né ombre: serve a provare che parte, non a
  giudicare l'aspetto. Per quello, `medium`.
- Punti di vista che dicono molto: piazza Cavour (`-110,-5,250,4,0`), corso
  d'Augusto verso l'arco (`245,-386,142,6,0`), dall'alto sopra piazza Tre
  Martiri (`150,-250,315,-24,130`).
- `--tour 2 --capture-at 1,3,5,7` visita un luogo ogni due secondi e ne
  fotografa quattro in un colpo solo.

## 6. Guardare un posto solo, in fretta

`scripts/guarda.sh` fa tutto in un colpo: esporta (con `ZONA="est nord raggio"`
solo un ritaglio), serve la pagina e salva le immagini. Qui sotto, i passi a mano.

Rimini intera nel browser, senza scheda video, impiega minuti a comparire.
Per lavorare a una piazza basta un ritaglio:

```sh
python3 scripts/ritaglio.py 73 -172 190    # est, nord, raggio in metri: qui piazza Tre Martiri
cargo run -p rimini-tools -- web --file target/ritaglio/osm/centro.osm.json \
    --materials assets/materials --output target/ritaglio/web/dati
python3 -m http.server --directory target/ritaglio/web 8766
```

La pagina compare in un paio di secondi. Il ritaglio ha accanto gli stessi
file dell'istantanea intera (correzioni, pavimentazioni, dati della Regione),
quindi si vede ciò che si vedrà a Rimini. Tre cose da sapere:

- i file di `data/osm` nel ritaglio sono **copie** (erano collegamenti, e una
  prova scritta lì sovrascriveva le correzioni vere): ci si può provare di tutto,
  ma **dopo aver cambiato `data/osm` lo script va rilanciato**;
- il centro della pianta è il mezzo degli edifici *del ritaglio*: lo script
  dice di quanto si sposta, e i punti di vista vanno corretti di tanto;
- con `?prova` in fondo all'indirizzo la pagina non disegna da sola: espone
  `window.rimini` (`metti(x, y, bussola, sguardo, quota)`, `scatta()`,
  `suolo(x, y)`…) e mette `data-pronta="si"` sul `body` quando è pronta. Senza
  `?prova` quei comandi non ci sono e un controllo automatico aspetta invano.

### La luce dell'anteprima

Una tinta si giudica sotto una luce, e la luce della pagina (`GIORNO` in
`web/app.js`) è tarata sulle fotografie dell'autore, al sole e in ombra (ADR
0022): il sole di `Daytime::RAKING`, nell'ombra ciò che scende dal cielo che quel
punto vede (`cielo-1-….bin`) e ciò che rimandano muri e lastricati al sole.

Per provare un'altra luce senza ricaricare, con `?prova`:
`rimini.luce.delGiorno.uVolta.value.multiplyScalar(1.2); rimini.scatta()`
(`uVolta` il cielo, `uRimando` il rimbalzo, `sole`, `scena`, `pittore`). Si misura
sempre **sia al sole sia in ombra** e in tutte e due le qualità (`&q=leggera`): la
leggera non ha riflessi e ha numeri suoi. Le nuvole e la foschia non toccano i
colori vicini. Il gioco (Bevy) ha il cielo vero e una luce calda di rimbalzo
(`BOUNCED_LIGHT` in `client/src/scene.rs`).
