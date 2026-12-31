# Rimini (repo `Rimini3D`) — istruzioni per chi ci lavora

Il centro storico di Rimini da esplorare a piedi, in Rust: nucleo puro e
deterministico, mappa letta da OpenStreetMap, Bevy 0.20 solo come adattatore
di presentazione. **Se è la prima volta, comincia da `docs/MANUALE.md`** (come
si lavora) e `docs/RIPRESA.md` (a che punto è ogni zona). Prima di toccare il
codice leggi `docs/ARCHITECTURE.md`; il piano, le tappe e chi fa che cosa sono
in `docs/PIANO.md`; il lavoro da fare è nelle issue di GitHub (`docs/ROADMAP.md`
è la memoria di ciò che è fatto).

## Comandi

```sh
cargo xtask check --core   # formato + clippy + test + architettura, senza Bevy (un minuto)
cargo xtask check          # tutto, come la CI (minuti: compila Bevy)
cargo run -- --windowed    # il gioco (serve una scheda video)
cargo run -p rimini-tools -- stats|map|places|check|textures   # contare, disegnare la pianta, elencare i luoghi
```

Prima di ogni commit: `cargo fmt --all` e `cargo xtask check --core`; se hai
toccato `crates/client` o `src/`, anche `cargo xtask check`.

## Regole che non si discutono

1. **Le dipendenze puntano verso l'interno.** `domain` ← `app` ← adattatori
   (`osm`, `scans`, `client`); `worldgen` e `materials` sono puri come il
   nucleo. La tabella in `xtask/src/main.rs` elenca cosa può usare ogni crate
   e `cargo xtask arch` la fa rispettare. Non aggiungere dipendenze per far
   compilare qualcosa: se serve davvero, è una decisione da scrivere in
   `docs/adr/`.
2. **Niente Bevy, file, rete o orologi in `domain`, `app`, `worldgen`,
   `materials`.** Ciò che arriva da fuori passa da una porta
   (`rimini-app::ports`) o da un parametro del client (`Painter`).
3. **Stati non validi non rappresentabili.** Dati grezzi → costruttore che
   restituisce `Result` → tipo con campi privati (`Polygon`, `Building`,
   `Street`, `City`…). `enum` con dati invece di `bool` + `Option`. Guarda la
   tabella in `ARCHITECTURE.md` e continua così.
4. **Niente `unwrap`, `expect`, `panic!`, `todo!` fuori dai test** (clippy li
   rifiuta). Gli errori sono valori con `thiserror`. I dati cattivi di una
   mappa non fermano mai l'importazione: si scartano e si dicono nel rapporto.
5. **Determinismo.** In `domain` niente `f32::sin` e simili: usa
   `rimini_domain::math`. Niente casualità senza seme: `DetRng`, seminato
   dall'id dell'elemento. Il tempo è il numero di passi (`TICK_RATE`), mai
   l'orologio. La stessa mappa dà sempre la stessa città, persiana per
   persiana: c'è un test che lo controlla.
6. **Ogni regola ha il suo test**, accanto al codice. Se correggi un difetto,
   prima scrivi il test che lo mostra.
7. **La vista non decide.** In `rimini-client` niente regole: si legge
   `Session`, si inviano `GameCommand`. Solo `flow.rs` modifica `Session`.
8. **Una cosa, un posto.** Testi per il giocatore in `client/src/text.rs`;
   colori dell'interfaccia e materiali in `look.rs`; misure del camminare in
   `domain/src/walk.rs`; che cosa significano i tag di OpenStreetMap in
   `osm/src/convert.rs`; ciò che la mappa non dice in
   `data/osm/correzioni.json`; ciò che è disegnato nei lastricati (fasce,
   anelli, soli) in `data/osm/pavimentazioni.json`.
9. **Solo dati e materiali liberi, con la fonte scritta.** Mappa da
   OpenStreetMap (ODbL), texture CC0 o fatte da noi. Niente di Google Maps o
   Street View, niente foto prese in giro senza licenza chiara. I **nomi dei
   negozi e le insegne** sì, scritti coi nostri caratteri (`data/osm/insegne.json`,
   ADR 0031); mai marchi disegnati, caratteri di un'azienda, nomi di persone,
   telefoni, indirizzi web, targhe d'auto (vedi `docs/adr/0002-dati-aperti.md` e
   `docs/CREDITI.md`).
10. **Non spegnere i controlli.** Niente `#[allow]`; `#[expect(…, reason =
    "…")]` solo con un motivo vero. Niente test cancellati o indeboliti.

