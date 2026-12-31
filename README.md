# Rimini — il centro storico, a piedi

Un gioco per PC (mouse e tastiera) in cui si cammina e si vola nel centro
storico di Rimini, ricostruito in 3D dai dati di OpenStreetMap: piazza Cavour,
piazza Tre Martiri, il ponte di Tiberio, l'arco d'Augusto, Castel Sismondo, il
porto canale, le mura.

Per ora è **esplorazione**: la mappa c'è e si gira tutta. Sparatutto o gare
verranno dopo, sopra queste fondamenta (vedi `docs/ROADMAP.md`).

## Per giocare

Scarica la cartella del gioco dall'ultima build (su GitHub: *Actions → Release*),
aprila e avvia `Rimini.exe`. Non serve installare niente né essere collegati a
internet: mappa e materiali sono dentro.

| Tasto | Cosa fa |
|---|---|
| `W` `A` `S` `D` | camminare |
| mouse (o frecce) | guardarsi intorno |
| `Maiusc` | correre |
| `Spazio` | saltare; in volo, salire (`Ctrl` o `C` per scendere) |
| `F` | volare / tornare a terra |
| `Tab` | elenco dei luoghi; poi il numero per andarci |
| `T` / `Y` | ora del giorno, mezz'ora indietro / avanti |
| `I` | scheda dell'edificio che hai davanti (con il suo numero su OpenStreetMap) |
| `H` | nascondere le scritte |
| `Esc` | pausa (clic per riprendere, `Q` per uscire) |

Se non parte, accanto al programma trovi `rimini-errore.txt` con il motivo.

Opzioni utili da riga di comando: `--windowed`, `--size 1920x1080`,
`--quality low|medium|high`, `--hours 18.5`, `--painted` (solo texture
dipinte), `--map file.json` (un'altra città: vedi `docs/DATI.md`).
`Rimini.exe --help` le elenca tutte.

## Quanto è fedele

- **Pianta**: edifici, strade, piazze, acqua, mura, filari d'alberi sono quelli
  veri, come li riporta OpenStreetMap alla data dell'istantanea
  (`data/osm/centro-storico.txt`).
- **Altezze**: la mappa le dà per pochissimi edifici; per gli altri sono stime
  (tasto `I` per sapere quali). Come migliorarle: `docs/DATI.md`.
- **Facciate**: inventate, nello stile delle città di Romagna. Dove la mappa
  disegna un isolato intero come un solo edificio, il fronte è diviso in case.
- **Monumenti**: al loro posto e del materiale giusto dove lo sappiamo
  (`data/osm/correzioni.json`); le forme sono ancora generiche.

## Per lavorarci

Serve Rust (la versione è in `rust-toolchain.toml`). Su Linux anche le
librerie di Bevy: `libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`.

```sh
cargo run -- --windowed          # il gioco
cargo xtask check --core         # controlli veloci, senza Bevy
cargo xtask check                # tutti i controlli, come la CI
cargo run -p rimini-tools -- map --file data/osm/centro-storico.osm.json.gz   # la pianta in SVG
```

Chi continua il lavoro (persona o modello) legga prima `CLAUDE.md`, poi
`docs/ARCHITECTURE.md` e `docs/ROADMAP.md`.

## Di chi è cosa

- Mappa: © OpenStreetMap contributors, licenza ODbL.
- Materiali fotografici: Poly Haven, CC0.
- Caratteri: Lato e Cardo, SIL Open Font License.

I dettagli, uno per uno, in `docs/CREDITI.md`.
