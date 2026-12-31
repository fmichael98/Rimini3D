# Manuale: portare avanti il lavoro da qualunque posto

Per chi prende in mano la repo per la prima volta, persona o modello, senza
sapere niente di come si è lavorato fin qui. Dice come si mette in piedi, come
si aggiunge un pezzo di città dall'inizio alla fine, come si controlla e come
si consegna. Tutto ciò che serve è nella repo, **tranne le fotografie** (§3).

| Vuoi sapere | Leggi |
|---|---|
| che cosa c'è da fare e chi fa che cosa | [`PIANO.md`](PIANO.md) e le [issue](https://github.com/fmichael98/Rimini3D/issues) |
| a che punto è ogni zona, e da dove si riprende | [`RIPRESA.md`](RIPRESA.md) |
| le regole del codice | [`../CLAUDE.md`](../CLAUDE.md) |
| come è fatto il programma | [`ARCHITECTURE.md`](ARCHITECTURE.md) |
| le parole dei dati (`correzioni.json` e gli altri) | [`DATI.md`](DATI.md) |
| le misure dei luoghi già studiati | [`schede/`](schede/) |
| come si passa la mappa a un gioco | [`PACCHETTO.md`](PACCHETTO.md), [`CAMMINABILITA.md`](CAMMINABILITA.md) |

## 1. Mettersi in piedi (mezz'ora, quasi tutta di attesa)

Serve: Git, [Rust](https://rustup.rs), Python 3.10+, Node 20+ (solo per le
immagini di prova). 8 GB di memoria bastano. Va bene Linux, Mac o Windows; gli
script `.sh` su Windows si lanciano da WSL o Git Bash.

```sh
git clone https://github.com/fmichael98/Rimini3D && cd Rimini3D
cargo xtask check --core        # la prima volta compila: 10-20 minuti
```

Se la versione di Rust in `rust-toolchain.toml` non si può scaricare:
`rustup override set stable` nella cartella. Su Linux, per il programma con
Bevy, anche `libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`.

**Vedere la città nel browser** (non serve internet, né una scheda potente):

```sh
cargo run --release -p rimini-tools -- web --file data/osm/centro-storico.osm.json.gz \
    --materials assets/materials --output target/pagina/dati     # uno o due minuti
cp -r web/{app.js,index.html,stile.css,icona.svg,lib} target/pagina/
python3 -m http.server --directory target/pagina 8766            # poi http://localhost:8766
```

**Farne immagini senza schermo**, che è come si controlla il lavoro:

```sh
(cd scripts/prove && npm install playwright && npx playwright install chromium)   # una volta
scripts/guarda.sh target/viste "arco:291,-446,323,18,1.7"     # est,nord,bussola,sguardo,altezza
ZONA="282 -433 120" scripts/guarda.sh target/viste "arco:…"   # solo un ritaglio: secondi
```

Est e nord sono metri dal centro della pianta: `rimini-tools places` elenca
tutti i luoghi con le loro coordinate. Nel ritaglio il centro si sposta: di
quanto, lo dice lo script.

## 2. Il giro di un pezzo di città

L'esempio è un palazzo. Vale per una piazza, un ponte, un albero.

1. **La issue.** Una libera, presa con un commento (`CONTRIBUTING.md`).
2. **Che cosa c'è già.** Cerca il luogo in `data/osm/correzioni.json` (la chiave
   è l'id di OpenStreetMap, `way/…`, o `nuovo/…` per ciò che la mappa non ha),
   nella sua scheda in `docs/schede/`, in `docs/schede/da-fare/` (che cosa resta, voce per voce).
   Molto è già misurato: non rifarlo.
3. **Guardare.** Le fonti ammesse, in ordine: fotografie del progetto (§3);
   Wikimedia Commons con licenza letta file per file; ortofoto a 20 cm
   (`data/regione/dettagli/`); laser, terreno, database topografico
   (`data/regione/`, `docs/FONTI.md`); catasto (`data/catasto/`). **Mai** Google,
   Apple, Bing, Mapillary, nemmeno per «dare un'occhiata».
