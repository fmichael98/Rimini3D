# A che punto siamo, e da dove si riprende

Aggiornato al **31 dicembre 2026**. Chi finisce o lascia un lavoro aggiorna la
sua riga nella stessa pull request. Le misure sono in [`schede/`](schede/), ciò che
resta voce per voce (dettagli visti, insegne lette, cose da verificare) in
[`schede/da-fare/`](schede/da-fare/LEGGIMI.md).

I rami `lavoro/…` sono **lavori a metà**: contengono codice e dati veri, non
ancora provati per intero. Si riparte da lì, non da capo: `git switch
lavoro/porta-galliana`, si unisce `main`, si fanno passare i controlli.

## L'ordine

| | Zona | A che punto è | Che cosa resta | Issue |
|---|---|---|---|---|
| 1 | **Duomo** | chiesa e campanile dentro, con sagrato ribassato, gradini e paracarri | lato sinistro dietro la cancellata; Palazzo Massani di fronte ([**già misurato**](schede/da-fare/duomo-palazzi.md)); gli altri palazzi; via IV Novembre e via Alberti; interno | [#1](https://github.com/fmichael98/Rimini3D/issues/1) |
| 2 | **Borgo e viale Tiberio** | Borgo casa per casa; del viale: palazzo tondo e due case d'angolo | tutte le altre case dei due lati ([tabella metro per metro](schede/da-fare/viale-tiberio.md)), pini, giardino, strada e arredi | [#6](https://github.com/fmichael98/Rimini3D/issues/6) |
| 3 | **Porta Galliana** | quasi finita nel ramo `lavoro/porta-galliana` | alleggerire (184 mila triangoli, il tetto è 120), un muro attraversabile da chiudere, controlli; [dettagli](schede/da-fare/porta-galliana.md) | [#4](https://github.com/fmichael98/Rimini3D/issues/4) |
| 4 | **Piazza Mazzini, San Gaudenzo, via Garibaldi** | chiesa e otto case scritte nel ramo `lavoro/piazza-mazzini`, mai viste in immagine | provare, guardare, strada e segnaletica, slargo della porta | [#5](https://github.com/fmichael98/Rimini3D/issues/5) |
| 5 | **Insegne** | linguaggio, disegno lettera per lettera e prime insegne nel ramo `lavoro/insegne` | provare; poi riempire dalle [insegne già lette](schede/da-fare/insegne.md) | [#7](https://github.com/fmichael98/Rimini3D/issues/7) |
| 6 | **Attorno all'Arco** | l'Arco e il suo suolo dentro | palazzi coi portici, Poste, largo Giulio Cesare: [misure e dati già scritti](schede/da-fare/arco-palazzi.md), da provare | [#2](https://github.com/fmichael98/Rimini3D/issues/2) |
| 6 | **Ponte dei Mille e viale Matteotti** | teste dei ponti, prati, piazza sull'Acqua dentro | tubo di riparo, ringhiere, case del viale: [inventario](schede/da-fare/ponte-dei-mille.md), nessun codice | [#3](https://github.com/fmichael98/Rimini3D/issues/3) |
| 7 | **Via San Gottardo** | rilievo dall'alto fatto | tutto il resto, casa per casa | [#8](https://github.com/fmichael98/Rimini3D/issues/8) |
| 8 | **Stazione** | fabbricato, pensiline, binari | piazzale, palazzi attorno, San Nicolò; interni e sottopassi vogliono fotografie nuove | [#9](https://github.com/fmichael98/Rimini3D/issues/9), [#20](https://github.com/fmichael98/Rimini3D/issues/20) |
| 9 | **Anfiteatro** | niente | tutto | [#10](https://github.com/fmichael98/Rimini3D/issues/10) |
| 10 | **Castel Sismondo, seconda parte** | castello e piazza Malatesta dentro | elenco in `schede/sismondo-da-fotografare.md` | [#11](https://github.com/fmichael98/Rimini3D/issues/11) |

## Difetti noti

- **Piazza sull'Acqua**: rifatta il 31/12/2026 su fotografie (mattoni, scala,
  gradoni, muro in piano, siepe, assito). Restano: i pannelli informativi sulla
  ringhiera del belvedere, le panche con lo schienale lassù, il recinto di
  legno attorno alle pietre romane nel prato.
- **Arco d'Augusto**: le superfici di marmo sono ancora troppo lisce da vicino;
  fianchi, cima e intradosso sono stime.
- **Ponte di Tiberio**: gli speroni in rovina sono nella forma giusta ma più
  stretti che nelle fotografie.
- **Ombre**: da vicino la penombra mostra righe a pettine.
- Le 31 fessure del controllo degli appoggi ([#13](https://github.com/fmichael98/Rimini3D/issues/13)).

## Capacità cominciate

- **Oggetti che un gioco può spostare o rompere** (panchine, vasi, cestini,
  paletti, cespugli). Fatto: `worldgen/src/loose.rs` li disegna staccati dal
  resto (`build_apart`), ognuno col suo tipo, il suo piede e la sua mesh. Manca:
  metterli nel pacchetto come nodi a sé (`oggetto0123_<tipo>`, posto nel
  `translation`), un elenco `oggetti.json` (nome, tipo, posto, misure, massa
  stimata, fisso o libero, quali ostacoli di `camminabile.json` sono suoi, così
  il gioco li toglie quando l'oggetto si muove), il contratto in `PACCHETTO.md`.
- **La pagina a zone** ([#24](https://github.com/fmichael98/Rimini3D/issues/24),
  ADR 0026 prenotato): niente codice ancora.

## Fotografie che mancano

Ogni zona ha il suo elenco: `schede/*-da-fotografare.md`. Per gli interni della
stazione: atrio dai quattro angoli e soffitto, una piastrella del pavimento con
un metro accanto, biglietteria, scale, sottopasso vecchio e nuovo, rampa fra i
due, vetrata, ascensori e scale dei marciapiedi, padiglione su piazzale Carso.
