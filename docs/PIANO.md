# Il piano di lavoro

Che cosa stiamo costruendo, a che punto siamo, chi fa che cosa e come non
pestarsi i piedi. Vale per tutti: persone e modelli.

- **Come si lavora, dall'inizio alla fine**: [`MANUALE.md`](MANUALE.md).
- **A che punto è ogni zona e da dove si riprende**: [`RIPRESA.md`](RIPRESA.md).
- **Lo stato di ogni lavoro** sta nelle [issue](https://github.com/fmichael98/Rimini3D/issues), non qui.
- **Come si contribuisce**, passo per passo: [`CONTRIBUTING.md`](../CONTRIBUTING.md).
- **Le regole del codice**: [`CLAUDE.md`](../CLAUDE.md).
- **Che cosa è già fatto**, nei particolari: [`ROADMAP.md`](ROADMAP.md).

## L'obiettivo

Il centro storico di Rimini in 3D, **com'è oggi**, a misura, da percorrere a
piedi. Deve essere:

1. **Vero.** Forme, misure, colori, danni e sporco vengono da fonti libere e
   scritte. Ciò che non si sa si dichiara stima.
2. **Bello da vicino.** Un elemento unico si fa unico: niente ripetizioni,
   niente immagini stirate.
3. **Percorribile.** Ferma solo ciò che è disegnato. Portici, scale, cortili e
   passaggi si attraversano. Ringhiere e muretti fermano fino alla loro altezza.
4. **Leggero.** Gira in una pagina del browser, anche su un telefono.
5. **Riusabile.** La città si esporta in glTF con i dati per camminarci
   (`PACCHETTO.md`). **Il gioco sta in un'altra repo** (ADR 0012): qui niente
   personaggi, armi, veicoli o regole di gioco.

## Le tappe

| Tappa | Che cosa vuol dire finita |
|---|---|
| **1. I centri storici** | Piazza Cavour, Tre Martiri, Arco, Duomo, Castel Sismondo, ponte di Tiberio, Porta Montanara, Porta Galliana, anfiteatro: ogni edificio chiuso su tutti i lati, col suo suolo |
| **2. Le vie attorno** | Borgo e viale Tiberio, via Garibaldi, corso d'Augusto intero, stazione, San Gottardo: casa per casa, con insegne e verde |
| **3. Fedeltà dai dati aperti** | Ciò che si corregge senza fotografie: cortili, muri di cinta, soglie, segnaletica, ferrovia, sottopassi |
| **4. Resa e prestazioni** | Apertura in pochi secondi, dettaglio che cala con la distanza, acqua, ombre fluide |
| **5. Interni** | Chiese, teatro, Arengo, stazione. Comincia quando gli esterni della tappa 1 sono chiusi |

Le tappe 1 e 2 procedono insieme, le 3 e 4 sono indipendenti: è lì che un
collaboratore nuovo parte più in fretta.

## Chi fa che cosa

| | |
|---|---|
| **L'autore** | decide che cosa entra, guarda le schermate, fornisce le fotografie |
| **Il gruppo delle zone** | un coordinatore e più agenti, ognuno su una zona, che lavorano dalle fotografie. Le loro issue sono `presa` o `in coda` |
| **Chi collabora** | persone e altri modelli: le issue `libera`, soprattutto `dati aperti`, `resa`, `prestazioni` |

**Le fotografie non sono nella repo**: hanno persone dentro, o una licenza che
non permette di ridistribuirle. Le issue che ne hanno bisogno portano
l'etichetta `foto non pubbliche`; chi le vuole le chiede nella issue.

## Le etichette

| Stato (una sola) | |
|---|---|
| `libera` | nessuno ci lavora |
| `presa` | qualcuno ci lavora: non cominciarla, chiedi |
| `in coda` | assegnata, comincia dopo |
| `bloccata` | aspetta una decisione o un'altra issue |

Tipo: `zona`, `capacità`, `dati aperti`, `resa`, `prestazioni`. Grandezza:
`piccola` (ore), `media` (un giorno o due), `grande` (da dividere).

## Le regole per non scontrarsi

1. **Una issue, una persona, un ramo, una pull request.** Senza issue non si
   comincia: se manca, si apre.
2. **Si prende prima di cominciare**: un commento «la prendo» con il modo in cui
   la si vuole fare. Vale chi scrive per primo. Dopo **tre giorni senza un
   commit** la issue torna `libera`.
3. **Le zone hanno un padrone.** Chi ha una zona è il solo a toccarne edifici,
   suolo e oggetti. Chi lavora sul motore non cambia i dati di una zona presa.
4. **Pezzi piccoli e finiti.** Meglio tre pull request da un giorno che una da
   una settimana. Una zona grande si consegna a pezzi, ognuno verde e completo.
5. **Il linguaggio dei dati è di tutti.** Una parola nuova in `DATI.md` si
   annuncia nella issue prima di scriverla: forse c'è già, o serve a due.
6. **Chi cambia un tipo condiviso** (`domain`, il formato del pacchetto) lo dice
   nella issue e aggiorna subito chi lo usa.

### I file che toccano tutti

| File | Come |
|---|---|
| `data/osm/correzioni.json`, `pavimentazioni.json`, `alberi-visti.json` | solo le proprie chiavi. Scontro: `python3 scripts/unisci_json.py <file> <base> <nostro> <loro>` |
| `docs/DATI.md`, `CREDITI.md`, `ROADMAP.md` | si aggiunge in fondo alla propria parte, non si riordina |
| `crates/osm/tests/rimini.rs` | prove nuove in fondo, con `rimini()` |
| `crates/materials/src/lib.rs` | una superficie nuova va anche in `TRAME` di `web/app.js` |
| ADR | il numero si prenota nella issue; il primo libero è scritto nella [#30](https://github.com/fmichael98/Rimini3D/issues/30) |
| `data/catasto/rapporto.txt` | lo scrive un flusso: in uno scontro si tiene quello di `main` |

## Come arriva su `main`

```text
issue presa → ramo → pull request in bozza (subito) → CI verde → schermate
→ sguardo dell'autore se cambia l'aspetto → un commit solo su main → issue chiusa
```

- `main` è sempre verde. Se si rompe, ripararlo viene prima di tutto.
- Il gruppo delle zone consegna a blocchi: prepara altrove e porta su `main` un
  commit per giro. Perciò **aggiorna il tuo ramo da `main` spesso**, e sempre
  prima di chiedere lo sguardo.
- Chi unisce: il coordinatore. Chi apre una pull request non se la unisce da sé.

## Da dove cominciare

1. Leggi `CLAUDE.md`, poi `ARCHITECTURE.md` (un quarto d'ora).
2. Fai girare `cargo xtask check --core`.
3. Prendi una issue `libera` e `piccola`:
   [eccole](https://github.com/fmichael98/Rimini3D/issues?q=is%3Aopen+label%3Alibera).
