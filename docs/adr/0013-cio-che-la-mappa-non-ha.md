# 0013 — Ciò che la mappa non ha, scritto accanto

**Stato**: accettata.

## Contesto

`correzioni.json` aggiunge parole a un elemento della mappa. Non può dire due
cose che si vedono sulle fotografie e sul catasto:

- un elemento che su OpenStreetMap **non c'è**: il muretto con la copertina di
  pietra lungo il fiume, la ringhiera dell'assito, un muro di cinta, una casa
  intera (fra due isolati di via Bastioni Settentrionali la mappa lascia un
  vuoto dove catasto e ortofoto mostrano una casa);
- una linea che la mappa disegna **nel posto sbagliato** (la stessa via corre
  da uno a due metri più in là, dentro il muretto).

E una casa dentro un isolato (ADR 0010) poteva contare le sue finestre, ma non
dire che al piano terra c'è una vetrina e sopra no.

## Decisione

- Gli elementi che mancano si scrivono nello **stesso file**, con chiave
  `nuovo/<nome nostro>`, le parole di OpenStreetMap e i loro punti (`punti`:
  latitudine e longitudine). `rimini-osm::added` li mette fra gli elementi
  della mappa prima di convertirli: da lì in poi non sono diversi dagli altri
  (una casa nuova può avere le sue `case`). Il loro numero viene dal nome,
  sempre lo stesso, più alto di ogni numero della mappa.
- `punti` sotto un `way/…` che c'è già **ne sostituisce la linea**; un punto
  rimasto dov'era conserva il suo nodo, così incroci e attraversamenti tengono.
- Di che cosa è fatto un muro o una ringhiera (`BarrierMake`: spessore,
  materia, copertina, montanti, altezza all'altro capo) si dice con i tag;
  senza, si disegna come prima.
- I muri di una casa si descrivono **apertura per apertura** (`muri`,
  `SeenWalls`): su un muro descritto niente è a sorte, e un muro che nessuno ha
  visto resta liscio.
- Ogni voce `nuovo/…` dice nella nota la fonte e «DA DISEGNARE SU
  OPENSTREETMAP»: è un prestito, non un'altra mappa.

## Alternative scartate

- *Aspettare che qualcuno li disegni su OpenStreetMap*: resta la strada
  giusta e il lavoro da fare, ma l'istantanea cambierebbe solo dopo.
- *Un secondo file di mappa* da incorporare nel programma, nel ritaglio e
  negli strumenti: un posto in più per la stessa cosa.
- *Spostare le strade nel codice* del suolo: una misura è un dato.

## Conseguenze

- Chi legge la mappa non sa se un muro viene da OpenStreetMap o da noi: lo
  dice il rapporto («disegnati accanto alla mappa»).
- Una voce fuori dal ritaglio non c'è, senza avviso: `rimini-tools check` si fa
  su Rimini intera.
- Se OpenStreetMap acquista l'elemento, la voce va tolta a mano, o ce ne sono
  due.
