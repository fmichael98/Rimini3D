# Rimini — il centro storico, a piedi

Un gioco per PC (mouse e tastiera) in cui si cammina e si vola nel centro
storico di Rimini, ricostruito in 3D dai dati di OpenStreetMap: piazza Cavour,
piazza Tre Martiri, il ponte di Tiberio, l'arco d'Augusto, Castel Sismondo, il
porto canale, le mura.

Questa repo costruisce **solo la mappa**: si gira tutta, nel browser o col
programma, e si esporta per altri giochi (`docs/PACCHETTO.md`).

**Vuoi dare una mano, o portare avanti il lavoro?** Comincia dal
[manuale](docs/MANUALE.md): si riparte da qualunque posto. Poi il
[piano di lavoro](docs/PIANO.md) e
[come si contribuisce](CONTRIBUTING.md). Le cose da fare sono nelle
[issue](https://github.com/fmichael98/Rimini3D/issues): quelle `libera`
aspettano qualcuno, persona o modello.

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
- **Altezze e tetti**: dai rilievi aerei della Regione e dal laser nazionale;
  dove non arrivano, stime (tasto `I` per sapere quali).
- **Facciate**: misurate su fotografie libere per i palazzi dei centri; divise
  casa per casa sul catasto in altre vie; altrove ancora inventate, nello stile
  delle città di Romagna. Quante: la mappa che disegna `scripts/avanzamento.py`.
- **Monumenti**: come sono oggi, danni compresi, con le misure e le stime
  dichiarate in `data/osm/correzioni.json`.

## Per lavorarci

Serve Rust (la versione è in `rust-toolchain.toml`). Su Linux anche le
librerie di Bevy: `libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`.

```sh
cargo run -- --windowed          # il gioco
cargo xtask check --core         # controlli veloci, senza Bevy
cargo xtask check                # tutti i controlli, come la CI
cargo run -p rimini-tools -- map --file data/osm/centro-storico.osm.json.gz   # la pianta in SVG
```

Chi continua il lavoro legga prima `docs/MANUALE.md`, poi `CLAUDE.md`,
`docs/PIANO.md` e `docs/RIPRESA.md` (a che punto è ogni zona).

## Di chi è cosa

- **Il programma** (codice, strumenti, documenti, texture dipinte in codice):
  © fmichael98 e chi ha contribuito, [GNU GPL](LICENSE) versione 3 o successiva.
  Chi lo modifica e lo distribuisce deve renderne pubblico il codice, con la
  stessa licenza.
- **I dati** tengono la licenza delle loro fonti, qui sotto. Le correzioni alla
  mappa (`data/osm/`) seguono OpenStreetMap: ODbL.
- **La città esportata** (i dati della pagina, il glTF) non diventa GPL perché l'ha prodotta il
  programma: vale ciò che chiedono i dati, a cominciare dai crediti.

- Mappa: © OpenStreetMap contributors, licenza ODbL.
- Altezze, terreno, ortofoto: Regione Emilia-Romagna, CC BY 4.0; laser
  nazionale: Ministero dell'Ambiente, CC BY 4.0; catasto: Agenzia delle Entrate,
  CC BY 4.0.
- Materiali fotografici: Poly Haven, CC0.
- Caratteri: Lato e Cardo, SIL Open Font License.

I dettagli, uno per uno, in `docs/CREDITI.md`.