4. **L'inventario.** Prima di disegnare si scrive tutto ciò che si vede, a
   ritagli ingranditi: aperture, cornici, pluviali, crepe, macchie, chiusini,
   cestini, insegne. È ciò che fa la differenza fra una casa e *quella* casa.
5. **Misurare** (§4). Ogni numero è **misurato** (da quale fonte, con quale
   scarto) o **stimato**: si scrive quale dei due. Un numero inventato
   presentato come vero è l'unico errore che non si ripara.
6. **Scrivere i dati.** Prima si prova con le parole che ci sono (`DATI.md` le
   ha tutte): quasi sempre bastano, e allora il lavoro è solo in
   `correzioni.json`. Una parola nuova si aggiunge per tutti, non per un caso.
7. **Disegnare**, se serve codice: `crates/domain` (che cosa è, che cosa ferma,
   che cosa regge) → `crates/osm` (come si legge) → `crates/worldgen` (come si
   disegna). Ogni passo con la sua prova accanto.
8. **Guardare** con `scripts/guarda.sh`, **dallo stesso punto della
   fotografia**, e confrontare a fianco a fianco. Poi girarci intorno: tutti i
   lati, il tetto, da vicino, in ombra. Quasi ogni difetto segnalato finora si
   vedeva in un'immagine che nessuno aveva fatto.
9. **Percorrere**: si entra dove è aperto, si sale dove c'è una scala, ci si
   ferma solo contro ciò che si vede (§5).
10. **I controlli** (§5), la scheda aggiornata, la pull request.

## 3. Le fotografie

**Non sono nella repo**, e non ci devono entrare: hanno persone dentro o non si
possono ridistribuire. Le tiene l'autore, che le passa a chi lavora a una zona
(si chiedono nella issue; etichetta `foto non pubbliche`). Le schede e gli
appunti le citano per cartella e numero (`zona_duomo/8`, `galleria-30dic/16`): i
nomi vanno conservati, o le misure perdono la loro fonte.

- Tieni la cartella **fuori** dalla repo.
- Nel gioco entrano forme, misure, colori. Mai l'immagine, nemmeno come texture.
- Non si riproducono: persone, targhe, volti in rilievo veri, stemmi, marchi
  disegnati, nomi di privati, telefoni, indirizzi web, manifesti, murales. Il
  nome di un negozio si scrive con i caratteri della repo, senza ricalcare il
  marchio.
- La fonte si scrive in `docs/CREDITI.md`.

Senza fotografie si lavora lo stesso: le issue `dati aperti`, `resa` e
`prestazioni` non ne hanno bisogno.

## 4. Misurare da una fotografia

Il metodo che ha dato scarti di 2-10 cm:

1. **Punti noti.** 6-20 punti che si vedono nella foto e di cui si sa il posto:
   spigoli degli edifici (catasto o ortofoto), quota della gronda (laser),
   paracarri, tombini.
2. **La posa della macchina.** Si cercano posizione, direzione e focale che
   mettono quei punti dove la foto li mostra (minimi quadrati, `scipy`:
   `least_squares`). Più fotografie insieme valgono molto più di una.
   `scripts/misure/posa.py` è l'esempio da copiare.
3. **Il controllo.** Scarto mediano in pixel, e una misura tenuta da parte che
   deve tornare da sola: un'altra foto, il laser, la simmetria di una facciata.
4. **Raddrizzare** la facciata sul suo piano e leggere le misure in metri.

I colori si prendono come **rapporto** con un materiale noto nella stessa foto e
nella stessa luce, poi si tarano in scena, al sole e in ombra.

## 5. I controlli

