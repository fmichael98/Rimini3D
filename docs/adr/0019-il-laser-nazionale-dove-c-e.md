# 0019 — Il laser nazionale dove c'è, e il 2008 a 2 m rimesso a zero

**Stato**: accettata.

## Contesto

In centro le altezze venivano dal modello delle superfici del 2008 a 2 m:
sfocato (ADR 0015) e, si è scoperto adesso, **messo a zero male**. Era stato
tarato sui tetti del laser del 2019, che coprono solo il 6% dell'area, verso
mare. Il 30 dicembre 2026 è stato scaricato a mano il laser nazionale del
Ministero dell'Ambiente (PST-A, voli febbraio-giugno 2008, CC BY 4.0): un metro
di passo, primo e ultimo ritorno e suolo dello stesso volo, sul 55% della
griglia. Contro di lui la città era troppo alta di 1,6 m (mediana).

## Decisione

- **Un file solo, ogni cella col suo rilievo.** Il laser nazionale entra in
  `data/regione/altezze.json.gz` (`scripts/laser_nazionale.py`) al posto del
  modello a 2 m, dove c'è. Il laser della costa del 2019 resta: i due non si
  toccano. Il gioco non cambia formato, e sa già che una cella fine si legge
  dritta e una sfocata attraverso la sua sfocatura.
- **Il ritorno si sceglie cella per cella.** Sopra un edificio il primo, ma non
  più alto degli ultimi che ha attorno: via i rami e le gru (ce n'era una sul
  Corso) senza perdere l'orlo delle gronde. Altrove il primo, chiome comprese.
- **Il rilievo si sposta sulla mappa**, non il contrario: 25 cm a ovest e un
  metro a sud. È la mappa a stare più a sud del vero, ma tutto il resto del
  gioco è disegnato su di lei.
- **Il modello a 2 m che resta si abbassa di 1,30 m**: di tanto sta sopra il
  laser, sui tetti che hanno in comune (210 mila celle lontane dai muri). Due
  prove che vale anche dove il laser non arriva: lì in mezzo alle strade il
  modello vede 1,7 m di niente, e nove edifici misurati a mano su fotografie
  stavano 1,0 m sotto di lui, adesso 0,2 sopra.
- **Il taglio degli isolati ha due lenti** (`volumes.rs`, `Lens`). Con la lente
  larga del 2 m il laser diceva poco di più; con quella stretta (bordo di 1 m,
  corpi da 3 m, gradini da 90 cm) si vedono i corpi bassi e i cortili dentro
  gli isolati.
- **I coppi nella foto vincono su «è piano»**: i lati di una casa stretta
  salgono così poco che un rilievo li prende per una terrazza.
- **Un campanile non è la cima del suo isolato**: una torre disegnata accanto
  alla mappa toglie le sue quote a chi le sta attorno.
- **Anche le case descritte dentro gli isolati** prendono il tetto misurato, se
  nessuno ne ha scritto gronda o forma.
- **Un colmo che la luce smentisce non si crede.** Nella foto del 2023-24 la
  falda verso il sole è la più chiara: torna 9 volte su 10; dove dice il
  contrario con chiarezza, il tetto resta alle regole.

## Conseguenze

Contro il laser, sulla parte coperta (corpo per corpo, letto dritto):

| | prima | dopo |
| --- | --- | --- |
| scarto mediano | 1,73 m | 0,50 m |
| col segno | +1,59 m | +0,02 m |
| corpi oltre 2 m | 717 su 2.076 | 185 su 2.912 |
| superficie di tetto che sbaglia di più di 2 m | 29,7% | 9,8% |
| tetti con forma, colmo e pendenza misurati | 34 | 1.237 |

- Gli edifici passano da 3.586 a circa 4.500; i loro triangoli **calano** del
  5%, perché la città è più bassa. Con 1.200 alberi in più il totale va da
  5,00 a 4,90 milioni.
- Ciò che è misurato a mano non si muove. Dove il laser lo smentisce è scritto
  in `docs/DATI.md`: decide l'autore.
- Il rilievo è del 2008. Un edificio più nuovo prende la gronda del vicino più
  basso, o la stima scritta in `correzioni.json`.
- I grezzi (72 MB) non stanno nella repo, e un'istantanea nuova della Regione
  riscrive le altezze senza il laser: `laser_nazionale.py --da` rimette le sue
  celle dall'ultima versione buona.

## Alternative scartate

- **Un file a parte per il laser**, letto dal gioco sopra l'altro: tre mega in
  più, e due posti dove cercare la stessa cosa.
- **Lasciare il 2 m com'era**: la città avrebbe avuto uno scalino di 1,3 m
  lungo una linea che passa sotto piazza Tre Martiri.
