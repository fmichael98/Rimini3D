# 0001 — Architettura esagonale, un crate per parte

**Stato**: accettata.

## Contesto

Il progetto nasce come mappa da esplorare e diventerà un gioco (sparatutto,
gare). Lo continuerà un modello più economico di quello che l'ha impostato:
le regole devono essere difficili da violare per sbaglio.

## Decisione

- Nucleo puro (`rimini-domain`): la città e le sue regole, senza motore,
  file, rete, orologio.
- Generazione dell'aspetto (`rimini-worldgen`, `rimini-materials`) pura allo
  stesso modo: dalla città ai triangoli e alle texture, sempre uguali.
- Applicazione (`rimini-app`): i casi d'uso e le porte.
- Adattatori in crate separati: `rimini-osm` (mappa), `rimini-scans`
  (fotografie), `rimini-client` (Bevy).
- Le dipendenze permesse sono una tabella in `xtask/src/main.rs`,
  controllata da `cargo xtask arch` nella CI.
- I dati entrano nel nucleo solo da costruttori che li validano: un tipo che
  esiste è un tipo valido.

## Conseguenze

- Il nucleo si prova in un secondo, senza scheda video.
- Cambiare motore, fonte della mappa o delle texture tocca un crate solo.
- Ogni dipendenza nuova è una riga in una tabella: si vede in revisione.
- Costa un po' di cerimonia (porte, tipi, più crate): è il prezzo voluto.