```sh
cargo fmt --all && cargo xtask check --core            # sempre
cargo xtask check                                      # se tocchi crates/client o src/
F=data/osm/centro-storico.osm.json.gz
cargo run --release -p rimini-tools -- cammino --file $F --close   # quattro zeri
cargo run --release -p rimini-tools -- appoggi --file $F           # sospesi ≤ 4, aperti 0
cargo run --release -p rimini-tools -- stats --file $F             # i triangoli
(cd scripts/prove && node sali.js "http://127.0.0.1:8766/?prova")  # sulle cose si sale
```

Le regole di chi cammina, che i controlli non dicono tutte:

- Ferma solo ciò che è disegnato, e solo fino alla sua altezza vera.
- **Su tutto si sale**: tetti, muri, panchine. Reggono i triangoli disegnati.
- Siepi e cespugli fino a 1,15 m si attraversano; i più alti cedono una ventina
  di centimetri e poi fermano (`domain/src/shrubs.rs`: `WAIST`, `SINKS`).
- Una scala disegnata si sale gradino per gradino.

## 6. Consegnare

Come dice `CONTRIBUTING.md`: un ramo, una pull request, la CI verde, le immagini
prima e dopo. Chi unisce è il coordinatore. Se il coordinatore manca, chiunque
abbia il permesso di scrittura unisce con queste tre condizioni: CI verde,
immagini guardate da qualcun altro, nessuna fonte vietata.

**Scontri** in `correzioni.json` e negli altri JSON:
`python3 scripts/unisci_json.py <file> <base> <nostro> <loro>`. Negli altri file
di solito si tengono tutte e due le parti; `Surface::ALL` vuole il conto giusto.

**Attenzione ai flussi dei dati**: toccando `scripts/istantanea_*.py` o le
richieste in `data/regione/` in un ramo, GitHub riscarica i dati e fa un commit.
Se non lo volevi, riporta quei file com'erano su `main`.

## 7. Continuare con un modello

Si apre una sessione (Claude Code o simile) con questa repo e si incolla:

```text
Lavori alla repo Rimini3D: la mappa 3D del centro di Rimini, a misura.
Leggi nell'ordine CLAUDE.md, docs/MANUALE.md, docs/PIANO.md, docs/RIPRESA.md,
poi la issue #NN e la scheda della sua zona in docs/schede/.
Lavora solo a quella issue, seguendo il giro del §2 del manuale.
Le fotografie sono in <cartella>: si guardano e si misurano, non entrano nella
repo. Niente Google, Apple, Bing, Mapillary.
Prima di dire «fatto»: immagini guardate davvero, controlli del §5 passati,
scheda e RIPRESA.md aggiornati, pull request aperta.
Parla in italiano, a piccoli passi, con chi ti ha dato il lavoro.
```

Che cosa si è imparato lavorando così:

- **Una zona per sessione**, consegnata a pezzi piccoli. Due sessioni insieme
  vanno bene se le zone sono diverse; di più si pestano i piedi sulla stessa
  macchina (ogni compilazione occupa tutto per minuti).
- **Il diario.** Chi lavora scrive a ogni passo che cosa ha misurato e che cosa
  resta, nella issue, e aggiorna `docs/schede/da-fare/`. Le sessioni si interrompono:
  ciò che non è scritto si rifà da capo.
- **Commit e push spesso** sul proprio ramo, anche a metà, dicendolo nel
  messaggio.
- **Guardare prima di dire che va bene.** Un controllo verde non vede un portico
  murato, una faccia brutta o un marciapiede con le onde.
- **Meno ripeti, meglio viene.** Un elemento unico si disegna da solo.

## 8. Che cosa non è nella repo

| Che cosa | Dove sta |
|---|---|
| le fotografie | dall'autore (§3) |
| le richieste private dell'autore su singole case | si chiedono a lui |
| la storia di com'era prima di questa repo | laboratorio privato dell'autore; il risultato è tutto qui, le decisioni negli ADR (`docs/adr/`) |
| il gioco (armi, veicoli, regole) | un'altra repo (ADR 0012) |
