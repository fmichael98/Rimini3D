# Testa del ponte di Tiberio, lato Corso d'Augusto: strada lungo il fiume e via dei Cavalieri

Scheda di confronto preparata dall'orchestratore il 29/12/2026 (ore 20:15 UTC) per l'agente della zona ponte.

## Fonte
Quattro riprese stradali mandate dall'autore, in `(file di lavoro)` (leggi il LEGGIMI
lì accanto): **anthony12 su KartaView, CC BY-SA 4.0** (autore detto dall'autore; link della ripresa da aggiungere).
Sono riprese larghe e cucite: le proporzioni ai bordi sono deformate, quindi le MISURE qui sotto sono stime finché
non si raddrizza l'immagine con un riferimento. Nel gioco entrano numeri e forme: niente insegne, cartelli con
scritte, graffiti, persone, targhe.

Confronto col modello: catture mie dal ritaglio `-300 311 150` del ramo `insieme` 58aa4bc
(`(file di lavoro)`; viste "8,-6,35,3,1.7", "-2.6,9.7,118,4,1.7", "30,25,45,2,1.7").

## Che cosa si vede (immagine per immagine)

### 1 — dalla testa del Corso, guardando la strada che scende lungo il fiume
- **Casa d'angolo gialla** (quella già fatta a 925eea9): tre piani fuori terra, tetto a padiglione con gronda che
  sporge molto e sottogronda scuro. Sul lato della strada lungo il fiume: quattro assi di finestre al primo piano
  con cimasa sporgente sopra ogni finestra, due sole finestre al secondo; persiane verdi. Marcapiano fra terra e
  primo piano e fra primo e secondo. Al piano terra, sul fianco verso il Corso e sull'angolo, due vetrine di bottega
  con cornice scura e una porta; zoccolo grigio alto circa mezzo metro. Pluviale sullo spigolo.
- **Lastricato della testa del ponte**: lastre grandi di pietra GRIGIA posate in diagonale rispetto all'asse del
  Corso (non il lastricato chiaro e rosato di oggi), con chiusini tondi.
- **Imbocco della strada lungo il fiume**: asfalto, strisce pedonali all'imbocco, due righe bianche di margine,
  una corsia sola (ci sta un'auto e poco più: larghezza fra le righe 3,5-4 m, STIMA sulla larghezza di un'utilitaria).
  Sul lato delle case un marciapiede stretto di cubetti chiari. **Nessun albero all'imbocco.**
- **Lato fiume**: muretto di mattoni alto quanto una seduta (0,9-1,0 m, STIMA: ci sono persone sedute sopra) con
  copertina di pietra chiara; oltre il muretto, più in basso, un camminamento con paletti scuri.
- Case lungo la strada: più basse (due piani), chiare, una dietro l'altra seguendo la curva.

### 2 e 3 — sulla strada lungo il fiume, nei due versi
- Strada in leggera curva, asfalto con righe bianche ai due margini, senza marciapiede dal lato del fiume.
- **Muretto sul fiume**: mattoni a vista, spesso (0,45-0,6 m, STIMA), copertina di lastre di pietra chiara larga
  quanto il muro; segue la curva. Oltre, più in basso di circa un piano, **camminamento lungo l'acqua con ringhiera
  di ferro scura** a montanti e due correnti. Lampioni a stelo con testa a fungo dalla parte del muretto.
- **Lato case**: casa di mattoni dipinti di BIANCO a due piani, finestre con davanzale grigio e tapparelle chiare,
  spigolo a mattoni sfalsati («a dente»); poi un **muro di cinta di mattoni** alto più di una persona (2,5-3 m,
  STIMA) fra una casa e l'altra; poi case chiare a due piani con inferriate alle finestre del piano terra e
  cimase sopra le finestre.
- Sponda opposta: muri di mattoni alti sull'acqua (le vecchie mura), senza case a filo.

### 4 — all'imbocco di via dei Cavalieri
- **Casa rosso mattone** a due piani all'angolo, tetto a padiglione con gronda sporgente e sottogronda chiaro,
  persiane brune, finestre piccole al piano terra, pluviale sullo spigolo.
- Strada d'asfalto con righe bianche di margine; a destra uno **slargo rialzato di un gradino, lastricato a pietre
  squadrate scure** (non asfalto), con cordolo, un **grande pino domestico** e un muretto di mattoni.
- In fondo allo slargo: un **muro di cemento chiaro a triangolo** (la spalla di una rampa o scala che scende al
  camminamento sull'acqua) e parapetti di acciaio bruno. Più avanti un ponte pedonale sul fiume.

## Che cosa non torna nel modello di oggi (da correggere, in ordine)
1. **Due alberi piantati all'imbocco della strada lungo il fiume, sulle strisce**: nelle riprese lì non c'è
   nessun albero. (Vengono dalle chiome viste dall'alto: sono probabilmente i pini dello slargo di via dei
   Cavalieri o cime false.) Da togliere o spostare: `data/osm/alberi-visti.json`.
2. **Lastricato della testa del ponte**: nel modello è chiaro e rosato a corsi dritti; dal vero è di lastre
   grigie posate in diagonale. (È lavoro di chi fa le pavimentazioni: `pavimentazioni.json`.)
3. **Casa bianca di fronte alla casa gialla** (a destra nella vista "-2.6,9.7,118,4,1.7"): nel modello ha due
   grandi aperture chiare da rimessa al piano terra; va confrontata con la casa d'angolo vera (immagine 1, a
   destra), che ha vetrine di bottega con cornice scura e zoccolo.
4. **Muretto sul fiume con copertina di pietra e camminamento basso con ringhiera**: nel modello la riva è un
   muro unico a filo dell'acqua, senza parapetto alla quota della strada. Serve poter dire, tratto per tratto,
   materia e coronamento di una riva (richiesta già scritta dall'agente zona-ponte per chi fa il suolo).
5. **Case lungo la strada**: oggi sono le case «dal catasto» con finestre generiche; dalle riprese si possono
   descrivere a mano la casa bianca di mattoni dipinti, il muro di cinta, le case chiare a due piani.
6. **Slargo di via dei Cavalieri**: lastricato rialzato, pino, muretto, spalla di cemento della discesa al
   camminamento: nel modello non c'è niente di tutto questo.
7. Casa rossa all'angolo di via dei Cavalieri: da descrivere (colore, gronda, persiane).

## Da fare per trasformare le stime in misure
Raddrizzare le immagini 1 e 3 con un riferimento: la larghezza della casa d'angolo sulla mappa e sull'ortofoto
della Regione a 20 cm; la larghezza della strada sull'ortofoto. Da lì: altezza del muretto, quota del camminamento,
gronde delle case.