## Come si lavora

- Una issue = un ramo = una pull request piccola (`CONTRIBUTING.md`). La issue
  si prende con un commento prima di cominciare; le zone `presa` non si toccano.
  Quando la CI è verde il coordinatore unisce su `main`; si aggiorna
  `docs/ROADMAP.md` con ciò che è fatto e ciò che resta.
- Codice, identificatori e commenti in **inglese**; documenti in `docs/` e
  testi di gioco in **italiano**.
- I commenti spiegano il *perché*. Ogni elemento pubblico ha la sua riga di
  documentazione.
- Con l'autore si parla in italiano, a piccoli passi, senza giri di parole.
  Se una decisione non è un sì/no, proponigli le risposte tra cui scegliere.
  Le modifiche all'aspetto gliele si fa vedere (schermate) prima di unirle.

## Trappole note

- **Bevy cambia API a ogni versione**: non fidarti della memoria. Gli esempi
  della versione in uso sono in
  `~/.cargo/registry/src/*/bevy-0.20.1/examples/`: leggili prima di scrivere.
- **Toolchain fissata** (`rust-toolchain.toml`). Dove non si può scaricare
  (alcune sessioni cloud): `rustup override set stable` nella cartella.
- **Senza scheda video** il gioco gira solo con rendering software: usa le
  catture (`docs/STRUMENTI.md`) e guarda le immagini prima di dire che una
  modifica grafica funziona. Una istanza alla volta: Rimini intera occupa
  qualche gigabyte.
- **`cargo fmt` spezza le righe** (larghezza 100): per le modifiche
  automatiche usa ancore corte o espressioni che tollerano gli a capo.
- **Le ricerche sulla città devono passare dalla griglia** (`City` ne ha tre:
  edifici, ostacoli, strade). Una scansione di tutti gli edifici dentro un
  ciclo sui muri costa mezzo minuto a ogni avvio: è già successo.
- **I triangoli si contano**: `cargo run -p rimini-tools -- stats --file
  data/osm/centro-storico.osm.json.gz` dice quanti sono e di che materiale.
  Rimini intera sta intorno ai 4 milioni; se una modifica li raddoppia, si
  vede lì prima che sul PC di chi gioca.
- **Per guardare un posto solo** non serve Rimini intera (minuti, senza
  scheda video): `scripts/ritaglio.py` ne taglia un pezzo che nel browser
  compare in due secondi (`docs/STRUMENTI.md` §6). La pagina va aperta con
  `?prova`, o i comandi per le catture non ci sono.
- **Il risultato di una texture si giudica in scena**, non nel file: tinte,
  luce e distanza cambiano tutto.
- Un bundle Bevy non può contenere due volte lo stesso componente: va in
  panico all'avvio, non in compilazione. Dopo ogni modifica all'interfaccia
  avvia almeno una cattura.
- **I servizi della Regione chiudono la porta** a chi prende troppo in una
  volta (circa 70 MB o due minuti): poche richieste, un prodotto per lavoro, e
  un flusso che si rompe a metà non salva niente. Disegnano celle quadrate
  *in gradi*: leggi `docs/DATI.md` prima di toccare `istantanea_regione.py`.
- **Il suolo è una pelle sola** (`worldgen/src/ground.rs`): chi arriva prima
  prende il posto, gli altri si ritagliano intorno. Un pezzo nuovo va messo
  nell'ordine giusto e archiviato nella griglia (`Taken`), o la generazione
  torna a costare mezzo minuto.
- **Niente sta a quota zero** (ADR 0008): ciò che è steso passa da `lay` e
  viene tagliato sul reticolo del terreno; ciò che sta in piedi si costruisce
  in piano e si alza con `Chunk::lift_since`; un muro lungo va spezzato con
  `relief::along`. Una quota scritta a mano (`to_world(p, 0.0)`) su Rimini
  finisce sotto terra o a mezz'aria: prova sempre anche sul borgo in collina
  (`fixtures::hilly_district_parts`).
- **Dati esterni**: OpenStreetMap e Poly Haven si scaricano solo con i flussi
  `Dati OSM` e `Texture` di GitHub (o con gli script, da un PC collegato). Le
  sessioni cloud non raggiungono quei siti e non devono provarci per altre
  vie.

## Fatto vuol dire

Compila, `cargo xtask check` passa, il comportamento nuovo ha un test (o una
cattura, se è grafica), la documentazione toccata è aggiornata, la roadmap è
spuntata.
