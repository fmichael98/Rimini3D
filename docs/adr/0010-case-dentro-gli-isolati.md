# 0010 — Case descritte una per una dentro un isolato

**Stato**: accettata.

## Contesto

In centro un elemento della mappa è quasi sempre un isolato intero o una
schiera, e una riga di `correzioni.json` vale per tutto l'elemento. Le
fotografie libere, invece, mostrano una casa per volta: «questa è gialla, ha
tre piani e le persiane verdi, quella accanto no». Finché non c'era un posto
dove scriverlo, sul corso d'Augusto si potevano descrivere solo i palazzi che
la mappa disegna da soli; le schede di lavoro tenevano il resto da parte.

## Decisione

- Le case si scrivono in `correzioni.json`, **sotto l'elemento** di cui fanno
  parte, in un elenco `case` (un posto solo per ciò che la mappa non dice).
  Ogni casa: i due capi del suo fronte sul muro di strada (`da`, `a`:
  latitudine e longitudine), quanto è profonda se è stato misurato, e ciò che
  se ne è visto, con le parole della mappa dove ci sono e con poche nostre
  dove non ci sono (`gronda`, `finestre`, `portone`, `botteghe`,
  `persiane`). L'elenco completo è in `docs/DATI.md`.
- Nel nucleo una casa è un `Lot` (`domain/src/lot.rs`): si costruisce solo
  se i capi stanno sul muro dell'isolato, il fronte è largo abbastanza e non
  gira l'angolo, le finestre contate ci stanno. `lot::fitted` mette insieme
  le case di un isolato: la prima scritta tiene il suo muro, una che si
  sovrappone è rifiutata; le strisce di muro troppo strette per un'altra
  casa vanno a quella accanto.
- L'isolato si taglia **all'importazione** (`osm/src/houses.rs`, con
  `i_overlay` come i corpi dell'ADR 0006): ogni casa prende il terreno dietro
  il suo fronte e diventa un `Building` a sé (id derivato), con l'altezza che
  la Regione ha misurato sopra *quel* terreno, il suo tetto, il suo retro.
  Così vale da sé la regola «un palazzo si chiude tutto», e il resto del
  programma (muri ciechi contro il vicino, tetti, ostacoli, pianta) non
  cambia. Ciò che resta dell'isolato continua a dividersi per altezze come
  prima.
- Il `Building` ricorda il suo `Lot`: il generatore non lo divide più in
  case a sorte, e sul muro del fronte mette le finestre contate e la porta
  dove è stata vista (`worldgen/src/building.rs`).
- Una casa scritta male, o che non entra nel suo isolato, **non ferma
  l'importazione**: è scartata e il rapporto dice quale e perché. Un test sui
  dati veri pretende che a Rimini non ne sia scartata nessuna.

## Alternative scartate

- *Un file a parte* (`case.json`), come per i lastricati: un file in più da
  incorporare nel programma, da ritagliare con `scripts/ritaglio.py` e da
  tenere allineato alle chiavi di `correzioni.json`. I lastricati non hanno
  un elemento della mappa a cui appartenere; le case sì.
- *Dipingere fronti diversi sullo stesso edificio* senza tagliarlo: la casa
  non avrebbe la sua altezza, il suo tetto né il suo retro.
- *Disegnare le case su OpenStreetMap*: è la strada giusta e resta aperta
  (impronte separate vincono su tutto questo), ma chiede un rilievo dei
  confini che dalle fotografie di una facciata non si ricava.

## Conseguenze

- Si può descrivere una casa sola di un isolato e lasciare il resto com'è.
- I confini fra una casa e l'altra sono giusti quanto i due capi scritti (un
  paio di metri, se presi dall'ortofoto); il muro di fondo è una retta
  parallela al fronte.
- Una casa d'angolo va scritta sul suo fronte principale: l'altro lato lo
  ottiene col terreno, ma con finestre a sorte.
- Finestre diverse piano per piano, balconi, cornici e portali di una casa
  non hanno ancora parole: per un palazzo di pregio dentro un isolato c'è la
  facciata misurata (`front:*`), che una casa può avere come un elemento.

## Aggiunta: le case dal catasto

Dove il catasto distingue le proprietà, i fronti non si scrivono a mano:
`scripts/case_dal_catasto.py` li ricava dalle particelle dell'Agenzia delle
Entrate (`data/catasto/`, flusso `Catasto`) e li scrive nello stesso elenco
`case`, segnati con `_catasto`. L'importazione non cambia: una casa dal
catasto è una casa come le altre, senza descrizione. Si è scelto di generare
dati, non di leggere le particelle all'importazione, perché i confini vanno
guardati (cattura) prima di entrare nel gioco e perché così restano
correggibili a mano; quando i riquadri saranno molti converrà spostare la
lettura in `rimini-osm` e tenere in `correzioni.json` solo le descrizioni.
