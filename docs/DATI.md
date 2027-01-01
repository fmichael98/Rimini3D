# I dati della mappa

## Da dove vengono

Da **OpenStreetMap**, attraverso il servizio Overpass. Nella cartella
`data/osm/` ci sono:

| File | Che cos'è |
|---|---|
| `centro-storico.overpassql` | la richiesta: il riquadro e che cosa prendere |
| `centro-storico.osm.json.gz` | l'istantanea (la risposta, compressa); è incorporata nel programma |
| `centro-storico.txt` | data dei dati e conteggi; lo scrive lo script |
| `correzioni.json` | ciò che sappiamo e la mappa non dice ancora |
| `alberi.json` | gli alberi misurati dall'alto: altezza e chioma di quelli della mappa, e quelli che la mappa non ha (vedi «Gli alberi») |
| `sui-tetti.json` | ciò che sta sui tetti (comignoli, canne, lucernari, torrini…), letto sulla foto aerea, e le zone guardate (vedi «Ciò che sta sui tetti») |
| `insegne.json` | insegne dei negozi, targhe delle vie, numeri civici, letti sulle fotografie (vedi «Insegne, targhe e civici») |
| `alberi-visti.json` | ciò che degli alberi è stato visto a occhio o letto in una fonte, luogo per luogo |

In `data/catasto/`: le particelle del catasto per riquadri (vedi «Le case dal
catasto»), dall'Agenzia delle Entrate, CC BY 4.0.

© OpenStreetMap contributors, licenza ODbL: il credito va mostrato ovunque si
mostri la mappa (`docs/CREDITI.md`).

## Aggiornare l'istantanea

Su GitHub: **Actions → Dati OSM → Run workflow**. Scarica, controlla (una
risposta vuota o troncata non entra) e salva nella repo. Da un PC collegato a
internet: `python3 scripts/istantanea_osm.py`. Poi `cargo xtask check`: c'è un
test (`crates/osm/tests/rimini.rs`) che cerca piazza Cavour, il ponte di
Tiberio e gli altri luoghi che chi conosce Rimini si aspetta.

Per un'altra zona o un'altra città basta cambiare il riquadro nella richiesta
(sud, ovest, nord, est), oppure passare al gioco un file con `--map`.

## Che cosa capisce il lettore

`crates/osm/src/convert.rs` è la tabella. In breve:

- **Edifici**: `building=*` (e i campanili `man_made=tower`). Tipo da
  `building`, `amenity`, `historic`; altezza da `height` o
  `building:levels`; tetto da `roof:shape`; materiale da
  `building:material`; colore da `building:colour`. Quello che manca lo stima
  il nucleo e lo segna come stimato.
- **Strade**: `highway=*`, con `surface`, `width`, `lanes`, `oneway`,
  `junction=roundabout`, `bridge`, `name`; `highway=cycleway` è una pista
  ciclabile. Sottopassi e percorsi al chiuso restano fuori, tranne i
  **voltoni**: un `tunnel=yes` corto (fino a 30 m), che ai due capi continua
  strade a terra (non scale) e sopra il quale il suolo rilevato non si alza,
  è una strada a terra sotto un arco o una casa. Una strada
  `tunnel=building_passage` resta a terra e apre l'edificio che attraversa
  (alta `maxheight`, o 3 m). I pezzi che ne restano (a terra e sopra il
  passaggio) sanno di che edificio sono (`Building::part_of`): il muro in
  fondo a un portico e i piani che gli stanno sopra sono le stesse case,
  degli stessi colori.
- **Ferrovia**: `railway=rail` è un binario (la linea del suo mezzo: letto di
  pietrisco con le traverse, due rotaie a 1,435 m); `railway=platform` un
  marciapiede dei binari, ad area (anche una relazione) o come linea (larga
  `width`, o quanto dicono `platform:left` e `platform:right`). Una strada coi
  punti `railway=level_crossing` è alzata a filo delle rotaie dal primo
  binario all'ultimo. Restano fuori ciò che è sotto terra (`tunnel`, `layer`
  negativo), i binari dismessi e quelli su un ponte (`bridge`: il ponte non
  c'è ancora). Le quote le dà il rilievo: vedi «Binari, marciapiedi,
  pensiline».
- **Segnaletica a terra**: i punti `highway=crossing` (tranne
  `crossing=unmarked` e `crossing:markings=no`) sono strisce pedonali da
  cordolo a cordolo; `highway=stop` e `highway=give_way` sono la linea
  d'arresto e i triangoli, sulla metà di destra della strada, dal lato che
  dice `direction` o dall'incrocio più vicino. Le linee di corsia vengono da
  `lanes` (o dalla larghezza). Gli stalli di sosta la mappa non li dice.
- **Aree**: acqua, prati e parchi, piazze (`place=square`, aree pedonali),
  parcheggi.
- **Barriere**: mura, muri, recinzioni, siepi; si aprono ai cancelli e dove
  una strada le attraversa.
- **Oggetti**: alberi e filari (vedi «Gli alberi»), lampioni, fontane,
  panchine. Un lampione che qualcuno ha guardato lo dice in
  `correzioni.json`: `lampione` = `due bracci` o `un braccio` (con `height` e `direction`, la
  direzione dei bracci in gradi da nord) o `lanterna`. Un paracarro di
  pietra è `bollard:shape` = `stone` (vedi i dissuasori).
- **Luoghi**: piazze, monumenti, chiese e palazzi con un nome.
- **Monumenti**: le porte (`historic=city_gate`) diventano archi; un ponte
  antico (`man_made=bridge` con `historic` o `bridge:structure=arch`)
  diventa un ponte ad archi.

Ciò che viene scartato è nel rapporto: `cargo run -p rimini-tools -- check
data/osm/centro-storico.osm.json.gz`.

## Correggere ciò che la mappa non sa

Due strade, la prima è la migliore:

1. **Su OpenStreetMap**, che è di tutti: si aggiunge il dato lì (per esempio
   `building:levels=3` a un edificio) e alla prossima istantanea arriva anche
   nel gioco. Vale solo per ciò che si è visto di persona o che viene da
   fonti libere: mai copiare da Google Maps.
2. **In `data/osm/correzioni.json`**, con le stesse parole di OpenStreetMap:

   ```json
   "way/223827843": { "_cosa": "Palazzo dell'Arengo", "building:material": "brick" }
   ```

   Il numero dell'elemento si legge nel gioco con il tasto `I` davanti a un
   edificio. Le chiavi che cominciano con `_` sono note per chi legge.

Due cose da sapere prima di scrivere una riga per un edificio del centro:

- una correzione vale per **tutto il contorno** della mappa. Dove la mappa
  disegna un isolato intero come un solo edificio (sul corso d'Augusto sono
  la metà), colore e materiale finirebbero uguali su tutte le sue case: si
  scrivono solo per ciò che la mappa disegna da solo (una chiesa, un
  palazzo), o quando tutte le case del contorno sono davvero così; per una
  casa sola c'è l'elenco `case` (vedi «Case dentro gli isolati»);
- `height` e `building:levels` tengono l'edificio **in un pezzo solo** (chi
  ha scritto qualcosa vince: `docs/adr/0006-edifici-in-piu-corpi.md`). Con i
  soli piani l'altezza resta quella misurata dalla Regione e le finestre si
  dispongono su quei piani: va bene per un palazzo, non per un isolato.

Tag utili: `building:levels`, `height`, `roof:shape` (`flat`, `gabled`,
`hipped`, `pyramidal`), `building:material` (`brick`, `stone`, `plaster`),
`building:colour` (`#c8b090`), `roof:colour`, `name`; per un tempietto a
pianta regolare `building:shape` (`octagon`, `hexagon`, `square`, `round`)
con `roof:shape=dome`, `roof:height` (la cupola) e `direction` (verso dove
guarda la porta, in gradi da nord); per una torre dell'orologio
(`man_made=tower`, `tower:type=clock`) `height`, `tower:base:height` e
`tower:base:width` (la base di pietra e quanto è larga la sua loggia), `tower:belfry:height` (la cella delle campane),
`roof:height` (la cuspide), `tower:dials` (quadranti) e `direction`; per le porte `maxwidth:physical` e
`maxheight:physical` (luce del fornice); per i ponti `bridge:spans` (quante
arcate, tutte uguali) oppure le arcate misurate una per una (vedi «Ponti
antichi misurati»).

### Una torre e un tempietto misurati parte per parte

Le parole qui sopra danno proporzioni solite. Chi ha misurato scrive in piu',
con le altezze dal suolo in mezzo al monumento:

| Chiave | Che cosa dice |
| --- | --- |
| `tower:survey:arches` | `larghezza x imposta @ distanza dell'asse dal mezzo`: i due archi della loggia, a tutto sesto |
| `tower:survey:thick`, `:plinth`, `:parapet` | spessore della fronte; cima dello zoccolo; cima della balaustra |
| `tower:survey:pedestal`, `:brick`, `:belt` | blocco sotto i mattoni (`larghezza x cima`); dove cominciano i mattoni; cima della fascia a meta' fusto |
| `tower:survey:dials` | i quadranti dal basso: `altezza x raggio`, separati da `;` |
| `tower:survey:bells`, `:tip` | aperture della cella (`larghezza x imposta`); la pietra in cima alla cuspide (`larghezza x cima`): sopra e' ferro, fino a `height` |
| `temple:survey` | sei altezze e una misura separate da `;`: tamburo, cupola, cornice della lanterna, calottina, punta, campaniletto sulla porta; il raggio delle colonne |

Se ne manca una, o non salgono una sull'altra, il monumento torna quello di
sempre. Nel nucleo: `TowerSurvey`, `TempleSurvey`. Cifre, zodiaco, nomi e
stemmi non si disegnano.

## Un isolato, un palazzo o una schiera

In centro un elemento della mappa è quasi sempre un isolato intero, e ciò che
si scrive in `correzioni.json` vale per tutto l'elemento. Tre cose da sapere
prima di scrivere:

- **piani o altezza** (`building:levels`, `height`) tengono l'elemento
  **intero**: non viene più diviso nei suoi corpi con le altezze misurate
  dall'alto (ADR 0006). Va bene per un palazzo che occupa tutto l'isolato (il
  palazzo ai civici 12-16 del corso d'Augusto, le Poste); su un isolato di
  dieci case fa una scatola;
- un edificio **senza nome e senza uso pubblico** con un fronte più lungo di
  15 m è disegnato come una schiera di case, ognuna col suo colore tirato a
  sorte: un `building:colour` lì non si vede. Diventa un edificio solo, del
  colore scritto, se ha un `name` o se è un edificio pubblico o storico
  (`building=public`, `historic=building`…);
- colore, materiale e tetto passano a tutti i corpi dell'elemento.

Ciò che si sa di un fronte solo (i piani e il colore di una casa in mezzo a un
isolato) si scrive casa per casa: vedi «Case dentro gli isolati», qui sotto.

## Case dentro gli isolati

Dove la mappa disegna un isolato intero (o una schiera) come un solo
edificio, le case che qualcuno ha guardato si scrivono **una per una** in
`correzioni.json`, sotto l'elemento di cui fanno parte, nell'elenco `case`:

```json
"way/223827942": {
  "_cosa": "Le case in testa al Corso davanti al ponte di Tiberio",
  "building:colour": "#e7cf9d",
  "case": [
    {
      "_nota": "La casa d'angolo: che cosa è, la fonte (file, autore, licenza), che cosa è stima",
      "da": [44.0632383, 12.5642263],
      "a": [44.0632843, 12.564319],
      "profonda": 6,
      "building:levels": 3,
      "roof:shape": "hipped",
      "finestre": 3,
      "portone": 2,
      "persiane": "#1b353c"
    }
  ]
}
```

| Chiave | Che cosa dice |
| --- | --- |
| `da`, `a` | i due capi del fronte **sul muro di strada**, `[latitudine, longitudine]`: obbligatori. Possono stare fino a 1,5 m dal contorno della mappa (vengono portati sul muro); il fronte è il tratto di muro più corto fra i due |
| `profonda` | quanto la casa va indietro dal fronte, in metri (da 3 a 40), se qualcuno l'ha misurato (ortofoto, altezze della Regione). Senza: 12 m, oppure fino al cortile o all'altro lato dell'isolato se dietro resterebbero meno di 4 m |
| `building:levels`, `building:colour`, `building:material`, `roof:shape`, `roof:colour`, `roof:height`, `height`, `name`, `building` | le parole della mappa, con lo stesso significato che hanno per un elemento (`building` per ciò che non è una casa: `church`) |
| `gronda` | altezza della gronda sul suolo, in metri, se è stata misurata su una fotografia: vince su ciò che darebbero `height` e i piani. Con una `gronda` e un'altezza (scritta, o misurata dalla Regione sopra la casa) il tetto è ciò che sta fra le due |
| `finestre` | quanti assi di finestre ha il fronte (da 1 a 40; ogni asse vuole almeno 1,2 m di muro). Le finestre contate ci sono tutte, una per asse e per piano |
| `portone` | in quale asse sta la porta, contando da 1 **dalla sinistra di chi guarda il fronte**; `no` se il fronte non ha porta. Senza: nell'asse di mezzo |
| `botteghe` | `yes`: vetrine al piano terra; `no`: finestre come sopra. Senza: a sorte |
| `persiane` | `no`, `yes`, oppure il loro colore (`#1b353c`). Senza: a sorte |
| `marcapiani` | `yes`: fasce di pietra fra un piano e l'altro e cornice di pietra sotto la gronda; `no`: muro liscio fino alla gronda. Senza: a sorte |
| `cornici` | `yes`: cornici di pietra attorno alle finestre; `no`: finestre senza cornice. Senza: a sorte |
| `zoccolo` | `yes` o `no`: lo zoccolo più scuro ai piedi del muro. Senza: a sorte |
| `timpano` | con `roof:shape=gabled`, `yes`: il fronte è una testata, il colmo va dal fronte verso il fondo e il muro sale a punta; `no`: il fronte è sotto la gronda, il colmo gli corre parallelo. Senza: lo decide la forma della casa |
| `fianchi` | `isolato`: la casa occupa tutta la larghezza del suo isolato e i suoi fianchi sono quelli dell'isolato, anche se partono storti dal fronte; `dritti` (o niente): ad angolo retto |
| `muri` | i muri **apertura per apertura**, dove qualcuno li ha misurati: vedi «I muri di una casa, apertura per apertura» |
| `sporto` | il bordo del tetto visto dalla strada: `0.55 legno #3b2a24` è quanto sporge (metri), `legno` se sotto si vedono i travetti o `liscio` se no, e il colore di sotto. In fondo `sinistra=0.4`, `destra=0.4`: quanto sporge dai due fianchi, dove il fianco dà sull'aperto; senza, è 8 cm (di là c'è un'altra casa). Solo sui tetti a falde |
| `grondaia` | il suo colore: una grondaia a mezzo tondo lungo il fronte e il retro. Dove i `muri` non sono scritti ne scende anche un pluviale, a sinistra del fronte |
| `porta` | il colore della porta (senza: quello delle persiane, o a sorte) |
| `ringhiera_tetto` | dove il tetto è una terrazza (`roof:shape=flat`): il colore della ringhiera di ferro sopra il suo parapetto, lungo il fronte e per i primi metri dei fianchi |
| `front:*` | la facciata su portico ad archi della casa, con le stesse chiavi di un palazzo (vedi «Facciate su portico ad archi»): le misure si leggono sul fronte della casa, non su quello dell'isolato |

Ciò che una casa non dice lo prende dal suo elemento (colore, materiale,
tetto scritti alla chiave dell'isolato) e dai rilievi della Regione
(l'altezza misurata **sopra la casa**, il colore del tetto). Le righe che
cominciano con `_` sono note: in `_nota` va scritto che casa è, la fonte, e
che cosa è stima.

Che cosa succede all'isolato:

- ogni casa descritta prende il terreno dietro il suo fronte (un rettangolo
  profondo `profonda`, ritagliato sul contorno e sui cortili dell'isolato) e
  diventa **un edificio a sé**, chiuso su tutti i lati: il fronte con le sue
  finestre, i fianchi (ciechi dove c'è un vicino più alto, e per quel che
  sporge sopra uno più basso), il retro, il suo tetto. Non è più divisa in
  case a sorte, per lungo che sia il suo fronte;
- dove due case vorrebbero lo stesso terreno (una casa d'angolo e la sua
  vicina) lo tiene **la prima scritta**;
- una striscia di muro più stretta di 2,5 m fra due case, o fra una casa e
  lo spigolo dell'isolato, va alla casa accanto (i capi di un fronte si
  conoscono a un paio di metri); una briciola di terreno rimasta dietro va
  alla prima casa che tocca;
- **ciò che resta** dell'isolato continua come prima: diviso nei suoi corpi
  dalle altezze della Regione e, lungo la strada, in case dai colori a
  sorte. Si può quindi descrivere una casa sola e lasciare il resto.

Che cosa viene scartato, e detto nel rapporto (`rimini-tools check`, riga
«case descritte dentro gli isolati: … in piedi, … scartate», poi una riga
per casa col motivo: `way/123 casa 2`, contando da 1 nell'ordine in cui sono
scritte):

| Motivo nel rapporto | Che cosa è successo |
| --- | --- |
| casa scritta in un modo che non si legge | una parola che non è fra quelle della tabella, un valore che non si legge (un colore, un numero), i capi mancanti; il rapporto dice quale |
| casa che non sta sul muro del suo isolato | un capo a più di 1,5 m dal contorno della mappa |
| casa dal fronte troppo stretto | meno di 2,5 m fra i due capi |
| casa il cui fronte gira l'angolo | fra i due capi il muro si scosta più di 2 m dalla retta: sono due fronti, cioè due case (o una casa d'angolo scritta sul suo fronte principale: l'altro lato lo prende da sé, col terreno) |
| casa sul muro di un'altra casa | due fronti dello stesso isolato si sovrappongono per più di 30 cm: resta la prima |
| casa con più finestre di quante ne entrano nel suo fronte | `finestre` × 1,2 m è più del fronte |
| casa dalle misure senza senso | profondità, piani, gronda o assi fuori dai limiti; una porta in un asse che non c'è |
| casa senza posto nel suo isolato | il suo terreno è già tutto di un'altra, o è più piccolo di 8 m² |
| casa su un edificio dalla facciata a portico | l'elemento ha già una facciata `front:*` misurata su tutto il suo muro |
| casa su un elemento che non è un edificio della mappa | la chiave è sbagliata, o l'elemento non è un `building` |

Una casa scartata non toglie le altre e non ferma niente: l'isolato resta
com'era. Il test sui dati veri (`crates/osm/tests/rimini.rs`) pretende che di
quelle scritte per Rimini non ne sia scartata nessuna.

Come si trovano i due capi: sull'ortofoto a 20 cm con sopra i contorni della
mappa (`data/regione/dettagli/`), dove i tetti e i salti d'altezza mostrano i
muri di confine; oppure a metri lungo la via da uno spigolo dell'isolato. Le
coordinate vanno scritte con sette decimali (un centimetro). Limiti noti: senza
`muri` una casa ha le stesse finestre a ogni piano, e una casa d'angolo le ha
contate solo sul fronte scritto.

Una casa che non è un rettangolo (a L, o coi confini a squadra dalla strada
dentro un isolato storto) si scrive col suo contorno: `pianta`, una lista di
`[lat, lon]`, e i suoi vuoti con `cortile`, un'altra lista. Conta la parte che
sta dentro l'isolato: conviene farla uscire di un metro dove dà sulla strada.
Senza, vale `profonda` coi `fianchi`.

Ciò che avanza dell'isolato attorno alle case resta un edificio, tranne le
schegge: un avanzo più sottile in media di 1,2 m (anche se gira gli angoli) è
lo scarto fra le due carte, non un edificio, e resta aperto. Prima prendeva
l'altezza del palazzo accanto e veniva su un muro cieco di venti metri.

### I muri di una casa, apertura per apertura

Quando un muro è stato misurato (una fotografia raddrizzata, un metro), si
scrive ciò che c'è dentro, e lì niente resta a sorte. Sotto `muri`:

```json
"muri": {
  "zoccolo": "0.65 #978670",
  "fasce": "3.4-3.62;7.67-7.9",
  "cornice": 0.5,
  "finiture": "#dcdad2",
  "fronte": "finestra@1.48:4.5-6.35x0.93 aperte fascia cimasa; porta@4.6:0-2.8x1.0 arco; vetrina@8.25:0-2.35x2.1",
  "destra": "vetrina@2.85:0-2.4x2.2; finestra@2.88:4.5-6.35x1.0 aperte",
  "sinistra": "cieco"
}
```

- **I muri**: `fronte`, `destra`, `sinistra`, `retro`, per chi guarda il
  fronte. Un muro che non si nomina è uno che **nessuno ha visto**: resta
  liscio, e nella nota si scrive «da fotografare». `cieco` è un muro visto, e
  senza aperture.
- **Un'apertura** è `tipo@asse:da-a x larghezza` e poi ciò che se ne è visto.
  Ascisse in metri: sul fronte dal capo sinistro per chi lo guarda, sui
  fianchi **dallo spigolo col fronte**, sul retro dal suo capo sinistro. Quote
  dal suolo davanti al fronte. Tipi: `finestra`, `porta`, `vetrina` (vetri in
  un telaio scuro), `vano` (un buco buio: cantina, sfiato). Parole: `aperte`,
  `chiuse` (le persiane, del colore di `persiane`), `tapparella` (abbassata; anche lei del colore di `persiane`, se è scritto),
  `grata`, `inferriata` (di ferro battuto, con la punta), `cornice` (piatta,
  attorno), `fascia` (chiara, sopra l'architrave), `cimasa` (di pietra, che
  sporge), `arco` (ribassato), `tondo` (testa a mezzo cerchio), `oculo` (tutta tonda: larga quanto alta).
  Anche `pannello=0.9`: sotto il davanzale, per 90 cm, un pannello del colore
  di `finiture`. Una finestra larga (da 1,8 m in su) è fatta di ante da un
  metro circa, una accanto all'altra.
- **Un balcone** è `balcone@asse:quota x larghezza x sporgenza`, con la
  ringhiera di ferro, oppure `vetro`, `muretto` o `balaustra` (di pietra, a colonnine);
  con `mensole` è una lastra di pietra nuda su mensole curve (senza, ha il colore di `finiture`): `balcone@4.05:4.3x7.8x1.1`.
  Se gira lo spigolo, può passarlo di quanto sporge. Non si cammina sui
  balconi: nessuno ci arriva.
- **Una testa a tutto sesto** (`tondo`) può avere attorno `cornice` (una fascia
  del colore di `finiture`, che gira con l'arco) o `mattoni` (una ghiera di
  mattoni larga 24 cm). Le sbarre di una `grata` arrivano fino all'arco.
- **Il colore di un'apertura sola** (le sue ante, o la porta): `#59606a` fra le
  parole. Vale più di `persiane` e di `porta`. Un `vano` col suo colore è uno
  sportello di metallo a filo del muro (i contatori).
- **Ciò che sta sul muro**, nella stessa lista: `pluviale@0.12 #5a3731` (dalla
  grondaia a terra; `pluviale@0.12:2.5 #…` se finisce più in alto;
  `pluviale@0.3+9*2:0.2-12`, da 0,2 a 12 m, dove esce alla gronda più in basso
  del tetto; il colore si può tacere: ferro bruno);
  `zona@2.4:0-1x4.8 mattoni #a07d69`, un pezzo di muro d'altra materia
  (`mattoni`, `intonaco`, `pietra`) o d'altro colore: asse, da-a, larghezza; le
  aperture restano aperte. Una zona scritta dopo sta sopra a una scritta prima
  solo dove non si toccano: due zone non si sovrappongono;
  `cassetta@1+1.7*2:3.66x1.2 #7f89dc`, cassette di fiori col loro fondo a
  quella quota e il colore dei fiori. Nel nucleo: `Hung` (`domain/src/hung.rs`).
- **Piano per piano**: un'apertura o un balcone che si ripete si scrive una
  volta sola, con `ogni 3.1 per 7` in fondo (sette, uno ogni 3,1 m).
- **Lungo il muro**: `2.4+3.1*5` al posto dell'asse sono cinque aperture (o
  balconi) uguali, la prima a 2,4 m, una ogni 3,1.
- **Altri tipi**: `vetrata` (dal pavimento al soffitto, col pannello in basso),
  `loggia` (un vano coperto profondo, coi suoi scuri). Altre parole:
  `ringhiera` (bassa, al piede di una portafinestra), `bugnato` (i blocchi
  attorno a un portale). Il colore della ringhiera di un balcone: `#d9cba9`
  in fondo.
- **Fasce che sporgono**: `"fasce": "5.4-5.8x0.28"`. **Cantonali**, i blocchi
  agli spigoli dei muri visti: `"cantonali": "0-14.3x1.25"` (da, a, larghezza
  dei blocchi lunghi).
- **Lesene**: `lesena@asse:da-a x larghezza`, anche ripetuta (`0.5+4*3`), nella
  lista del suo muro. **Mensole** sotto la gronda: `"mensole": "0.65x0.6x0.35"`
  (passo, sporgenza, altezza).
- Un muro descritto che sale **sopra un vicino piu' basso** tiene le aperture
  che stanno tutte sopra di lui.
- Un corpo che comincia **sopra qualcosa di più basso** (la casa dietro la
  terrazza di una loggia) è un elemento con `min_height` e la sua casa in
  `case`: le quote dei suoi muri partono da lì, e sotto si passa.
- **`piano`**: la quota sul mare da cui sono prese le altezze. Case che
  dividono un portico scrivono la stessa, o le travi non si incontrano.

- **Un fronte che gira** (ADR 0030): `"fronte": "curvo"` accanto a `da` e `a`. Il
  fronte segue il muro della `pianta` da un capo all'altro, curva o spigolo che
  sia (fino a 60 gradi), e tutto ciò che c'è scritto in `fronte` si conta **lungo
  il muro**. Il primo è il palazzo tondo di viale Tiberio.

#### Ciò che si mette contro un muro

Nella stessa lista delle aperture, anche ripetuto lungo il muro (`2+3*4`) o in
su (`… ogni 0.41 per 8`):

| Come si scrive | Che cosa è |
| --- | --- |
| `blocco@asse:da-a x larghezza x sporgenza materia #colore` | un pezzo che sporge: stipite, mensola, cassa, dentello, riga di bugnato. Materie: `intonaco`, `mattoni`, `pietra`, `travertino`, `ruvido`, `metallo`, `legno`. La sporgenza può essere un intervallo (`-0.35/0.05`) dentro una rientranza |
| `bugnato@asse:da-a x larghezza corsi=0.4 conci=0.9 materia #colore` | un pezzo di muro a conci ruvidi col solco attorno |
| `tenda@asse:quota x larghezza x sporgenza giu=1 mantovana=0.2 #colore` | una tenda; `chiusa` se è arrotolata, `cappottina` se è bombata, `botte` se il suo arco guarda la strada. L'orlo resta sopra 1,7 m |
| `filo@da-a:quota pende=0.05 #colore` | un cavo lungo il muro |
| `arcone@… sporge=0.25 fondo=0.35` | un arcone che esce dal muro, col suo fondo più dentro |

E fra le aperture: `serranda` (con `grata` è a maglia), `nicchia`, `rilievo`;
`socchiuse`, `sporgere` (la tapparella aperta in fuori), `tapparella=0.4` (giù
per quella parte), `raggiera`, `fondo=0.3` (quanto sta dentro il muro ciò che la
chiude), `cornice=0.2` (larga quanto è stata misurata: la `cimasa` sopra è
allora dello stesso intonaco). Attorno alla casa: `"cornicione": "0.85x1.15"`
(sporto per altezza; `guscia` se è incavato, `gira=2.3` se sul timpano si ferma),
`"croce": "1.8 doppia"`, `lesena@… muro=0.12` (un risalto del muro stesso).

A terra, in `pavimentazioni.json`: `"pietra": "vernice rossa"` e `"bitume"` (una
crepa sigillata, l'orlo di un rappezzo). Un'area con `sunken=yes` sta un cordolo
più in basso di ciò che ha attorno; `kerb:colour` è il colore dei suoi cordoli.
Un lampione può essere `lampione=lanterna a vetri`.

#### Un portico su pilastri (architravato)

Sotto `muri`, la voce `portico` dice che il piano terra è aperto:

```json
"portico": {
  "altezza": 4.75, "trave": 5.26, "profondo": 5, "dietro": 0.24,
  "pilastri": "0.75x0.75 #cfc7b8", "colore_trave": "#bfb6a7", "colore_fondo": "#c4baab",
  "fronte": "pilastro@0.46+4.44*8; pavimento@0.3; ringhiera@0.86-4.5; gradini@14.23-17.77; ringhiera@inizio; vetrina@3.0+4.44*6:0.24-3.2x3.7",
  "destra": "tratto@0-38; pilastro@5.25+4.82*6; pavimento@0.3; aperto@fine"
}
```

- `altezza`: da terra a sotto la trave; `trave`: dove finisce e comincia il
  muro; `profondo`: dal filo del muro alla parete di fondo; `dietro`: quanto
  i pilastri stanno dietro il filo; `pilastri`: larghi (lungo il muro) per
  profondi.
- Un braccio per lato (`fronte`, `destra`, `sinistra`): `pilastro@` gli assi;
  `pavimento@` la sua quota se è in piano (senza, si cammina sul suolo);
  `ringhiera@da-a` fra i pilastri, o `@inizio`/`@fine` di traverso a un capo;
  `gradini@da-a` dove si sale; `tratto@da-a` se non corre lungo tutto il
  muro; `aperto@inizio`/`@fine` dove si esce da un capo, `muro@inizio`/`@fine`
  dove qualcuno ha visto un muro. **Senza dire niente** decide una regola: il
  capo è aperto se di là si passa (strada, vicolo, portico del vicino), chiuso
  se dietro c'è un'altra casa. È una stima, e il rapporto elenca i capi uno per
  uno («capi dei portici che nessuno ha visto»).
  Tutto il resto sono le aperture della **parete di fondo**.
- **Colonne tonde**: `tondi` dopo la misura dei `pilastri` (la larghezza e'
  quella del fusto ai piedi; plinto e capitello vengono da soli). Un pilastro
  quadrato fra le colonne si scrive `pilastrino@`.
- **Archi** da un pilastro all'altro: `imposta`, dove partono; `altezza` e'
  allora la loro chiave.
- Un capo aperto piu' basso del portico: `aperto@fine:2.8`.
- La trave e' dritta: dove la mappa piega il fronte per meno di 80 cm, il muro
  si raddrizza. Case che si toccano su un fronte che piega vogliono la loro
  `pianta`, con il fianco in comune, o fra l'una e l'altra resta un muro.
- Due bracci che si toccano girano l'angolo da soli. I pilastri, le pareti e
  le ringhiere fermano, il pavimento regge: lo stesso oggetto
  (`rimini_domain::colonnade`) dà il disegno e gli ostacoli (ADR 0016).
- Un pavimento che resta a più di 30 cm dal suolo davanti non si sale:
  servono i `gradini`, o la quota giusta.
- **Ciò che gira attorno alla casa**: `zoccolo` (altezza e colore; un muro che
  ne ha un altro, per esempio un piano terra rivestito di pietra solo sulla
  piazza: `"zoccolo:sinistra": "3.9 #dcd6c9"`), `fasce` (i
  marcapiani, da-a), `cornice` (altezza della fascia sotto la gronda),
  `finiture` (il colore di fasce, cornici e davanzali).

La casa sta alla quota della strada **davanti al suo fronte** (da lì sono prese
le misure), non alla media del suolo sotto i suoi muri. Una parola che non si
capisce scarta la casa, col motivo; aperture che non stanno nel loro muro
(oltre lo spigolo, sopra la gronda, una sull'altra) la lasciano in piedi coi
muri di sempre e il rapporto dice «muri descritti che non entrano nella loro
casa». Nel nucleo: `SeenWalls` (`domain/src/seen.rs`); si disegnano in
`worldgen/src/building/seen.rs`.

Le prime sono le otto case di **via Bastioni Settentrionali** dalla testa del
ponte di Tiberio a via dei Cavalieri, misurate su quattro riprese stradali
(vedi `docs/CREDITI.md`): ogni nota dice che cosa è misurato e con quale
scarto, che cosa è stima e quali lati sono da fotografare.

### Le case dal catasto, senza scriverle a mano

In molti isolati il catasto distingue già le proprietà: la **cartografia
catastale dell'Agenzia delle Entrate** è un dato aperto (CC BY 4.0: lo
dichiara il servizio stesso alla voce dei costi; va citata la fonte) e il suo
servizio WFS dà le particelle come poligoni.

1. `data/catasto/riquadri.json` elenca i riquadri (un centro alla volta:
   qualche isolato, al più 700 m di lato). Il flusso **Catasto**
   (`scripts/catasto.py`) li chiede al servizio in celle di 150 m, con una
   pausa fra una richiesta e l'altra, e salva `data/catasto/<nome>.json.gz`:
   fonte, licenza, data, e per ogni particella il suo identificativo
   (comune_foglio.numero) e i suoi anelli in latitudine e longitudine
   (ETRF2000, EPSG:6706). `rapporto.txt` tiene ciò che il servizio dichiara
   di sé. Se il servizio rifiuta, lo script non insiste e non salva niente.
2. `python3 scripts/case_dal_catasto.py <nome>` cammina lungo il muro di ogni
   isolato della mappa, guarda a 0,9 m dietro il muro in quale particella
   cade, e per ogni particella scrive in `correzioni.json` una casa (`da`,
   `a`, `profonda`) nell'elenco `case` dell'isolato, con `_catasto` (la
   particella) e una `_nota` che dice che cosa è misurato. Con `--prova`
   dice e non scrive. Rifà da capo le proprie case a ogni giro; quelle
   scritte a mano (senza `_catasto`) non le tocca e non scrive sul loro
   terreno.
3. `rimini-tools check` deve dire «0 scartate». Le case che l'importazione
   scarta (un fronte che gira l'angolo, un terreno già preso) si tolgono con
   `python3 scripts/case_dal_catasto.py --togli "way/1 casa 3" …`, coi nomi
   che dà il rapporto: finiscono in `data/catasto/scartate.json` e non
   vengono riproposte. Poi le catture.

Un isolato che nelle correzioni ha già note, misure o case scritte a mano è
di chi lo sta descrivendo: lo script lo lascia stare (per dividerlo lo
stesso: `--anche-a-mano`, e le case a mano restano le prime). Un isolato
lungo che attraversa due riquadri tiene le case avute dall'altro. Una cella
che il servizio rifiuta («Richiesta non valida», capita a tratti) viene
richiesta in quattro quarti, al più due volte.

Che cosa vale e che cosa no:

- **misurato: il confine** fra una casa e l'altra lungo la strada (quello
  del catasto, riportato sul muro della mappa). Le due carte non coincidono:
  lo script misura, isolato per isolato, lo scarto mediano fra gli spigoli
  della mappa e quelli del catasto e lo scrive nella nota (alla testa del
  Corso, circa un metro);
- **approssimato**: il muro di fondo, una retta parallela al fronte alla
  profondità della particella a metà fronte (la particella vera può essere
  storta, o avere un cortile);
- **non detto dal catasto**: piani, colori, finestre. L'altezza è quella
  misurata dalla Regione sopra la casa; il resto è a sorte finché qualcuno
  non guarda una fotografia e aggiunge le sue chiavi alla stessa casa (da
  quel momento è scritta a mano: va tolto `_catasto`, o il prossimo giro
  dello script la rifà);
- una particella è una **proprietà**, non sempre una casa: dove ne prende
  più di 30 m in un tratto solo, o è l'unica del suo isolato, lo script non
  scrive niente (lì il catasto non dice più della mappa). Non divide nemmeno
  ciò che la mappa o le correzioni descrivono da solo: un nome, un uso
  pubblico, un'altezza, dei piani, una facciata misurata.

Fatti: i riquadri `ponte-di-tiberio` (51 particelle, 22 case),
`arco-d-augusto` (402 particelle, 192 case), `piazza-cavour` (238, 141) e
`stazione` (147, 39): in tutto 392 case dal catasto, nessuna scartata.
Trenta particelle con un fronte oltre i 30 m sono rimaste intere (5 al ponte,
8 all'Arco, 15 a piazza Cavour, 2 alla stazione).

## Ciò che la mappa non ha ancora

La strada giusta è disegnarlo su OpenStreetMap. Intanto si scrive in
`correzioni.json` (ADR 0013):

```json
"nuovo/muretto-lungofiume": {
  "_cosa": "Che cos'è, la fonte, che cosa è misurato. DA DISEGNARE SU OPENSTREETMAP.",
  "punti": [[44.0633492, 12.5642993], [44.0634103, 12.5644673]],
  "barrier": "wall", "material": "brick", "colour": "#b9a585",
  "height": 1.2, "width": 0.8, "coping": 0.15
}
```

- la chiave è `nuovo/` e un nome nostro; il resto sono le parole della mappa.
  Un punto solo è un nodo (un lampione), più punti una linea, l'ultimo uguale
  al primo un contorno. Una casa (`building`) può avere le sue `case`;
- `punti` sotto un elemento che c'è (`way/123`) **rimette al suo posto** la sua
  linea; un punto lasciato dov'era resta lo stesso nodo, e gli incroci tengono;
- un anello di una relazione (un isolato col cortile) si ridisegna allo stesso
  modo, col numero della sua linea (`way/223788678` è l'anello esterno di
  `relation/2970119`): così sono rimessi sui muri del catasto gli isolati del
  Borgo;
- il rapporto li conta («disegnati accanto alla mappa»); ciò che è fuori dal
  ritaglio non c'è.

Come è fatto un muro o una ringhiera si dice coi tag, su un elemento nuovo o
su uno della mappa (senza, è il muro o la cancellata di sempre):

| Chiave | Che cosa dice |
| --- | --- |
| `height`, `height:end` | altezza, e altezza all'ultimo punto se scende o sale lungo la linea |
| `width` | spessore: un muro spesso ferma alle sue facce, non sulla sua mezzeria |
| `material` | `brick`, `stone`, `marble` (pietra lucidata), `concrete`, `plaster`, `metal_sheet` |
| `colour` | il colore (il mattone di un colore è posato in mattoni dipinti, come sulle case) |
| `coping` | spessore della copertina di pietra in cima, o `no` |
| `fence_type=railing`, `post:spacing` | ringhiera a montanti, due correnti e rete; passo dei montanti (senza: 1,25 m) |
| `post:material=stone`, `post:spacing` | pilastrini tondi di pietra bianca alti quanto `height`, e fra l'uno e l'altro pannelli di ferro con la croce (senza passo: 4 m) |
| `post:shape=blade`, `post:spacing` | montanti d'acciaio bruno a lama, sette tondini e due corrimano lucidi, il più basso a sinistra di chi percorre la linea (senza passo: 1,5 m) |

Un muro si apre ancora da solo dove una strada lo attraversa. Così sono fatti
il lungofiume di via Bastioni Settentrionali (muretto con copertina, ringhiera
dell'assito, muro di cinta) e lo slargo di via dei Cavalieri (muretto, spalla
di cemento della scala).

## Portici

Un portico è, sulla mappa, il percorso che ci passa sotto: una `highway`
con `covered=colonnade` (o `arcade`) disegnata dentro il contorno
dell'edificio, e `colonnade:right=open` (o `left`) per dire da che parte è
aperto, camminando nel verso della linea. Chi legge la mappa apre il piano
terra lungo il percorso e mette i pilastri sul filo dell'edificio dal lato
aperto. Senza il lato detto, lo si capisce: è quello dove il percorso corre
lungo il filo del muro. Lo stesso vale per un `tunnel=building_passage` che
corre lungo un fronte (almeno tre pilastri di fila): i piani di sopra stanno
su pilastri, non sospesi. Uno che attraversa l'edificio resta un androne. Un
portico misurato (vedi «Un portico su pilastri») vince su tutto questo.

## Camminare: scale, pavimenti, aperture

La regola (ADR 0011): **ferma solo ciò che è disegnato**. Sotto un arco si
passa, un gradino si sale (alzata fino a 30 cm), su un pavimento si sta, un
muro è un muro. Chi aggiunge qualcosa alla città dice anche come ci si
cammina; il controllo `rimini-tools cammino` (vedi `docs/STRUMENTI.md`) trova
ciò che ferma senza essere disegnato e ciò che è disegnato senza fermare.
Il formato in cui questi dati escono dalla mappa, per chi li legge da un
altro programma, è in `docs/CAMMINABILITA.md`.

**Una scala** che nessun altro disegna (vista su una fonte libera: i gradini
di un sagrato, di un argine, di una banchina) si scrive nelle correzioni,
sotto l'elemento a cui appartiene (o sotto uno qualunque lì vicino), nella
lista `scale`:

```json
"way/123": {
  "scale": [
    { "_nota": "gradini del sagrato, contati sulla foto di …",
      "da": [44.06012, 12.56571], "a": [44.06015, 12.56578],
      "gradini": 5, "pedata": 0.32, "alzata": 0.16, "colore": "#d8d2c4" }
  ]
}
```

`da` e `a` sono i due capi dell'alzata più bassa, a sinistra e a destra di
chi sta sotto e guarda in su; la scala sale verso chi guarda, `gradini`
gradini di `pedata` × `alzata` metri, dal suolo che ha sotto. Un'alzata oltre
i 30 cm o una pedata sotto i 20 non sono una scala: la voce è scartata e
detta nel rapporto («scale e pavimenti scritti a mano: N in piedi, M
scartati»).

**Le scale della mappa** (`highway=steps`) prendono i gradini da sole
(`domain/src/floor/ascent.rs`): partono dal capo più basso e salgono ciò che
sale il terreno. Quanti sono lo dice `step_count`, se tornano alzate fra 9 e
20 cm; se no sono una **stima**, alzate di circa 16 cm. Larghezza da `width`,
di ferro con `surface=metal`, di grigliato con `surface=metal_grid`. Corrimano e muretti non ci sono: nessuno li ha
misurati. Una scala **contro un muro**, dalla banchina alla strada,
ha i gradini tutti uguali dal piede al muro. Dove il terreno della città non
sale almeno 24 cm (le scale che scendono nei sottopassi) restano in
piano, e il rapporto dice quante («scale della mappa: N coi loro gradini, M in
piano»).

**Una sponda che non è un muro** (un prato che scende all'acqua) si scrive
sotto l'elemento dell'acqua, nella lista `sponde_naturali`: `contorno` è una
lista di `[latitudine, longitudine]` attorno alla sponda, un pezzo d'acqua
compreso. Lì dentro il suolo resta quello del rilievo anche accanto all'acqua;
altrove ogni sponda è una banchina, in piano fino all'orlo (ADR 0008).

**Un pavimento** (una banchina, un podio, il piano a cui porta una scala)
nella lista `pavimenti`:

```json
"pavimenti": [
  { "_nota": "banchina del binario 1: 55 cm sul ferro (stima)",
    "contorno": [[44.0641, 12.5741], [44.0642, 12.5752], [44.0643, 12.5752], [44.0642, 12.5741]],
    "quota": 0.55 }
]
```

`quota` è l'altezza in metri sul suolo che ha sotto; con `"sotto": 3.7` è un
pavimento con l'aria sotto (una passerella, un ballatoio: si passa sotto, e
ci si sta sopra arrivandoci). `"di": "metallo"`, `"mattone"`, `"coltello"`, `"legno"`, `"marmo"` o `"corten"` li fa di metallo, di mattoni, di mattoni posati di coltello (i gradini), di legno, di marmo (liscio e chiaro) o di lamiera arrugginita. Senza scala, un pavimento più alto di 30 cm è
un muretto: ci si sale saltando. Scale e pavimenti scritti così sono
**disegnati** dal mondo come lastre di pietra del colore dato e si
percorrono, nel gioco e nell'anteprima: non serve altro.

**I mattoni rossi** (pavimenti, `barrier=wall` e rive di `brick` con un colore)
sono posati coi giunti chiari in vista (`Surface::JointedBrick`), ognuno del
colore scritto; un colore che non è un rosso va sui mattoni pallidi, come prima.
Ciò che è `mattone` o `coltello` invecchia da solo (`worldgen/src/brickwork.rs`):
nero in cima ai muretti più stretti di mezzo metro, rosso scuro d'umido fino a
1,3 m sul mare, sbiancato dal sale appena sopra.

**Un dipinto su un muro** è una linea con `artwork_type=mural`: il muro guarda a
**destra** della linea. `mural:from` e `mural:to` sono le quote sul mare,
`mural:scene` quale dei nostri dipinti (`pappagalli`). Le opere vere non si
copiano: un `mural` della mappa senza `mural:scene` non disegna niente. Il
quadro sta in `assets/materials/mural` e lo prepara `scripts/murale.py`; senza,
sul muro c'è la mano di fondo.

**Una ringhiera** su una scala o su un pavimento, anche della mappa: nella
lista `ringhiere`, `{"linea": [[lat, lon], …]}` lungo il suo orlo. I montanti
stanno sui gradini; dove la linea esce dai gradini la ringhiera finisce.

**Un'apertura** in un edificio:

- un passaggio sotto un edificio è, sulla mappa, la via che lo attraversa
  (`tunnel=building_passage`, vedi «Portici» qui sopra e i voltoni): si apre
  da solo;
- un portico ad archi è una facciata `front:*` (qui sotto): archi aperti,
  gradini e pavimento percorribili, pilastri, testate e parete di fondo che
  fermano, senza scrivere altro;
- chi insegna al mondo a disegnare un altro modo di entrare (un atrio
  aperto, una loggia, un vano senza battenti) lo dichiara nel codice, in
  `rimini_domain::floor::access_of`, con un `Access`: i tratti di contorno
  aperti (`Gap`, con l'altezza del vano), i muri dentro (`Obstacle::wall`,
  col piede e la cima se sotto si passa: `Reach::between`) e i pavimenti
  (`Floor::new`, `floor::flight`), con le stesse misure del disegno. Dentro
  un edificio si sta solo dove c'è un pavimento.

## Facciate su portico ad archi

Un palazzo la cui facciata sta su un portico di archi uguali si descrive in
`correzioni.json` con le misure prese sulla facciata, **dal pavimento del
portico** (come su un prospetto):

| Chiave | Che cosa dice |
| --- | --- |
| `front:arcade` | quanti archi (da 1 a 40): è questa chiave ad accendere tutto il resto |
| `front:direction` | dove guarda la facciata, in gradi da nord |
| `front:floor`, `front:steps` | quanto il pavimento del portico sta sopra il suolo **ai piedi dei gradini del fronte**, e con quanti gradini (vedi «Dove sta un palazzo, e i suoi gradini») |
| `front:springing` | quota dell'imposta degli archi (a tutto sesto: il raggio viene dall'interasse) |
| `front:pier`, `front:corner` | larghezza dei pilastri correnti e di quelli ai due capi |
| `front:thick`, `front:depth` | spessore dei pilastri e profondità del portico fino alla parete di fondo |
| `front:cornice` | filo superiore della cornice sopra gli archi |
| `front:windows` | le file di finestre, dal basso: `davanzale-architrave x larghezza`, separate da `;` |
| `front:hooded` | quante file, dal basso, hanno cornice di pietra con cimasa |
| `front:course` | il marcapiano sotto l'ultima fila: `da-a` |
| `front:stone`, `front:blinds` | colore della pietra e delle tende |

Fin qui la facciata è un portico con le sue finestre. Ciò che le dà rilievo
si scrive con altre chiavi, tutte facoltative (senza, il portico ha il
soffitto piano e il muro è liscio):

| Chiave | Che cosa dice |
| --- | --- |
| `front:recess` | di quanto la tenda sta dietro il filo del muro, fila per fila dal basso, separate da `;` (al massimo 0,6 m; senza: 0,1) |
| `front:eaves` | il cornicione di gronda: `quota della sua base x sporto` (la cima è la gronda dell'edificio) |
| `front:vault`, `front:ties` | `groin` = una volta a crociera per campata, impostata con gli archi; `yes` = catene di ferro attraverso ogni arco e da ogni pilastro alla parete di fondo |
| `front:rustic` | altezza di un corso del bugnato dei pilastri ai due capi |
| `front:column` | la colonna a fasce addossata a ogni faccia di quei pilastri: `da-a x diametro` del fusto (sotto c'è il piedistallo, sopra il capitello) |
| `front:niche`, `front:niche:canopy` | una nicchia a tutto sesto nel muro sopra il portico: `da-a x larghezza @ asse` (`a` è la cima dell'arco); la cima del baldacchino, se c'è |
| `front:downpipes` | i pluviali, separati da `;`: l'ascissa sul muro sopra il portico e, dopo `>`, quella lungo il pilastro se scende fino a terra (gira attorno alla cornice) |
| `front:back` | le aperture della parete di fondo, separate da `;`: `tipo @ asse : da-a x larghezza`, con tipo `portal` (portale bugnato ad arco, `a` è la chiave), `door` (porta in cornice di pietra) o `window` |

Ascisse lungo la facciata dallo spigolo sinistro per chi la guarda, quote dal
pavimento del portico. Un pezzo che non si riesce a leggere è lasciato fuori
(un pluviale scritto male non toglie gli altri); un pezzo che non sta con il
resto — una nicchia sopra una finestra, un pluviale davanti a un vano o giù
per un arco, una porta sospesa o più alta degli archi, due aperture una
sull'altra, una colonna più larga del suo pilastro — fa scartare la facciata
intera, come le altre misure sbagliate, e il rapporto lo dice.

Dove l'edificio gira ad angolo retto ai capi della facciata, ciò che corre
lungo di essa (trabeazione, marcapiano, cornicione, bugnato, cantonali) gira
l'angolo con lei per un breve tratto, e la faccia laterale di ogni pilastro
d'angolo ha la sua colonna; dove il muro di fianco parte storto, tutto si
ferma allo spigolo.

Sono forme del generatore, non dati (`worldgen/src/arcade/`): i profili
delle cornici (`moulding.rs`), l'ordine dei pilastri (lesena larga 0,96 m su
piedistallo da 0,23 a 1,39 m, capitello di 0,40 m sotto una trabeazione di
0,61 m), la cornice delle finestre con cimasa (stipite 0,38, fregio 0,42,
cimasa 0,24 × 2,80 m in tutto), la fascia su cui poggiano (0,59 m), i
balconi (7,0 × 1,1 m, quattro mensole, ringhiera di 1,0 m). Sono le misure
prese su palazzo Garampi: un'altra facciata dello stesso genere le eredita.

Per una loggia medievale (palazzo dell'Arengo) ci sono in più:

| Chiave | Che cosa dice |
| --- | --- |
| `front:arch`, `front:arch:rise` | `pointed` e la freccia: archi acuti a due centri (senza, a tutto sesto) |
| `front:archivolt` | larghezza della ghiera di pietra attorno a ogni arco |
| `front:corner` | una larghezza per le due testate, oppure `sinistra;destra` |
| `front:responds` | `diametro:plinto:capitello`: semicolonne addossate ai fianchi dei pilastri, al posto dell'ordine di lesene. Il fusto arriva a filo della luce dell'arco (è la colonna a dare la luce misurata), il pilastro resta indietro di tre decimi del diametro; il capitello è profondo quanto il muro, il plinto è uno solo per il pilastro e le sue colonne |
| `front:stair`, `front:tread` | `along` e la pedata: gradoni lunghi quanto la facciata, davanti ai pilastri |
| `front:terrace` | `profondità@da:a`: la terrazza davanti alla facciata, alla quota del pavimento del portico, da cui scendono quei gradoni sui tre lati liberi; `da` e `a` lungo la facciata dal suo spigolo sinistro (possono andare oltre). Senza: i gradoni partono dai pilastri. Una `r` dopo un capo (`4.0@-26.5r:36.5`): lì la terrazza, coi suoi gradoni, torna al muro in un quarto di cerchio largo quanto è profonda |
| `front:foot` | `fuori@da:a`: il fronte sta sulla terrazza del vicino, e la quota del suolo si prende sulla stessa linea da cui la prende lui: il piede dell'ultimo gradone (`fuori` = profondità della terrazza + pedate; `da` e `a` dallo spigolo sinistro di **questo** fronte). Due fronti che nominano la stessa linea stanno alla stessa quota, pavimento a pavimento; la terrazza la scrive uno solo |
| `front:polifore` | una per pezzo, separate da `;`: `asse:luci:passo:davanzale:imposta:chiave` e, se c'è l'arcone cieco, `:rientranza` |
| `front:stones` | file di pietre in aggetto: `quota:quante:larghezza:altezza:sporgenza:prima:passo` |
| `front:sides` | `like`: gli altri muri del palazzo sono fatti come la facciata sopra il portico: stesso muro, stessa fascia, stesso coronamento (cornice, oppure dentelli, pietre e merli) che gira tutto attorno. Senza: muri qualunque |
| `front:sides:windows` | le file di finestre di quegli altri muri, dal basso: `davanzale-architrave x larghezza @ interasse`, separate da `;`; una `r` in fondo: teste a tutto sesto. Stanno centrate su ogni muro, a 1,2 m almeno dagli spigoli |
| `front:battlements` | `quanti:davanzale:cima:larghezza:spessore` e, per i merli a coda di rondine, `:intaglio` |
| `front:dentils` | la cornice a dentelli sotto i merli: `da-a` |

Un fronte che finisce coi merli è murato fino al loro davanzale; il tetto sta
dietro (`height` = colmo, `roof:height`). Un pezzo che non si legge (una
polifora scritta male) si lascia fuori e il resto vale.

Il palazzo dell'Arengo: misure prese su una fotografia libera raddrizzata,
scala orizzontale dal passo dei merli sull'ortofoto regionale. La foto dà un
fronte di 40,3 m, la mappa di 39,0: restano veri interasse, luce e pilastri,
e la differenza è tolta alle due testate. Stime, dette nella nota dei dati:
gradoni, profondità della loggia, spessori, colmo. Il passaggio coperto che
la mappa disegna sotto il palazzo (`way/545313506`) è spento: è la loggia.

### Dove sta un palazzo, e i suoi gradini

Un edificio sta tutto alla stessa quota; la piazza davanti no. Le regole sono
nel nucleo (`rimini_domain::standing`, `front/steps.rs`) e valgono per ogni
fronte a portico, senza scrivere niente:

- un palazzo con un fronte su portico sta alla quota del suolo **ai piedi dei
  gradini del fronte** (quella di mezzo), non alla media del suolo sotto i
  suoi muri: dietro il terreno può salire quanto vuole;
- i gradini **fra i pilastri** salgono, arco per arco, dal suolo al piede di
  quell'arco: alzate tutte uguali, quante ne servono (vicine a
  `front:floor` diviso `front:steps`). Dove la piazza scende c'è un gradino
  in più, dove sale uno in meno;
- i gradoni **lungo la facciata** sono in piano da un capo all'altro: dove il
  suolo è più basso ne scendono altri, dove è più alto il primo muore nel
  lastricato;
- plinti, piedistalli, colonne d'angolo, pluviali, parapetti e i muri «come la
  facciata» scendono fino al suolo vero (30 cm sotto): niente basamento di
  pietra grezza sotto un fronte misurato.

`ArcadeFront::treads` dà uno per uno i gradini, la terrazza e i pavimenti, con
la loro pianta e la loro quota: è da lì che si disegnano, ed è ciò su cui si
deve poter salire. I controlli sono in `worldgen/src/arcade/joints.rs` (niente
resta sospeso, su una piazza in pendenza) e in `crates/osm/tests/rimini.rs`
(sui due palazzi veri).

### Un portico che gira l'angolo

Se il portico finisce con un arco, o gira e continua su un fianco del palazzo,
lo si scrive lato per lato, per chi guarda la facciata:

| Chiave | Che cosa dice |
| --- | --- |
| `front:left`, `front:right` | i pezzi del muro di fianco, separati da `;`, con le ascisse **dallo spigolo con la facciata**: `arch@asse x larghezza` (un arco), `window@asse` (una finestra per ogni fila della facciata, uguale a quelle), `pipe@asse` (un pluviale fino alla cornice degli archi), `street` (dietro quegli archi il portico continua lungo tutto il fianco, a livello della strada) |

Che cosa ne viene, senza scriverlo:

- gli archi del fianco partono e finiscono alle stesse quote di quelli della
  facciata: se sono più larghi vengono ribassati; pilastri, lesene, cuscini e
  piedistalli sono gli stessi. Trabeazione, marcapiani, cornicione e balcone
  girano l'angolo e corrono per tutto il fianco;
- **senza `street`** il portico finisce lì: il pavimento resta alto e nell'arco
  ci sono i gradini, contati dal suolo ai suoi piedi;
- **con `street`** le campate della facciata che stanno davanti al braccio (per
  una profondità pari a `front:depth`) sono a livello della strada, senza
  gradini; fra le due quote c'è una rampa larga quanto il portico; il braccio
  ha volte, catene e pilastri come il resto, un pavimento che segue il suolo,
  un pilastro d'angolo in fondo, e in capo si esce da un arco nel muro del
  retro. La parete di fondo del braccio è liscia finché qualcuno non la vede;
- gli altri muri li dice `front:sides` (con `like` e nessuna fila di finestre:
  mattone, marcapiano e cornicione, nessuna finestra inventata).

Serve l'ordine di lesene (non `front:responds`) e uno spigolo retto. Archi che
si toccano, fuori dal muro, o una finestra davanti a un pluviale fanno
scartare la facciata intera, e il rapporto lo dice. Il codice:
`rimini_domain::front::Flank`, `worldgen/src/arcade/flank.rs` e `arm.rs`.

La direzione scritta in `front:direction` serve a scegliere il muro: poi la
facciata sta sul muro della mappa com'è, anche se è girato di qualche decimo
di grado (su 42 m mezzo grado è una spanna, e gli spigoli non tornerebbero).

### I muri uno per uno, le torri, le scale esterne

`front:sides:windows` mette le stesse finestre su tutti gli altri muri. Ciò
che qualcuno ha visto su **un muro preciso** si scrive in una chiave col verso
in cui quel muro guarda, in gradi da nord:

| Chiave | Che cosa dice |
| --- | --- |
| `front:wall:<verso>` | i pezzi di quel muro, separati da `;`. Una polifora come sul fronte (`asse:luci:passo:davanzale:imposta:chiave` e `:rientranza` sotto un arcone cieco); un'apertura sola a tutto sesto `window@asse:da-a x larghezza` (`blind@…` con la tenda giù, del colore di `front:blinds`; `door@…` se ci si passa: niente davanzale, il buio più in fondo); la scala costruita contro il muro `stair@da-a:quota x larghezza` (sale da `da` verso il pianerottolo che finisce in `a`, alto `quota`, e sporge `larghezza` dal muro). Una scala che gira l'angolo ha in più, dopo `:`, la sua prima rampa `lunghezza x ripiano x larghezza`: sale lungo la facciata, davanti ad essa, dalla quota del portico fino al ripiano d'angolo (alto `ripiano`), e di lì continua lungo il muro. Ciò che qualcuno ha visto della scala sta in altri pezzi della stessa chiave: `lion@altezza` (una bestia di pietra accovacciata sul pilastrino al piede: una figura qualunque, mai la copia di quella vera), `slab@front:da-a:basso-alto` e `slab@side:…` (una lastra liscia sulla faccia del ripiano verso la piazza o verso il fianco: solo la lastra, senza testo), `under@da-a:chiave@ascissa:raggio` (l'arco ribassato sotto la rampa: ci si passa) |
| `front:arcade=0` con `front:sides=like` | nessun portico: tutti i muri dell'edificio partono da terra e sono fatti come dicono `front:sides`, `front:battlements`, `front:course`… (una torre, un corpo basso tra due palazzi). `front:direction` dice quale muro dà il passo dei merli, e `front:polifore` sono le finestre di quel muro |

Ascisse dal capo sinistro del muro per chi lo guarda da fuori, quote dal
pavimento del portico (`front:floor`; senza: dal suolo). Un muro che la mappa
disegna in più tratti allineati è un muro solo, ma un'apertura a cavallo di
due tratti non si apre: va tenuta dentro un tratto. Dove un muro ha un pezzo
scritto così, le finestre di `front:sides:windows` che gli finirebbero addosso
lasciano il posto. Un pezzo che non si legge resta fuori; un pezzo che non sta
nel suo muro (fuori dai capi, sopra il parapetto, addosso a un altro, una
scala più ripida dei suoi gradini) fa scartare la facciata intera, e il
rapporto lo dice.

Un edificio che finisce coi merli su tutti i lati (`front:battlements` e
`front:sides=like`) ha il **tetto dietro il parapetto**: due falde dal canale
(0,7 m sotto il parapetto) al colmo (`height`), senza sporto e senza gronda;
con `roof:shape=flat` un camminamento un metro sotto il parapetto. Sono forme
del generatore anche le misure della scala (alzata al più 17,5 cm,
l'ultimo gradino profondo 35 cm davanti alla porta, parapetto di mattoni
alto un metro con copertina di pietra e pilastrino al piede).

Il **palazzo dell'Arengo** è chiuso così (`way/223827843` e la sua torre
`way/1544545345`):

- **fianco verso palazzo Garampi** (`front:wall:53`): una quadrifora della
  sala, larga 4,55 m con l'asse a 7,5 m dallo spigolo del fronte (misurati su
  una foto a verticali corretti, ± 0,6 m), alle quote delle polifore del
  fronte; la scala esterna che parte dalla terrazza, sale fino al ripiano
  d'angolo (1,5 m) e di lì lungo il fianco fino alla porta della torre, 7,2 m
  sopra la terrazza (misurati su tre foto che tornano entro 0,2 m), col
  leone, le due lapidi e l'arco sotto la rampa (raggio 6,8 m, chiave a 3,58;
  dove comincia e quanto è profondo sono stime);
- **davanti**: la terrazza di ciottoli profonda 4,0 m alla quota della loggia,
  coi gradoni sul bordo (misurata sul modello del terreno della Regione e
  sull'ortofoto): una sola fino allo spigolo del Podestà, dove gira tonda;
- **retro** (`front:wall:323`): tre bifore sotto arco cieco e una monofora,
  contate e messe al loro posto contro i diciassette merli (± 0,5 m); quote e
  larghezze stimate (± 0,7 m) da una foto presa dal basso;
- **fianco verso il Podestà**: cieco;
- **torre campanaria**: pianta dalla mappa (3,1 × 4,9 m), tre merli a coda di
  rondine per faccia corta, una bifora per faccia nella cella, quattro
  feritoie e il portale in cima alla scala sulla faccia verso la piazza.
  Proporzioni misurate sulla foto, quote stimate: cima dei merli a 31,3 m dal
  suolo (± 2 m; lo spostamento della cima sull'ortofoto dà 31-34 m);
- **tetto**: due falde dietro i merli, colmo a 23,9 m (modello delle
  superfici della Regione).

Non ci sono, e si sa: il cancello e il corrimano della scala, la croce e la campana in cima alla torre, i
pluviali del retro, le porticine del piano terra sul retro, la parete di
fondo della loggia con i suoi archi a grata. Il «corpo più alto» all'estremo
ovest del fronte non esiste: nelle foto è il fianco dell'Arengo visto di
scorcio sopra il Podestà, che è più basso.

### Palazzi comunali del Trecento: grate, archetti, timpani, scala a due rampe

| Chiave | Che cosa dice |
| --- | --- |
| `front:grate`, `front:grate:gate` | le arcate sono chiuse da grate di ferro su vetro: quanto è alto il muretto su cui stanno; quale arcata (da 1) ha un cancello, che scende fino a terra. Si vedono gli archi, non ci si passa |
| `front:grate:rosette` | `quota x lato`: il quadrato di ferro ornato in mezzo a ogni grata, al posto delle maglie |
| `front:imposts` | `carved`: le imposte degli archi sono scolpite (gola, lastra e foglia d'angolo: una forma semplice, non la copia delle foglie vere) |
| `front:portal` | una porta vista da vicino: `stipiti:ghiera:conci`, larghezze dei blocchi ai lati, della ghiera in chiave (all'imposta vale `front:archivolt`) e dei conci bianchi |
| `front:portal:hood`, `front:portal:gate` | la fascia curva di mattoni sopra la porta, `capi-mezzo x altezza`; quanto è alto il cancello di sbarre, che è chiuso |
| `front:archivolt:colour` | le ghiere (e gli arconi ciechi delle polifore) sono di mattone, di questo colore. Senza: di pietra |
| `front:archetti` | la cornice di archetti su mensole sotto il coronamento: `da-a x passo` |
| `front:battlements:middle` | `larghezza:cima`: il merlo di mezzo è più largo e più alto degli altri e sale a gradini (spalle alte come gli altri merli, un gradino a metà, i suoi corni in cima). Vuole un numero dispari di merli; con `1` in `front:battlements` è la cresta intera di un corpo stretto |
| `front:battlements:gable` | i due muri accanto al fronte finiscono a timpano: parapetto e merli salgono di tanto fino a metà del muro, col tetto; sotto di loro niente cornice |
| `front:battlements:caps` | il colore delle copertine dei merli. Senza: quello della pietra |
| `front:putlogs` | le buche pontaie: `prima:passo@quota;quota…`. Dove c'è una finestra o un arco non ci sono |
| `front:stair=ramps` con `front:stair:ramps` | `salita:lunghezza:sporgenza:oltre:soglia`: una scala a due rampe lungo il fronte, una da ogni lato, fino a un pianerottolo che sporge `sporgenza` dal muro e va `oltre` i due capi del fronte. Le rampe salgono `salita`, i gradini davanti alla porta altri `soglia`; ciò che manca per arrivare a `front:floor` è ciò su cui la scala poggia (la terrazza). Balaustra a pilastrini |
| `front:wall:<verso>` col verso della facciata | le finestre della facciata che non stanno una per arco: valgono sopra la cornice del portico, e contro la facciata non si mette una scala |

Sono forme del generatore: i corni tondi dei merli (a coda di rondine), le
maglie delle grate (20 cm, lette sulle foto), le misure della balaustra (0,97 m, pilastrini
ogni 38 cm). In un muro largo più di 2 m fra due arcate il plinto di pietra
c'è solo sotto le arcate.

Il **Palazzo del Podestà** (`way/1540035100`) e il **corpo di raccordo**
(`way/1540035099`, due `case`: davanti la porta con la scala, dietro il corpo
più alto verso il giardino) sono misurati su due fotografie messe una
sull'altra sul piano del fronte (`docs/CREDITI.md`); quote dalla terrazza:

- **misurato** (± 0,1 m in larghezza, ± 2 % in altezza): arcate di 4,45 m a
  6,75 m l'una dall'altra, imposta a 3,1 e chiave a 6,3 m; cinque finestre da
  9,4 a 11,65 m; cornice da 15,05 a 15,78; davanzale a 16,4, merli a 17,95,
  quello di mezzo a 19,05; merli dei fianchi fino a 20,5 (± 0,4); porta del
  raccordo di 1,87 m con la soglia a 2,0 m, cresta fino a 9,75; scala con due
  rampe di 2,65 m e otto alzate, pianerottolo a 1,5 m, sporgente 2,6 m;
- **dal retro** (± 0,3 m): merli, cornice e una finestra del Podestà; cornice
  e merli del corpo dietro il raccordo;
- **stimato**: spessori, quota del colmo, profondità dell'androne e dei due
  corpi del raccordo, il fianco verso il teatro (per simmetria);
- **da fotografare**, lasciato cieco: il fianco verso il teatro, il resto del
  retro del Podestà, il retro del raccordo (una vetrata e una finestrella).

Non ci sono, e si sa: il pluviale del retro, la lapide allo spigolo verso il
teatro, le borchie delle fasce di ferro, i montanti delle vetrate, la
modanatura a dentelli nella ghiera della porta del raccordo.

La facciata prende tutto il muro dell'edificio che guarda da quella parte
(anche se la mappa lo disegna in più tratti allineati) e divide la sua
lunghezza tra gli archi. Altezza del colmo, tetto e colore del muro restano
quelli soliti (`height`, `roof:height`, `roof:shape`, `building:colour`).
Misure che non stanno insieme (archi che non entrano, finestre dentro la
cornice) non fermano niente: l'edificio resta com'era e il rapporto lo dice.

La prima è palazzo Garampi, in piazza Cavour: misure prese su una fotografia
libera raddrizzata, in scala con la mappa e controllata con l'ortofoto
regionale (vedi `docs/CREDITI.md`). Di ciò che è scritto alla sua chiave:

- **misurato** sul piano della facciata (± 1,5 %): archi, pilastri, cornici,
  finestre, marcapiano, base del cornicione e suo sporto, nicchia e cima del
  baldacchino, colonna d'angolo (diametro e quote del fusto), corsi del
  bugnato, pluviali (12,18 · 23,50 · 34,89 m sul muro; ai piedi 12,9 · 24,2 ·
  34,4 m, a filo delle lesene);
- **stimato**: profondità del portico (6,0 ± 0,5 m: con questa i pilastri
  dipinti sulla parete di fondo cadono in asse con quelli veri), spessore dei
  pilastri, gradini, rientranza delle tende (0,2 e 0,1 m), sporgenza dei
  balconi, quanto la colonna sta fuori dal muro (tre quarti del diametro);
- **stimato, ± 0,4 m**: le aperture della parete di fondo. Stanno 6 m dietro
  il piano misurato e la fotografia le sposta: sono state riportate sul loro
  piano con la posizione della macchina (ricavata dalla stessa fotografia) e
  i pilastri le nascondono in parte. Il portale bugnato è nella prima campata
  da ovest (asse 4,9 m), la finestra con grata nella seconda (asse 10,1 m,
  mezzo metro a est dell'asse della campata), porte larghe 2,6 m nelle
  campate dalla terza alla sesta, una finestrella nella lunetta dalla seconda
  alla sesta. La settima campata non ha parete di fondo: è l'angolo da cui il
  portico gira sul Corso;
- **gradini**: cinque alzate in ogni arco, contate sulla fotografia.

**Gli altri lati di palazzo Garampi** (`front:left`, `front:right`,
`front:sides=like`):

- **fianco sul Corso** — misurato (± 0,5 m) su una fotografia di scorcio
  (Mister No, CC BY 3.0): la macchina è stata ricavata dalle finestre già
  misurate della facciata, e il piano del fianco da lì; la lunghezza che ne
  esce (20,6-21,6 m) torna con la mappa (20,7), le quote dei marcapiani entro
  mezzo metro. Tre archi larghi 3,45 · 4,6 · 4,7 m con gli assi a 3,7 · 9,5 ·
  15,95 m dallo spigolo, finestre sugli assi 3,65 · 9,85 · 16,6 (uguali a
  quelle della facciata), pluviali a 6,35 e 13,1;
- **il portico gira sul Corso**: si vede in tre fotografie, e il modello del
  terreno della Regione lo conferma (dentro il portico 5,0 m sul mare, nella
  settima campata 4,2). Il pavimento rialzato finisce fra la sesta e la
  settima campata, con una rampa di gradini; di lì si cammina a livello della
  strada per tutto il fianco e si esce da un arco nel vicolo dietro. Stimate:
  profondità del braccio (come davanti, 6 m) e larghezza dell'arco d'uscita;
- **testata verso l'Arengo** — un arco come quelli della facciata, il balcone
  che gira, una finestra con cimasa e una d'attico (± 0,4 m), dalle
  fotografie di Szeder László e karel291; stimati i gradini nell'arco;
- **tetto**: a padiglione sul contorno della mappa, come sull'ortofoto (colmo
  lungo la facciata, un braccio sul Corso). Dove il cornicione è misurato
  (`front:eaves`) e gira tutto attorno (`front:sides=like`), un tetto a
  padiglione gli sta sopra e lo passa di 7 cm, per la grondaia;
- **da fotografare**, lasciati muro liscio: il fianco verso l'Arengo oltre
  l'arco, la parete di fondo del braccio sul Corso, il retro e il cortile.

Non ci sono, e si sa: lo stemma sopra il portale, le lapidi (quella del
pilastro d'angolo in fondo al portico è una pietra liscia), i fanali, i fiori
ai balconi.

Un mattone di cui qualcuno ha scritto il colore (`building:material=brick`
con un `building:colour`) è posato in mattoni dipinti chiari che prendono
quella tinta (superficie `pale_brick`): il mattone fotografato è rosso, e una
tinta può solo scurirlo. Senza colore resta il mattone rosso fotografato.

## Prospetti misurati (edifici senza portico)

Un edificio lungo che la mappa disegna con un solo contorno (una stazione,
una scuola) si descrive in `correzioni.json` con ciò che si misura sul suo
fronte principale. Le distanze corrono **lungo quel fronte, dal suo capo
sinistro per chi lo guarda** (dal punto più a sinistra del contorno), e
valgono anche per il fronte opposto: una porta che attraversa l'edificio ha
un numero solo. Le altezze partono dal piede dei muri.

| Chiave | Che cosa dice |
| --- | --- |
| `elevation:direction` | dove guarda il fronte principale, in gradi da nord |
| `elevation:bodies` | i corpi, separati da `;`: `da-a:piani:cornice:cima[:tetto[:trabeazione[:cantonali]]]`. `cornice` è la cima della cornice, `cima` quella di ciò che ci sta sopra (attico, parapetto), `tetto` dove sta il tetto piano (senza: alla cornice), poi l'altezza della trabeazione (senza: 0,6 m) e la larghezza delle lesene a fasce agli spigoli (0: nessuna). È questa chiave ad accendere il resto |
| `elevation:front`, `elevation:back` | le aperture dei due fronti, separate da `;`: `tipo@asse:da-a x larghezza`, con tipo `arch` (finestra ad arco), `portal` (porta ad arco: fino a 2 m di luce ha le ante di legno sotto il vetro), `door` (porta in cornice con frontone), `window` (finestra in cornice). Più aperture uguali: `tipo@primo asse+passo*quante:…`. Per un'apertura ad arco `a` è la chiave |
| `elevation:pilasters` | le lesene a fasce dei due fronti: `asse x larghezza` (o `primo+passo*quante x larghezza`) |
| `elevation:quoins` | larghezza delle lesene agli spigoli, per i corpi che non la dicono |
| `elevation:plinth`, `elevation:plinth:colour` | altezza e colore dello zoccolo |
| `elevation:parapet:pitch` | distanza fra i pilastrini di attico e parapetto (senza: 3 m) |
| `elevation:clock` | l'orologio sul fronte principale: `asse:larghezza x altezza:quadrante` (l'altezza dell'edicola, dalla cornice) |
| `elevation:stone` | colore di lesene, mostre e cornici |

Il contorno è tagliato di traverso a ogni confine fra due corpi; ogni corpo
è un edificio con la sua altezza, il tetto piano e la parte di aperture che
gli cade dentro. Uno scalino del contorno più piccolo di mezzo metro è della
mappa, non dell'edificio: viene spianato, così un'apertura può stare
ovunque lungo il muro. Zoccolo, trabeazione, attico e parapetto girano su
**tutti** i muri del corpo che si vedono (anche sopra il tetto di un corpo
più basso); le aperture stanno solo sui due fronti: fianchi e testate, che
nessuno ha misurato, restano pieni. Dove un passaggio
(`tunnel=building_passage`) attraversa un corpo, i pezzi a terra tengono le
aperture che hanno ancora il loro muro e il pezzo sopra il passaggio resta
un muro pieno sotto la stessa cornice.

Un'apertura scritta male è lasciata fuori e le altre restano; misure che non
stanno insieme (un'apertura più alta del muro o dentro un'altra, una lesena
davanti a una finestra, un corpo fuori dal contorno) lasciano l'edificio
com'era, e il rapporto lo dice («prospetto che non entra nel suo edificio»).
Sono forme del generatore, non dati (`worldgen/src/elevation.rs`): ghiera
di 26 cm con chiave e imposte, vetrate a telaio di ferro con sopraluce a
raggiera, lesene a corsi di 46 cm, cornice in due aggetti, pilastrini di
50 cm, orologio senza numeri.

Il primo è il **fabbricato viaggiatori della stazione** (`way/223828285`):
quattordici corpi su 280 m. Misurati su una fotografia libera messa in scala
con l'ortofoto regionale a 20 cm (`data/regione/dettagli/stazione.jpg`): il
corpo centrale (tre arcate, porte, finestre, lesene, zoccolo, cornice,
attico, orologio) e i due collegamenti (cinque porte ad arco ciascuno); dei
padiglioni la campata verso il centro, il resto da una cartolina d'epoca e
per simmetria; le altezze degli altri corpi dal rilievo aereo. Sono **stime
da verificare sul posto**, e la nota accanto ai dati lo dice: le finestre
delle ali (mai viste su una foto libera), tutto il lato binari, le testate.
La mappa disegna il corpo centrale largo 19,0 m e l'ortofoto ne misura 19,8:
le larghezze al suo interno sono riportate alla mappa, le altezze sono vere.
Non ci sono il nome della stazione (la fascia è vuota) né i numeri
dell'orologio.

Un tetto su pali (`building=roof`) appoggiato a un muro non lo nasconde più:
sotto la pensilina del primo marciapiede il muro della stazione c'è.

## Binari, marciapiedi, pensiline

La mappa dice dove sono, non quanto sono alti. Dall'alto un marciapiede è
suolo, quindi la sua quota sta già nel **rilievo laser** del terreno
(`data/regione/terreno.json.gz`): il lettore la legge ogni 2 m lungo il
marciapiede, nel mezzo, dove nessun tetto lo copre (a più di 3 m da ogni
tetto), e sotto le pensiline va dritto da una quota vista all'altra
(`osm/src/railway.rs`). Quelle celle non contano come suolo, e il suolo vicino a
un binario prende la quota del binario (`osm/src/terrain.rs`, passi 1 e 7).

A Rimini (m sul mare): binari 2,65-2,75; marciapiedi 2-3, 4-5 e 6-7 a 3,43-3,50
nel tratto centrale, cioè 0,75 m sul pietrisco (i 55 cm sul ferro di oggi),
3,22-3,26 oltre le rampe verso Ancona (il marciapiede vecchio); marciapiede 1 a
3,15-3,18. Nessuno ha una quota scritta a mano: se il rilievo si aggiorna, si
aggiornano. Un marciapiede che nessuno ha visto sta 0,71 m sul suolo che ha
accanto (o `height`).

Ciò che si vede sui marciapiedi, dal bordo del binario verso l'interno: lastre
chiare (1 m), riga gialla (15 cm), fascia chiara (85 cm), poi lastre grigie. È
**misurato** sull'ortofoto a 20 cm (media di 40 m sui marciapiedi 4-5 e 6-7,
±0,1 m); sugli altri è lo stesso disegno, per **stima**.

Un `building=roof` con `roof:shape=pyramidal` è un **tendone** da dehors: telo su
quattro pali sottili, a punta nel mezzo (`height`, `roof:height`, `roof:colour`).

La **pensilina** di un marciapiede è un `building=roof` con, nelle correzioni:

| Chiave | Che cosa dice |
| --- | --- |
| `canopy:pier` | un pilastro: quanto è lungo nel verso della pensilina x quanto è spesso (`1.0x0.45`) |
| `canopy:pier:pitch` | da un pilastro all'altro, da mezzo a mezzo |
| `canopy:slab` | spessore del solaio al bordo |
| `canopy:beam` | la trave sulle teste dei pilastri: larga x alta; senza, i pilastri arrivano al solaio |
| `canopy:pier:colour` | il colore dei pilastri (senza: travertino) |
| `canopy:edge:colour` | il colore del bordo del solaio, dove una scossalina lo copre (senza: cemento) |
| `height` | la cima del solaio, dal suolo su cui sta (i binari, non il marciapiede) |

I pilastri stanno in fila nel mezzo del contorno. Senza `canopy:pier` una
tettoia resta un tetto su un palo per angolo.

Le stesse parole descrivono la pensilina di una fermata e lo sporto di un
capannone:

| Chiave | Che cosa dice |
| --- | --- |
| `canopy:pier:aside` | la fila non è nel mezzo: di quanti metri è spostata e verso quale bussola (`1.3@212`) |
| `canopy:pier:material=steel` | pali, trave e bracci d'acciaio verniciato (del colore di `canopy:pier:colour`) |
| `canopy:arm` | un braccio sopra ogni palo, da un bordo all'altro del tetto: largo x alto |
| `canopy:pier=no` | nessun palo: il tetto è appeso al muro, sui suoi bracci (`canopy:pier:pitch` dice ogni quanto) |
| `canopy:slope` | quanto scende per ogni metro e verso quale bussola (`0.36@32`); `height` è allora la cima nel mezzo |

### Il piazzale della stazione

Misurato sull'ortofoto a 20 cm raddrizzata lungo il fabbricato (±0,3 m) e
riscontrato su due foto di Aktron: in `correzioni.json` le aree
`nuovo/piazzale-stazione-*` (lastricato, campo di mattoni sotto i platani,
aiuole, asfalto fra i cordoli, spartitraffico, marciapiedi, anello dei
filobus) e in `pavimentazioni.json` il luogo `piazzale-della-stazione` (fasce
chiare, goccia di lastre bianche, guida scura, strisce, righe). I getti
d'acqua a raso (`fountain=splash_pad`) non sono una fontana: non hanno vasca e
ci si cammina sopra. Le due banchine del Metromare sono `pavimenti` alla quota
del rilievo laser, con le loro pensiline.

`sawn_slabs` è dipinta chiara quanto il lastricato del piazzale: dove le
lastre sono grigie (il Corso, la testa del ponte) le scurisce la tinta, come
per i cubetti.

## Teatri misurati

Un teatro dell'Ottocento non è una scatola: davanti un portico con due ordini
di colonne libere, dietro corpi di larghezza diversa uno in fila all'altro, e
una navata che esce dai tetti bassi col suo timpano. Il contorno della mappa
non lo dice. Se in `correzioni.json` c'è `playhouse:bodies`, l'edificio è
costruito dalle sue misure (`domain/src/playhouse.rs`,
`worldgen/src/playhouse/`) e **il contorno della mappa è sostituito** da quello
misurato: un edificio solo, col suo nome, chiuso su tutti i lati.

Le **profondità** si misurano dal filo del fronte (la faccia della
trabeazione) verso l'interno, le **quote** dal pavimento del portico. «Destra» e
«sinistra» sono quelle di chi guarda il fronte dalla piazza.

| Chiave | Che cosa dice |
| --- | --- |
| `playhouse:position`, `playhouse:direction` | il mezzo del fronte a terra (`latitudine;longitudine`) e dove guarda, in gradi da nord |
| `playhouse:floor` | `quota:gradini:pedata`: quanto il pavimento del portico sta sopra la piazza e la gradinata lungo tutto il fronte. L'edificio sta alla quota del terreno ai piedi del fronte (non alla media dei suoi muri) |
| `playhouse:bodies` | i corpi dal fronte al retro, separati da `;`: `fin dove x larghezza` e, dopo `:`, il colore del muro sopra il marcapiano se è stato ricostruito in un altro mattone. È questa chiave ad accendere tutto il resto |
| `playhouse:naves` | la navata, a tratti: `da-a x larghezza:gronda:colmo` |
| `playhouse:front` | `campate:primo asse:muro:spessore:fondo`: quante campate, quanto l'asse della prima colonna sta dallo spigolo, a che profondità sta il muro degli archi, quanto è spesso, a che profondità sta il fondo del portico |
| `playhouse:arches`, `playhouse:windows` | `luce:soglia:imposta` degli archi del portico e dei finestroni sopra, a tutto sesto |
| `playhouse:doors` | `larghezza x altezza` delle porte in fondo al portico, della porta centrale, e `raggio x imposta` della lunetta sopra ognuna, separate da `:` |
| `playhouse:lower`, `playhouse:upper` | i due ordini (ionico sotto, corinzio sopra): `diametro:piede:capitello:cima:cuneo:cornice:filo`, cioè il diametro e le quote dove poggia la base, comincia e finisce il capitello, finisce il cuneo di pietra sopra di esso, comincia e finisce la cornice. La cornice di sotto gira come marcapiano su tutto l'edificio, quella di sopra è la gronda |
| `playhouse:attic` | `arretramento:da:a` del muretto sopra la gronda del fronte |
| `playhouse:gable` | il timpano della navata sul fronte: `lunette:passo:raggio:chiave:quadrante:centro:figure` (diametro e quota dell'orologio, altezza delle figure di pietra; `0`: nessuna) |
| `playhouse:flanks` | `luce:imposta:davanzale:imposta di sopra` degli archi ciechi dei due fianchi |
| `playhouse:left`, `playhouse:right` | le campate di ogni fianco, separate da `;`: `profondità dell'asse:a terra:sopra`. A terra: `open` (l'arco in capo al portico, da cui si passa), `blank` (solo l'arco cieco), `window`, `small` (finestra piccola in alto), `door`, `door+small`. Sopra: `window`, `walled` (la mostra di una finestra murata), `blank` |
| `playhouse:rear` | il muro di dietro, a pezzi separati da `;`, coi posti in metri dal suo mezzo verso la destra di chi lo guarda: `door mezzo larghezza da:a`; `lunettes imposta raggio x x…`; `gable imposta raggio` (la lunetta nel timpano della navata); `windows da:a larghezza x x…` (`grated`: con la grata; `walled`: solo la sagoma, di intonaco); `band quota` (due ricorsi di mattoni); `pipe x` (pluviale). Senza, è un muro pieno |
| `playhouse:stone`, `playhouse:columns` | il colore della pietra e del mattone delle colonne (`building:colour`: quello dei muri) |

Un pezzo che non si legge, o misure che non stanno insieme (corpi che non si
seguono, un capitello sotto la sua base, archi più larghi della campata, una
navata più bassa dei muri, una campata a cavallo di due corpi, un arco aperto
che dà nel muro) lasciano l'edificio come lo disegna la mappa, e il rapporto
lo dice («teatro con misure che non stanno insieme»). Ciò che nessuno ha visto
**non si inventa**: l'arco resta cieco (`blank`), il retro senza
`playhouse:rear` è un muro pieno.

Sono forme del generatore, non dati: profili delle cornici, mensole ogni
60 cm, capitelli, volte a crociera del portico, telai dei finestroni, mostre
e grate delle finestre dei fianchi (1,05 m di luce), porte dei fianchi
(1,9 × 2,75 m), pluviali tra una campata e l'altra, pendenza dei tetti bassi
(quella di ogni tetto), orologio senza numeri, lira e animali alati generici.
Tutto ciò che è pietra scolpita è disegnato come marmo ma la sua materia è
pietra.

Il primo è il **teatro Amintore Galli** in piazza Cavour (`way/223836609`),
com'è oggi. **Misurato**: il fronte su una fotografia libera raddrizzata
(±1,5 %); il fianco verso piazza Malatesta su un'altra, del 2022, raddrizzata
sul piano del muro (±0,3 m) per l'avancorpo e le prime due campate della sala;
posizione, verso, lunghezza (84,3 m), corpi, navata e passo delle campate
sull'ortofoto regionale a 20 cm (±0,5 m). Una descrizione storica pubblicata
torna con le misure: 85,50 m di lunghezza (coi gradini), 32 m ai capi e 35 al
centro, portico largo 6 m; le sue altezze no, sono del progetto (35,2 m in
tutto, contro i 31,4 costruiti). **Stimato**: le quote della navata sopra sala e
palcoscenico (±1 m), le campate del palcoscenico, lo spessore del muro degli
archi, la porta centrale, gli sporti. Il fronte è disegnato in squadra: sull'
ortofoto è girato di circa 2° rispetto all'asse (mezzo metro ai due capi).

Tre cose da sapere:

- il **modello delle altezze del 2008** vede questo teatro **prima della
  ricostruzione** (2014-2018): buono per l'avancorpo, dietro i primi 37 m
  misura le rovine (11-14 m). Per sala e palcoscenico non va usato;
- il **contorno della mappa** è girato di 2,3° rispetto ai tetti e lungo due
  metri di troppo sul retro: da correggere su OpenStreetMap;
- **da fotografare**: il fianco verso via Poletti (nessuna foto libera; le
  finestre in alto e quattro in basso si contano sull'ortofoto, il resto è
  cieco), il fianco del palcoscenico. Il **retro** su piazza Malatesta è
  misurato su una fotografia dell'autore presa quasi in asse (±0,2 m; scala dai
  32 m del corpo): tre lunette, ventiquattro finestrelle vere e sedici
  solo intonacate, il portone delle scene, fasce e pluviali. Lì la gronda viene
  20,7 m sopra il pavimento del portico, un metro meno di quella presa dal
  fronte: qui è una sola per tutto l'edificio. Mancano, e si sa: le lettere
  dell'iscrizione (al loro posto una tabella liscia), la terrazza con gli
  impianti dietro l'attico, i bracieri e le lanterne del portico, la rampa
  verso il Podestà, lo stemma e i rilievi delle figure sul timpano.

## Logge e mercati coperti misurati

Una loggia aperta su tutti i lati (la **vecchia Pescheria**, `way/223830514`)
sulla mappa è un blocco chiuso. Con le chiavi `loggia:*` diventa ciò che è:
due file di pilastri sotto un tetto a capriate, dietro un fronte ad arco di
trionfo che può essere **più largo della loggia** e scavalcare i vicoli ai
lati. Il contorno della mappa è sostituito da quello misurato. Quote dal suolo
ai piedi del fronte; numeri separati da `:`; ascisse dal mezzo.

| Chiave | Che cosa dice |
| --- | --- |
| `loggia:hall` | `lunghezza:mezza larghezza fuori:muro:archi per lato:pilastro:muro pieno ai capi`. È questa chiave ad accendere il resto; la luce degli archi viene da sé |
| `loggia:position` | il mezzo del fronte a terra, `lat;lon` |
| `loggia:direction` | `dove guarda il fronte:dove va la loggia`, gradi da nord: il fronte può essere un po' sghembo |
| `loggia:front` | `mezza larghezza:spessore:mezza larghezza della parte avanzata:di quanto avanza` |
| `loggia:order` | le due lesene: `da:a:sporgenza` |
| `loggia:arch`, `loggia:arch:sides` | arco di mezzo `raggio:imposta`; archi laterali `asse:raggio:imposta` |
| `loggia:rear` | l'arcone in fondo: `raggio:imposta:spessore del muro` |
| `loggia:heights` | `cima delle imposte:capitello da:a:cornice del fronte da:a:colmo` |
| `loggia:eaves` | la cornice di fianchi e retro, `da:a`, se è più bassa di quella del fronte |
| `loggia:attic` | `cornice dell'attico da:a:cima del timpano curvo` |
| `loggia:counters` | i banchi, se ci sono: `da:a:altezza verso il muro:verso il corridoio:distanza dai capi:varco a metà` (0: nessuno) |
| `loggia:stone` | colore di banchi, pavimento e conche |
| `loggia:bricks` | colore dei mattoni della loggia dietro il fronte, se non è quello del fronte (`building:colour`) |

Ciò che non si legge, o che non sta insieme (archi che non entrano, banchi
senza corridoio, un arco nella cornice), lascia il blocco della mappa e il
rapporto lo dice («loggia con misure che non stanno insieme»). Nel nucleo:
`Loggia` (`domain/src/loggia.rs`). La sua lista `stands()` — pilastri, banchi,
conche, paracarri — è la stessa per chi disegna (`worldgen/src/loggia/`) e per
chi cammina (`floor/loggia.rs`); il pavimento segue il suolo, senza gradini.

Lo **sporco** dei muri è una `patina` come le altre («Superfici vissute»):
umido al piede, colature e nero sotto le cornici, macchie sul fastigio, mattoni
di toni diversi, dove le fotografie li mostrano. Il pavimento nero e giallo
lungo le canalette, il muschio e la ruggine nelle conche e le erbe sulle cornici
sono della loggia sola (`loggia/paving.rs`, `furniture.rs`, `weeds.rs`). Quanto
è scuro e dove comincia ogni macchia è una stima.

Sono forme del generatore, non dati: profili delle cornici, volute e lapide
(liscia) del fronte, capriate (una per pilastro), lastre a 45°, fontanelle
negli angoli col loro delfino (un animale qualunque), paracarri dietro.

Che cosa della Pescheria è misurato e che cosa è stima è scritto nella nota
accanto ai dati; le fotografie in `docs/CREDITI.md`.

## Superfici vissute

Ciò che il tempo ha lasciato su un muro si scrive **dove una fotografia lo
mostra** (ADR 0021). La parola è `patina` per ciò che si è **visto**,
`patina:stima` per ciò che è stimato; vale sulle case di un isolato (`case`) e
su ogni elemento della mappa. La fotografia si dice nella `_nota`.

```json
"patina": "colature 0.6 giu=0.8 sotto=davanzali verso=sinistra da=4-5.2; umido 0.5 alto=0.9",
"patina:stima": "macchie 0.15"
```

I segni sono separati da `;`, nell'ordine in cui si posano (l'ultimo sta
sopra). Ognuno: **che cosa**, **quanto** (da 0 a 1) e poi ciò che si sa.

| Che cosa | Come viene | Le sue misure |
| --- | --- | --- |
| `colature` | strisce scure sotto tutto ciò che sporge, fino alla sporgenza seguente | `giu=0.8`: fin dove scendono |
| `nero` | la crosta fitta appena sotto le sporgenze, dove non piove; scurisce anche il loro sopra e il loro sotto | `giu=0.25` |
| `umido` | sale dal suolo con un orlo irregolare | `alto=1` |
| `verde` | alghe e muschio al piede | `alto=0.4` |
| `sale` | il bianco che l'umido lascia quando si asciuga | `alto=1.5` |
| `macchie` | chiazze e punti sparsi | |
| `scrostato` | la pittura che viene via a scaglie; `sotto=mattone`: è caduto l'intonaco, a chiazze più grandi, e si vedono i mattoni; in una fascia bassa fra due marcapiani (`da=3.9-4.75`) le chiazze stanno nella fascia, una accanto all'altra | |
| `riprese` | mattoni rossi, gialli, sbiancati e bruciati fra gli altri, a gruppi; solo sul mattone chiaro (`building:material=brick` con un colore) | |

Le altre parole:

- `da=4-5.2`: fra quali quote dal suolo; per ciò che cola è la quota della
  sporgenza, per ciò che sale il punto da cui parte (`da=0.5-3` parte da mezzo
  metro). Il primo numero può essere sotto zero: su un ponte il suolo è quello
  delle rive, e `da=-9-9` prende tutta la faccia fino all'acqua;
- `sotto=davanzali` (sporgenze fino a 2,5 m: davanzali e cimase) o
  `sotto=cornici` (più lunghe: marcapiani, cornici, gronde). Senza, tutte;
- `su=mattone` (o `intonaco`, `pietra`, `marmo`): solo su ciò che è fatto di
  quello (la materia, `docs/MATERIALI.md`): i pilastri di mattoni e non i
  paracarri accanto;
- `verso=143`: solo i muri che guardano da quella parte (gradi da nord, entro
  45°); per una casa anche `fronte`, `destra`, `sinistra`, `retro`;
- `#8f8b80`: la tinta, se non è la solita. Per `scrostato` è il colore di ciò
  che si vede sotto;
- `terra`: sta su ciò che si calpesta e non sui muri (solo `macchie`).

**Dove cola lo decide la forma**: il generatore cerca gli spigoli bassi di ciò
che sporge almeno 3 cm e sta almeno 35 cm sopra il suolo. Una fascia dipinta a
filo non cola: se nella foto cola, sporge, e va scritta (`fasce`, `cimasa`).

**Un pezzo di suolo**: un contorno (della mappa, o `nuovo/…` coi suoi `punti`)
che non è un edificio, un muro o un monumento porta la sua patina su tutto ciò
che gli sta dentro: il muro di una sponda, il lastricato di una piazza. Lì le
quote sono **sul mare**: `"verde 0.7 da=0.2-9 alto=0.6"` comincia a pelo
d'acqua. Il contorno si disegna stretto attorno a ciò che si vuole sporcare.

Una parola che non si capisce lascia pulita la superficie (o fuori la casa) e
il rapporto dice quale. Quanti segni sono visti e quanti stimati lo scrive
`rimini-tools check`. Nel nucleo: `Patina` (`domain/src/patina.rs`); si legge in
`osm/src/patina.rs`, si stende in `worldgen/src/patina.rs`.

Si giudica in scena, al sole e in ombra, contro la fotografia: la forza giusta
di solito è più bassa di quella che si scriverebbe. Le tinte sono luce
(lineare) moltiplicata; la pagina e il gioco le mescolano in modo un po'
diverso (ADR 0021).

## Chiese a pianta centrale misurate

Una chiesa che è una sala a molti lati con la lanterna, un avancorpo e due ali
basse (San Francesco di Paola in piazza Tre Martiri) si scrive tutta insieme,
sotto il suo elemento: prende il posto di ciò che la mappa disegna, contorno
compreso. Ascisse `x` lungo il fronte, positive a destra di chi lo guarda; `z`
verso di lui; quote dal suolo ai piedi del fronte.

| Chiave | Che cosa dice |
| --- | --- |
| `church:position`, `church:direction` | il mezzo del fronte (`latitudine;longitudine`) e verso dove guarda, in gradi da nord |
| `church:walls` | gli spigoli della sala `x,z; x,z; …`, dal capo sinistro del fronte girando dietro fino al destro (da 6 a 12) |
| `church:heights` | otto quote separate da `:`: fregio, gronda, fine del tetto, ballatoio della lanterna, testa dei vetri, gronda della lanterna, punta, croce |
| `church:lantern` | `x:z:vetri:ballatoio`: il suo mezzo, e quanto ne distano i vetri e la ringhiera |
| `church:rose` | `x:quota:vetro:ghiera`: il rosone e i suoi due raggi |
| `church:porch` | `da:a:sporge:altezza`: l'avancorpo con le porte |
| `church:wings` | `sinistra:destra:muro:tetto`: fin dove arrivano le ali, quanto sono alte, dove il tetto tocca la sala |
| `church:stone`, `church:copper` | i colori della pietra e del rame |

Se manca una misura, o non stanno insieme, resta l'edificio della mappa e il
rapporto dice «chiesa con misure che non stanno insieme». Nel nucleo: `Church`
(`domain/src/church.rs`); si disegna in `worldgen/src/church/`. Scritte,
stemmi e figure non si disegnano: scudo liscio, mattonelle senza figura.

## Una chiesa rivestita e rimasta a metà

Una chiesa lunga di mattoni che qualcuno ha avvolto nella pietra senza finire
(il Tempio Malatestiano) si scrive tutta insieme sotto il suo elemento:
facciata a tre archi con quattro semicolonne, fianchi ad arcate, la chiesa
vecchia dietro con abside e campanile, ciò che sopra la cornice è rimasto a
metà. Prende il posto di ciò che la mappa disegna, contorno compreso. Ascisse
`x` lungo la facciata, positive a destra di chi la guarda; `z` verso di lui;
quote dal lastricato ai piedi della facciata. Più numeri si separano con `:`.

| Chiave | Che cosa dice |
| --- | --- |
| `basilica:position`, `basilica:direction` | il mezzo del muro della facciata (`latitudine;longitudine`) e verso dove guarda, in gradi da nord |
| `basilica:shell` | mezza larghezza, lunghezza dei fianchi, quanto sporge lo zoccolo davanti e di lato, mezzo varco fra i suoi due capi, quanto è indietro il muro della porta |
| `basilica:columns` | i quattro assi delle semicolonne e il loro raggio |
| `basilica:arches` | i tre archi, separati da `;`: `asse:raggio:ghiera:imposta della curva` |
| `basilica:flank` | dove comincia il primo arco del fianco, luce, passo, quanti, profondità dei pilastri, ghiera, imposta della curva |
| `basilica:old` | la chiesa vecchia: mezza larghezza, dove finisce il tetto alto, dove finisce tutto, raggio dell'abside |
| `basilica:heights` | zoccolo, imposte, le quattro quote della trabeazione, gronda e colmo, gronde e colmo dei tetti bassi in fondo |
| `basilica:unfinished` | sopra la cornice: quota bassa delle falde, dove finiscono e a che quota, i due monconi, il timpano di mattoni (quanto è indietro, cima, pendenza) |
| `basilica:bell` | il campanile: `x:z:lato` e otto quote (marcapiano, davanzale, chiave, cornice, tamburo, cupola, punta, croce) |
| `basilica:stone`, `basilica:brick` | i colori della pietra e del mattone vecchio |

Se manca una misura, o non stanno insieme, resta l'edificio della mappa e il
rapporto dice «chiesa rivestita con misure che non stanno insieme». Nel nucleo:
`Basilica` (`domain/src/basilica.rs`); si disegna in `worldgen/src/basilica/`
concio per concio (corsi letti sulle fotografie, nessun muro ripetuto) e con
gli intagli di `Surface::Carving` (`docs/MATERIALI.md`). Il fianco destro
finisce a scaletta contro il mattone come nel vero (`ending.rs`). Iscrizioni,
stemmi, iniziali e volti sono segni, scudi vuoti e rose.

**Un piano più basso della strada** (un sagrato con due gradini) si scrive con
le `banchine` (sotto, «Le banchine basse»), anche lontano dall'acqua: tanti
piani accostati, ognuno con le sue quote; dove due non sono alla stessa quota
nasce il gradino. Le `lastre_segate` di una banchina si posano una per una
(`worldgen/src/ground/flags.rs`); `due_toni` sono cubetti grigi e chiari. Un paracarro grosso si dice con `bollard:diameter`.

## Ponti antichi misurati

Un ponte antico (`man_made=bridge` con `historic`) ha di suo tante arcate
uguali quante ne dice `bridge:spans`. Se in `correzioni.json` c'è
`bridge:spans:width`, le arcate sono quelle misurate, una per una, e sul ponte
compare in rilievo ciò che vi è scolpito. Le misure si leggono **lungo il
ponte nel verso di `bridge:direction`**, in metri dal primo capo della strada
che ci passa sopra, e **dal piano stradale in giù**:

| Chiave | Che cosa dice |
| --- | --- |
| `bridge:direction` | verso in cui si leggono le misure, in gradi da nord (senza: il verso in cui è disegnata la strada) |
| `width` | larghezza tra i parapetti (carreggiata e marciapiedi) |
| `bridge:abutment` | dal primo capo a dove si apre la prima arcata, sull'asse |
| `bridge:spans:width` | luce di ogni arcata, separate da `;`: è questa chiave ad accendere tutto il resto |
| `bridge:piers:width` | spessore di ogni pila tra due arcate (una in meno delle arcate) |
| `bridge:spans:crown` | quanto sta sotto il piano stradale la chiave di ogni arcata |
| `bridge:spans:rise` | freccia di ogni arcata, dall'imposta alla chiave (l'arco è mezzo ovale: a tutto sesto se la freccia è metà della luce) |
| `bridge:skew` | di quanti gradi le pile sono girate in senso orario, viste dall'alto, rispetto alla perpendicolare al ponte |
| `bridge:roadway:ele` | quote sul mare del piano stradale, a distanze uguali da un capo all'altro (una sola: ponte in piano). Entrano nel terreno: lì si cammina |
| `bridge:parapet` | parapetto: `altezza x spessore` |
| `bridge:parapet:raised` | il tratto più alto con le lastre dell'iscrizione: `da-a x altezza` |
| `bridge:sidewalk` | marciapiedi ai piedi dei parapetti: `larghezza x altezza` |
| `bridge:cornice`, `bridge:cornice:pitch` | cornice sotto il parapetto: `sporgenza x altezza` (dal piano stradale al piede delle mensole) e passo delle mensole |
| `bridge:aedicules`, `bridge:aedicules:top` | edicola cieca su ogni pila: `larghezza x altezza`, e quanto sta sotto il piano stradale la punta del timpano |
| `bridge:archivolt` | spessore della ghiera di conci attorno a ogni arco |
| `bridge:cutwaters`, `bridge:cutwaters:side` | speroni ai piedi delle pile: `lunghezza x quanto sta sotto il piano stradale la loro cima`, e da che parte (`left` o `right`, camminando nel verso di lettura) |
| `bridge:cutwaters:ruins` | gli speroni rimasti, in rovina: `pila x quanto sta sotto il piano la cima`, separati da `;`, la prima pila è 1; senza, stanno in piedi tutti |
| `bridge:parapet:paleness:left`, `…:right` | quanto è rimasto chiaro ciascun parapetto, a tratti uguali dal primo capo (`0.9;0.4;1`): 1 pietra pulita, verso 0 crosta nera; letto su una fotografia |
| `bridge:parapet:broken:left` (o `:right`) | da dove a dove le lastre del parapetto rialzato sono rotte e mostrano la malta: `27.9-31.4`, in metri dal primo capo |

Le pile girate spostano le arcate sulle due facce del ponte: la luce è quella
sull'asse. Misure che non stanno insieme (arcate più lunghe del ponte, cornice
che scende negli archi, edicole più larghe di una pila) non fermano niente: il
ponte resta con le arcate uguali e il rapporto lo dice («ponte con misure che
non stanno insieme»). Un ponte misurato è disegnato liscio nel bianco caldo
della pietra d'Istria: la pietra che abbiamo è un bugnato beige che nasconde
ogni rilievo, e una tinta può solo scurirlo.

Il primo è il **ponte di Tiberio**. Da testi pubblicati: lungo 62,6 m tra le
spalle, largo 8,6 m, arcata centrale di 10,6 m (Wikipedia in inglese; 10,70 m
secondo Art Bonus, citato da Wikipedia in italiano), carreggiata di 4,80 m
tra marciapiedi di 0,60 m (Wikipedia in italiano), cinque arcate diverse,
pile oblique (circa 102° rispetto all'asse, cioè 12° dalla perpendicolare:
lo dice un sito divulgativo senza fonte, e la fotografia lo conferma),
edicole profonde 20 cm (Rimondini 2014, citato da Wikipedia in inglese). Altre fonti danno numeri diversi
(«oltre 70 m» il catalogo regionale e 74 m Wikipedia in italiano: contano
anche la spalla e la rampa; luci «da 7,14 a 8,17 m» Structurae, che non
tornano con l'arcata centrale): non li abbiamo adottati. Tutto il resto è
misurato su una fotografia libera del prospetto a valle (vedi
`docs/CREDITI.md`): il passo delle mensole della cornice dà la scala punto
per punto, le due misure pubblicate la fissano (62,6 m e 10,6 m tornano
insieme entro l'1%), l'ortofoto regionale a 20 cm
(`data/regione/dettagli/ponte-di-tiberio.jpg`) dà dove comincia e quanto è
largo. Le quote del piano stradale vengono dal rilievo laser della Regione ai
due capi e, sulle arcate, dalla fotografia e dal modello delle superfici del
2008. Sono **stime**, e lo dice la nota accanto ai numeri: spessore del
parapetto, sporgenze, ghiera degli archi, speroni. La scheda completa, con
ciò che non si può ricostruire, è consegnata a parte
(`ponte-di-tiberio.md`).

Riletto il 30 dicembre 2026 contro le fonti, e corretto:

- **posto**: sull'ortofoto a 20 cm (diciassette fasce di 4 m) il mezzo del
  ponte sta 1,9 m più a valle della mappa al capo verso la città e 1,5 verso
  il Borgo (±0,2); il database topografico dà 2,5 e 1,5. Spostato intero coi
  `punti`, con la strada che ci passa: le misure lungo il ponte non cambiano.
  Larghezza: 8,3-8,6 m nelle due fonti, 8,6 nel gioco. Va corretto su
  OpenStreetMap;
- **arcate**: la scheda Art Bonus dà la minore a 8,30 m e la maggiore a
  10,70. L'ultima, letta 7,9 ±0,5 sulla foto, è ora 8,3, la centrale 10,7, e
  le pile si stringono di conseguenza (l'ultima da 4,4 a 4,1, dentro l'errore
  della foto);
- **marciapiedi**: «ca. 30 cm» (Art Bonus), non 25. Qui 28: un passo sale fino
  a 30, e il piano del ponte non è mai del tutto piano.

### I ponti d'oggi, impalcato intero

Un ponte che la mappa disegna come contorno (`man_made=bridge`, senza
`historic`) è **un impalcato solo**: lungo e largo quanto il contorno. Lo porta
la strada più larga che ci passa; piste e marciapiedi, che la mappa segna come
ponti a parte, gli stanno sopra. `bridge:roadway:ele` ne dà la quota (da sud a
nord, a distanze uguali), `bridge:spans` le campate, se qualcuno le ha contate.
Contorni dal database topografico: **ponte dei Mille** (44,6 × 17,3 m; quello
della mappa era 52,5 e spostato di mezzo metro) e **ponte della Resistenza**
(44,7 × 14,6). Prima erano tre solette coi vuoti in mezzo. STIME: soletta di
0,8 m, parapetti pieni di 1 m, posto delle pile.

**Davanti alla testa** di un ponte con la quota scritta (d'oggi o antico) il
suolo va dalla quota del capo a quella della strada in **20 m, in un piano
solo**, largo quanto il ponte più 4 m per parte e sfumato in altri 10: strada,
marciapiedi, ciclabile, isola scendono insieme (`Roadway::approach`,
`osm/src/terrain.rs`). La quota della strada è il laser in fondo ai 20 m. Sotto
l'impalcato e sulla scarpata di una riva il laser non vede la città (interpola
fra riva e acqua): quelle celle non contano, né qui né accanto a una banchina.
Prima la testa del ponte dei Mille era una conca di due metri e mezzo. Dove una
riva passa sotto un ponte d'oggi, il suo muro si ferma sotto la carreggiata
(`ground/quays.rs`, `bank_top`): era una riga di pietra di traverso all'asfalto.

## Porte romane misurate

Una porta (`historic=city_gate`) è di suo un muro con un fornice: larga
`width`, alta `height`, con la luce di `maxwidth:physical` e la chiave a
`maxheight:physical`. Se nelle correzioni c'è `arch:columns`, è costruita
**com'è oggi**, pezzo per pezzo (`worldgen/src/gate.rs`). Le misure si leggono
**da fuori città**: `x` dall'asse del fornice, positivo verso destra; quote
dal selciato al piede dei piedritti; `height` è la cima del muro, cioè il
davanzale dei merli.

| Chiave | Che cosa dice |
| --- | --- |
| `arch:position`, `direction` | dove sta il centro del fornice (`latitudine;longitudine`) e dove guarda la faccia esterna, in gradi da nord: servono quando la mappa disegna come contorno qualcos'altro (a Rimini i resti attorno all'arco) |
| `arch:depth` | lo spessore (senza: quello del contorno) |
| `arch:columns` | `asse:diametro:base:capitello:scanalature`: le semicolonne ai lati del fornice (le scanalature sono quelle della metà in vista). È questa chiave ad accendere tutto il resto |
| `arch:podium` | `altezza:cimasa:sporto`: lo zoccolo su cui stanno piedritti e colonne |
| `arch:entablature` | `piede:architrave:fregio:cima:sporto`: le quote della trabeazione e quanto sporge la cornice |
| `arch:pediment` | `mezza base:punta` del timpano |
| `arch:shields` | `asse:quota:raggio` dei clipei nei pennacchi (facoltativa) |
| `arch:archivolt`, `arch:keystone`, `arch:impost` | larghezza della ghiera; `larghezza:altezza` del blocco in chiave; `cima:spessore` dell'imposta |
| `arch:crown` | `da dove:larghezza in cima:arretramento fuori:arretramento dentro`: i fianchi rientrano da una quota fino alla larghezza del davanzale; i mattoni della cima stanno dietro il filo della pietra (fuori con una risega, dentro inclinandosi) |
| `arch:battlements` | `quanti:cima:larghezza:intaglio`: merli a coda di rondine (intaglio 0: quadri), profondi quanto il muro di cima |
| `arch:outer`, `arch:inner` | per ogni faccia `pietra:whole` oppure `pietra:quota`: fin dove arriva la pietra su tutta la larghezza (sopra, fuori dalla trabeazione e dal timpano, mattoni) e se le colonne sono intere (coi capitelli e la trabeazione che avanza sopra di loro) o mozze a quella quota (la trabeazione resta solo sopra il fornice) |
| `arch:outer:slabs`, `arch:inner:slabs` | lastre di pietra nei mattoni, separate da `;`: `sinistra:destra:piede:cima` (senza scritte) |
| `arch:wall:left`, `arch:wall:right` | il moncone delle mura a quel capo: `arretramento:spessore:` e i tratti della sua cima dall'arco in fuori, `lunghezza@altezza` separati da virgole |
| `arch:wall:left:arch`, `…:ruin` | l'arco cieco nel moncone, sul lato verso la città (`da:a:imposta:chiave`); il rudere oltre la sua fine, che scende a terra (`lunghezza:altezza`) |
| `arch:remains` | resti bassi a terra davanti alla faccia esterna, separati da `;`: `sinistra:destra:da:a:altezza` (`da`, `a`: metri dalla faccia in fuori) |

Misure che non stanno insieme (colonne nel fornice, trabeazione sotto la
chiave, merli che si toccano, un moncone più alto della porta) o un pezzo che
non si legge non tolgono la porta: resta il muro col fornice, e il rapporto lo
dice («porta con misure che non stanno insieme»). Clipei e blocco in chiave
sono rilievi generici, mai ritratti; le lastre non portano testo. Monconi e
resti fermano chi cammina; sotto il fornice si passa.

### Una porta pietra per pietra

Se nelle correzioni c'è anche `arch:outer:pieces`, ciò che si costruisce sono i
**pezzi** letti sulle fotografie (`domain/src/ruin.rs`, `worldgen/src/gate/`,
ADR 0027); le misure di sopra restano per ciò che i pezzi non dicono (assi e
quote delle modanature, podio, clipei). Tutto si legge **da fuori città**, anche
la faccia di dentro: `x` dall'asse, positivo verso destra, quote dal selciato.

| Chiave | Che cosa dice |
| --- | --- |
| `arch:outer:pieces`, `arch:inner:pieces` | i pezzi di una faccia, separati da `;`: `che cosa:davanti:dietro:tono:calore@x:y,x:y,…`. *Davanti* e *dietro* sono metri fuori dalla faccia (negativi: dentro). Il tono è quanto è chiaro rispetto alla media di ciò di cui è fatto, il calore quanto è più rosso |
| che cosa | `stone` (concio squadrato), `broken` (ha perso la faccia), `mortar` (la malta scura dietro ai conci), `brick`, `core` (il nucleo di mattoni che ha perso la faccia), `ring` (spicchio di un arco di mattoni di coltello: quattro spigoli), `rubble` (nucleo a sacco), `sandstone` (grandi blocchi gialli), `turf` (terra con l'erba sopra), `hole` (un foro, una pietra che manca) |
| `arch:masses` | ciò che sta in piedi da solo, con le stesse parole: mura, merli, contrafforti, massi a terra. *Davanti* e *dietro* si misurano dalla faccia esterna |
| `arch:outer:ring`, `arch:inner:ring` | i conci della ghiera: `fino a:carved|worn:tono:calore`, in gradi dal piede sinistro (visto da fuori) a 180 |
| `arch:outer:architrave`, `…:cornice`, `…:raking` | i tratti in cui la modanatura corre ancora: `da:a`, o `da:a:sporto` dove avanza sopra una colonna. `raking` è la cornice del timpano |
| `arch:outer:column:left`, `…:right` | i rocchi della colonna, dal podio in su: `fin dove:stato`, con stato `base`, `stump` (base ridotta a un moncone), `fluted`, `worn`, `rough`, `capital`, `worn_capital` |
| `arch:outer:bricks`, `arch:inner:bricks` | il colore dei mattoni letto in un punto: `x:y:tono:calore`; fra un punto e l'altro scorre. Vale per la faccia e per le mura accanto, dal loro lato |
| `arch:outer:tufts`, `arch:inner:tufts` | ciò che cresce nei giunti: `x:y:sporgenza:larghezza`, con `:dry` se è secco |
| `arch:outer:bare`, `arch:inner:bare` | dove il podio non c'è più: `left`, `right`, `both` |

Un pezzo che non si legge, o un contorno che si incrocia, lasciano il muro col
fornice, e il rapporto lo dice. Ogni massa ferma chi cammina alla sua altezza,
tratto per tratto; ciò che comincia sopra i due metri o finisce sotto i 35 cm no.

L'**Arco d'Augusto** (`way/1081796634`). Le misure vengono da quattro fotografie
dell'autore, dei suoi familiari e amici (non sono nella repo), due per faccia,
risolte insieme con 70 punti: scarto un punto dell'immagine, 2-4 cm sulle facce,
± 10 cm in profondità; scala dalla luce pubblicata dal Comune (8,84 m) e dallo
spessore (4,10). Risultano il davanzale dei merli a 17,5 m (come i libri; il
primo giro diceva 17,2), le punte a 19,0, la chiave a 10,15, la larghezza al
piede 15,2. Il primo giro sbagliava due cose lette dall'ortofoto: l'attico **non**
sta 0,9 m dietro la pietra ma 0,24 fuori e 0,12 dentro, e i merli sono **due
file**, una per faccia, spesse circa 40 cm, non blocchi pieni. Le due facce sono
diverse e sono come sono oggi:

- **verso Roma** (guarda a 143,7°): colonne intere, quella di sinistra
  consumata e col capitello senza foglie, quella di destra buona; architrave
  spezzato (restano sette tratti su dodici metri), chiave mutila, cornice di
  destra rotta, podio di destra ridotto a massi;
- **verso la città**: fusti mozzi a 8,1 e 8,3 m, mattoni sopra i 9,6-9,9, pietre
  dell'attico murate a caso, spalla di nord-est senza pietra e senza podio al
  piede (si vede il nucleo di mattoni).

Le **mura**: a sud-ovest un muro di 0,95 m alto 9,4, con la tacca e l'arco cieco su
tutte e due le facce, e oltre il nucleo a sacco sopra una base di mattoni nuova;
a nord-est due fogli affiancati (quello di dentro alto 10), un vano buio di mezzo
metro e un altro corpo che scende a scarpa. ± 0,15 m in lungo, ± 0,3 in
profondità. **Stime**, dette nella nota: spessore dei merli (± 0,1), piano fra le
due file, pietre dell'intradosso e dei fianchi, spessore dei fogli delle mura dove
non si vede, massi a terra (± 0,3), sporti delle modanature. Il rampicante di una
delle fotografie non c'è: in quella più recente è stato tolto. Il contorno della
mappa resta sbagliato (l'arco sta 4,4 m più a nord-ovest) e va corretto su
OpenStreetMap.

### Un arco di soli conci

Una porta che ha perso il muro attorno (`arch:blocks:outer`) è fatta dei suoi
conci, uno per uno, come sono oggi (`domain/src/blockwork.rs`,
`worldgen/src/blockwork.rs`). `arch:position`, `direction`, `arch:depth`,
`width`, `height`, `maxwidth:physical`, `maxheight:physical` valgono come
sopra; i conci si misurano **da fuori città**, `x` dall'asse del fornice.

| Chiave | Che cosa dice |
| --- | --- |
| `arch:blocks:outer`, `arch:blocks:inner` | i conci delle due facce (tutte e due viste da fuori), separati da `;`: quattro spigoli `x:quota:tono` separati da virgole, poi `@calore`. Il tono è quanto la pietra è chiara verso quello spigolo rispetto alla media della porta (0,5 una crosta nera, 1,5 pietra pulita), il calore quanto è più rossa (o più grigia) della media |
| `arch:slabs` | i lastroni della strada antica nel fornice, separati da `;`: gli spigoli `x:fuori` separati da virgole, poi `@altezza:pendenza x:pendenza fuori:tono:calore`. `fuori` va dal mezzo dello spessore verso fuori città; l'altezza è dal suolo sotto il mezzo del lastrone, le pendenze in metri per metro (al più 0,08). Ognuno è una pietra sola, col suo verso, i bordi tondi e l'erba nei giunti, e si cammina sopra |
| `arch:guards` | sassi a terra al piede delle spalle, separati da `;`: `sinistra:destra:da:a:altezza` (`da`, `a`: metri verso fuori dal mezzo dello spessore) |

Un concio che sta nel fornice, sopra un altro o senza quattro spigoli in
ordine, o una spalla che non tocca terra, lasciano il muro col fornice, e il
rapporto lo dice. Annerimenti e pietra pulita stanno dove li mostra la
fotografia. La superficie è `sandstone`, dipinta apposta. Ferma chi cammina
ogni gradone delle spalle alla sua altezza; sotto il fornice si passa.

Fra i conci, dietro la faccia, c'è un cuore di malta che riempie ogni
fessura larga fino a 20 cm: di più è una pietra che manca. La crosta nera ha un
bordo ed è diversa su ogni concio: sta dove il tono scende sotto 0,6 circa.

**Porta Montanara** (`way/236512154`): 83 conci per faccia, da fotografie
dell'autore e di Sailko calcolate insieme (scarto 3 cm); scala dalla luce, 3,45 m.
La mappa la disegna 2,5 m fuori posto, girata di 3,5 gradi e spessa quasi il
doppio: va corretta su OpenStreetMap.

### Un campanile come lo si vede

Una torre `tower:type=bell_tower` di cui si sa com'è (`tower:look:*`) ha la
cella aperta su quattro lati con le campane, le feritoie, il quadrante alla sua
altezza, il blocco di pietra in cima e la croce
(`domain/src/clock_tower/look.rs`, `worldgen/src/bell_tower.rs`). Le quote di
`height`, `tower:belfry:height` e `roof:height` valgono come sempre: il fusto
finisce al davanzale della cella, la cella in cima al cornicione.

| Chiave | Che cosa dice |
| --- | --- |
| `tower:look:arch` | `larghezza x chiave`: l'arco della cella (tondo). Senza, il resto non si legge |
| `tower:look:dial` | `altezza x raggio` del quadrante, sulla faccia che guarda dove dice `direction`. **Senza, il quadrante sta a metà del fusto**: dietro il tetto di una navata non si vede |
| `tower:look:slits` | le feritoie su quella faccia, `altezza x larghezza x alta`, separate da `;` |
| `tower:look:cap` | quanto è largo il blocco in cima (alto `roof:height`) |
| `tower:look:cross` | quanto è alta la croce |

Un muro può portare un **arcone cieco** di pietra (`muri`):
`arcone@asse:da-a x larghezza fascia=0.48 ghiera=0.38 #colore`: la fascia tutta
attorno, il muro di pietra dentro, tagliato attorno alle sue aperture, e la
ghiera della finestra tonda che c'è dentro.

### Mura vecchie e terrapieni

Un muro di sostegno sono **due terrazze** (vedi «Le banchine basse») che hanno
in comune la linea del muro, una bassa e una alta: il muro è il salto fra le
due. Il loro bordo lontano ha `"quote": "suolo"` e segue il reticolo della
città piega per piega; in una lista di quote, `null` vuol dire lo stesso per
quella stazione. `"muro": "old_brick #a98976"` è mattone vecchio, `"erba": 2`
quanti ciuffi ogni dieci metri. Sopra ci sta il parapetto, `barrier=wall` con
`material=old_brick` e:

| Chiave | Che cosa dice |
| --- | --- |
| `wall:worn` | quanto la cima è irregolare: qua e là più bassa di tanto, in metri, tonda e senza copertina |
| `wall:growth` | quanti ciuffi ogni dieci metri, sulle facce e in cima |

**Le mura accanto a Porta Montanara** non sono alte 7,5 m coi merli, come il
gioco faceva: il terreno misurato dalla Regione mostra due suoli, e il muro
tiene su quello di dentro. A nord-ovest il salto va da mezzo metro vicino alla
porta a 4,45 m, a sud-est da 0,8 a 1,65. Il parapetto è alto 1,07 m, misurato
alla testa del muro sulla fotografia dell'autore; più in là è una stima, perché
le chiome coprono la cima.

### Da correggere su OpenStreetMap (nota per l'autore)

`way/1576971186`, campanile di San Gaudenzo: sulla mappa sta dentro la navata;
il suo centro è in 44,056768 N, 12,564084 E, contro il fianco nord-ovest, lato
3,7 m. `way/1104951401` e `way/32574059`, le mura: `barrier=retaining_wall`, non
`city_wall` alto, e la prima sta fino a 2,6 m fuori posto.

`way/236512154`, Porta Montanara: il contorno giusto è il rettangolo di
7,7 × 2,15 m col centro del fornice in 44,0573153 N, 12,5651819 E e il lato
lungo a 38 gradi a ovest del nord. Sulla mappa sta 2,5 m più a sud-est, girato
di 3,5 gradi e spesso 3,7 m. Il nodo `6566601685`, stesso nome, è un doppione.

### Panche di pietra

Una panchina (`amenity=bench`) con `material=stone` (o `concrete`) e `direction` (dove
guarda chi ci siede, gradi da nord) è una lastra bianca su due piedi, lunga 1,9 m e
alta 46 cm: così sono quelle attorno all'Arco d'Augusto (viste sulle fotografie
dell'autore; misure ± 5 cm). Senza `direction` resta la panchina di legno, girata a caso.

### Paletti, sfere e catene

`barrier=bollard` si disegna solo se qualcuno ha detto com'è fatto (la mappa ne
ha 27 di cui non dice niente): `bollard:shape` = `post` (paletto di ghisa con
la testa tonda), `ball` (sfera) o `stone` (colonnotto di pietra), `height`, e `min_height` se sta su un
pavimento più alto del suolo; `bollard:diameter` se è stato misurato (oltre i
33 cm è un colonnotto con la testa a mezza sfera). `barrier=chain` è una catena appesa fra i punti
della sua linea, un arco per tratto; `height` è dove è attaccata. Sotto quella
quota ferma chi cammina; si passa saltando.

## Castelli misurati

Un castello (`historic=castle`) la mappa lo disegna come un contorno: un blocco
solo, alto uguale dappertutto. Se nelle correzioni c'è `castle:position`, è
fatto **opera per opera** (ADR 0024, `domain/src/castle.rs`,
`worldgen/src/castle.rs`). I punti sono metri a est e a nord di
`castle:position` (`latitudine;longitudine`), le quote metri **sul mare**: il
laser le dà così, e il terreno attorno non è piano. Una riga per cosa, fatta di
parole (`parola=numeri; parola=numeri`):

| Chiave | Che cosa dice |
| --- | --- |
| `castle:position`, `castle:ground` | da dove si contano i punti; la quota del suolo davanti alla porta |
| `castle:work:<nome>` | un'opera: torre, muro, corpo di fabbrica |
| `castle:side:<nome>:<n>` | ciò che c'è su un suo lato; il lato 1 va dal primo al secondo punto della pianta |
| `castle:passage:<nome>` | un passaggio che attraversa un'opera |
| `castle:roof:<nome>` | un tetto, falda per falda |
| `castle:tear:<nome>` | il filo di un muro strappato: mattoni che sporgono a morsi |

**Un'opera**: `pianta` (il piede del muro dritto, senza la scarpa: punti
`est,nord` in senso antiorario), `scarpa` (quanto esce il muro per ogni metro
che scende sotto il cordone; un numero solo, o uno per lato), `rotta` (di quanti
metri la scarpa di quel lato si ferma prima dello spigolo), `cordone` (la quota
del toro sotto cui comincia la scarpa), `piede`, `cima` (una, o una per
spigolo), i colori `mattone` e `mattone_scarpa`, oppure `intonaco` o `vetri`
(`passo:largo` dei pilastri fra i vetri). In cima, una di queste:

| Parola | Che cosa sta in cima |
| --- | --- |
| nessuna | il muro finisce lì |
| `coperto` | c'è un altro corpo, o un tetto di `castle:roof` |
| `terrazza` | `pavimento spessore`: un parapetto attorno a un piano |
| `loggia` | `rientro piede davanzale pilastro trave gronda colmo sporto`: pilastri agli spigoli, il vuoto fra loro, il tetto a padiglione |
| `beccatelli` | `piede imposta sporto passo largo punta spiovente`: mensole, archetti e il parapetto a spioventi; con `varco=da:a` dove il parapetto è aperto |

**Su un lato** (`x` in metri dal suo primo spigolo, `y` quote sul mare),
separati da `;`: `finestra x:x y:y` e `porta x:x y:y`, seguite se serve da
`tonda` o `acuta` e da `buia`, `vetro` o `murata`; `lastra` e `rilievo`
(lisci: mai la figura vera, mai una scritta); `arco_murato mezzo imposta raggio
ghiera`; `buche y lato x x x…` (le buche pontaie, una per una); `mensole x:x y:y
passo larga sporto` (beccatelli mozzi: il parapetto che portavano non c'è più);
`intonaco x:x y:y` (una toppa); `maioliche x:x y`; `erba x:x y:y quanti
larga` (i ciuffi che crescono nei giunti, sparsi in quel riquadro).

**Un passaggio**: `da`, `a`, `larga`, `arco=imposta:chiave`, `tondo` o `acuto`,
`pietra` (la cornice del portale). **Un tetto**: falde separate da `|`, ognuna
coi suoi spigoli `est,nord,quota`; `lamiera` davanti se non è di coppi. **Uno
strappo**: `da`, `a` (con la quota), `verso` (gradi da nord), `larga`, `sporge`.

Una parola scritta male, una finestra fuori dal suo lato, una cima sotto il
cordone, il nome di un'opera che non c'è: resta il blocco della mappa, e il
rapporto dice quale opera non torna. Chi cammina si ferma contro ciò che è
disegnato all'altezza del corpo: la scarpa a fette di mezzo metro, i mattoni
che sporgono, la nicchia di una porta chiusa.

**Castel Sismondo** (`way/223826361`), ventisette opere. La pianta viene da
quella pubblicata su Wikimedia Commons (RiminiCity, CC BY-SA 3.0), adattata
all'ortofoto a 20 cm con sette spigoli a terra (scarto medio 0,8 m) e poi
corretta (fino a 0,4 m) insieme a tre fotografie dell'autore della piazza,
risolte con una sola terna di camere (scarto 1,5 pixel). Le quote vengono dal
laser nazionale, che copre il castello e la piazza per intero, e dalle stesse
fotografie; il verso della corte e del fossato da sette fotografie di Zairon (30
aprile 2022, CC BY 4.0). La scheda con gli errori opera per opera è consegnata
a parte (`castel-sismondo.md`). In breve:

- **misurato** (±0,1-0,3 m): le tre torri verso la piazza e la porta, il
  cordone (14,0 m sul mare su tutto il fronte), le scarpe (0,29, 0,38 e 0,24),
  gronde e colmi, il pavimento della terrazza, le mura e il fossato;
- **misurato meno bene** (±0,5 m): i corpi verso la corte e il lato sud-ovest,
  visti dall'alto e su fotografie di scorcio;
- **stimato**: finestre del palazzo e del corpo sud-ovest (contate sulle
  fotografie, posto ±0,5 m), profondità di nicchie e cornici, sporto dei
  rilievi, dove il castello è attaccato alle case di via Circonvallazione.

Le mura attorno alla corte grande la mappa le disegna come una linea
(`way/372560971`): sono fra le opere, e la linea è spenta.

### La piazza, la vasca e il giardino

I prati, i riquadri di ciottoli e i vialetti attorno al castello sono letti
sull'ortofoto (±0,3 m) e scritti come elementi nuovi (`nuovo/castello-*`): la
mappa ne fa un prato solo.

Una vasca che riflette (`water=reflection_pool`) **non è uno stagno**: è lo
stesso lastricato della piazza con sopra un velo d'acqua (`Area::film`), se
`depth` non supera i 12 cm; senza `depth` se ne pensano 4. Ci si cammina
dentro, e sotto l'acqua si vedono i giunti. Nella vasca di piazza Malatesta
i 5 cm sono una stima: sulle fotografie le lastre del fondo si leggono fino a
cinque metri da chi guarda.

## Fontane e statue misurate

Una fontana (`amenity=fountain`) di cui la mappa non dice altro è una vasca
qualunque. Se nelle correzioni ci sono le sue misure diventa un monumento con
la sua forma (`Fountain`); lo stesso per una statua sul suo basamento
(`Statue`), che senza misure non c'è affatto. Altezze dal selciato, in metri;
il centro è quello del contorno della mappa.

| Chiave | Che cosa dice |
| --- | --- |
| `fountain:basins` | per ogni vasca, da fuori a dentro, `raggio:spessore del parapetto:altezza del bordo`, separate da `;`; ognuna sta dentro quella prima ed è più alta |
| `fountain:sides` | quanti lati hanno le vasche (senza: tonde); il mezzo di un lato guarda dove dice `direction` |
| `fountain:drums` | i tamburi al centro, dal più basso: `lati:raggio:cima` (`0` o `round`: tondo) |
| `fountain:pinecone` | `calotta:collo:raggio del collo:cima:raggio`: ciò che sta sull'ultimo tamburo |
| `fountain:spouts` | `quante:altezza`: le cannelle, sul parapetto della vasca più interna |
| `fountain:bollards` | `quanti:raggio del cerchio:altezza:raggio`: i paracarri attorno |
| `fountain:colour` | il colore della pietra |
| `statue:pedestal` | altezza di tutto il basamento |
| `statue:plinth`, `statue:cornice` | `larghezza:altezza` dello zoccolo e della cornice |
| `statue:shaft` | `larghezza:smusso`: il fusto e quanto ogni spigolo tagliato toglie a ciascun capo di un lato (senza smusso: quadrato; 0,29 volte la larghezza: ottagono regolare) |
| `statue:figure`, `statue:pose` | altezza della figura; `seated` o `standing` |
| `direction` | dove guarda la figura, in gradi da nord verso est |
| `statue:stone`, `statue:metal` | i due colori |

Un pezzo che non si legge, o misure che non stanno insieme, non fanno mezza
fontana: resta com'era e il rapporto lo dice. La figura è sempre generica (una
posa e un'altezza): nessun ritratto, nessuna iscrizione.

A Rimini: la **fontana della Pigna** (`way/236511685`) e il **monumento a
Paolo V** (`way/236511805`) in piazza Cavour. Misurato è solo il raggio della
vasca inferiore (ortofoto e mappa); altezze e raggi interni sono stime da
fotografie libere, e il numero dei lati, i paracarri e il verso della statua
sono da verificare sul posto (lo dice la nota accanto ai dati).

## Pavimentazioni: che pietra, posata come

`surface` dice asfalto, cubetti o lastre; quali cubetti e posati come lo dice
un secondo tag, che sulla mappa di Rimini non c'è quasi mai e si scrive in
`correzioni.json` alla chiave della strada o della piazza (chi legge la mappa:
`crates/osm/src/surface.rs`):

| Tag | Pavimentazione | Superficie |
| --- | --- | --- |
| `surface=sett` | cubetti a file | `sett` (fotografica) |
| `surface=sett` + `sett:pattern=arc` | cubetti di porfido ad archi contrastanti | `porphyry` |
| `surface=sett` + `sett:pattern=rows` | cubetti di 10 cm di pietre di più colori, a file dritte | `cubes` |
| `surface=sett` + `sett:pattern=herringbone` | mattonelle scure di porfido a lisca, con le punte sull'asse della strada; fuori dalla carreggiata le stesse di traverso (il Borgo San Giuliano) | `chevron` |
| `surface=sett` + `sett:pattern=two_tone` | cubetti di 14 cm grigi e chiari mescolati, a file | `two_tone_cubes` |
| `surface=unhewn_cobblestone` | ciottoli di fiume | `pebbles` |
| `surface=paving_stones` | grandi lastre | `slabs` (fotografica) |
| `surface=paving_stones` + `paving_stones:pattern=herringbone` | lastre grigie a spina, incastrate sull'asse della strada | `flagstone` |
| `surface=paving_stones` + `paving_stones:pattern=running_bond` | lastre grigie segate lisce, a corsi di mezzo metro | `sawn_slabs` |
| `surface=paving_stones` + `paving_stones:pattern=split_courses` | lastre di arenaria grigia a spacco, a corsi, posate una per una | `split_slabs` |
| `surface=paving_stones` + `paving_stones:material=granite` | grandi lastre di granito a corsi trasversali | `granite` |
| `surface=wood` | tavole messe per il lungo (assito) | `wood` |
| `surface=bricks` | mattoni a file parallele | `pale_brick` |
| `surface=concrete` | cemento liscio, a campi di 4 m con un giunto sottile; il colore lo dà `surface:colour` | `concrete` |
| `surface=metal_grid` | riquadri di grigliato di ferro arrugginito a filo del prato, uno dopo l'altro lungo la linea, larghi `width`; `boards=lungo/passo` in metri (parola nostra; senza: 0,6/1,0). Con un `surface:colour` chiaro il ferro è chiaro. Su `highway=steps` sono i gradini, con 10 cm d'erba fra l'uno e l'altro dove c'è posto | `grating` |
| `surface=ground` | prato consumato dai passi: terra e paglia in mezzo, erba ai bordi, senza un orlo che si veda | `grass` |
| `surface:colour=#…` | il colore visto dall'alto, per una strada o una piazza (una piazza senza lo prende da sola dall'ortofoto) | – |
| `surface:colour:seen=ground` | per una piazza: quel colore l'ha visto chi ci stava sopra, non l'aereo: si posa **esatto** (vedi sotto) | – |
| `sidewalk:both:surface=…` | ciò che sta ai lati della carreggiata fino alle case, con le parole di `surface` (`sidewalk:both:surface:pattern` per la posa) | – |
| `lane_markings=no` | nessuna linea di corsia dipinta | – |

Le linee di corsia si dipingono fra le corsie che la mappa conta (`lanes`);
dove non le conta, una strada larga abbastanza ne ha una in mezzo solo se è a
doppio senso. Cordoli e fasce sono posati in pietre lunghe messe di testa
(`kerb`), che seguono il cordolo a ogni curva. Un ponte antico misurato posa
da sé la sua carreggiata (di granito): il suolo lì non mette niente.

Il formato dei pezzi è nel pittore di ogni superficie
(`crates/materials/src/paving.rs`, per il porfido `cubes.rs`) e dove non è
misurato lo dice. Gli archi del porfido sono **misurati** in piazza Cavour:
corda 1,6 m (quattro misure fra 1,5 e 1,75), un filare ogni 9,4 cm; la freccia,
fra un settimo e un terzo della corda, si legge peggio. La spina del Corso è
**misurata** su una fotografia raddrizzata (vedi «Che cosa sta ai lati di una
strada»): lastre larghe 30-35 cm, lunghe 0,6-1,1 m, a 45°. Sono **stime** i
formati del granito (corsi di 96 cm). A Rimini: piazza Cavour è di porfido ad archi (si vede su fotografie
libere, vedi `docs/CREDITI.md`); la carreggiata del ponte di Tiberio è di
granito (lastre di granito di Alzo dal 1883, da Wikipedia).

**Un colore visto dall'alto e uno visto da terra non pesano uguale.**
Dall'aereo un lastricato si vede attraverso tutta l'aria che c'è in mezzo:
slavato e un po' azzurro. Quel colore è un'indicazione (`Tone::FromTheAir`) e
sposta la pietra della texture circa a metà strada: è così da sempre e la città
è stata giudicata a occhio così. Chi l'ha visto stando lì, in piena luce, ha
visto il colore della pietra (`Tone::FromTheGround`,
`surface:colour:seen=ground`): la tinta si calcola sulla luce e non sui numeri
dell'immagine, e il selciato esce di quel colore. Vale per esempio per il
selciato dell'Arco d'Augusto (`way/1104962090` davanti, `way/1104962089` dietro e
le aree `nuovo/arco-selciato-*`): `#7f7c76`, grigio neutro, un terzo più scuro
della pietra dell'Arco in tutte le fotografie dell'autore. Il `#9d8772` di prima
veniva da una fotografia calda tutta quanta: un tono si legge sempre accanto a
qualcosa che si conosce.

Una strada di pietra (principale, locale o pedonale) è lastricata **da muro a
muro**: oltre il bordo della carreggiata (`width`) continua per 3,5 m con la
sua stessa pietra, o con ciò che si sa dei suoi lati. Questo pezzo si posa per
ultimo e prende solo ciò che altrimenti non sarebbe di nessuno. Dove una
strada di pietra finisce su una strada d'asfalto che prosegue, si ferma al suo
bordo: prima le entrava in carreggiata con un mezzo cerchio di pietra.

### Che cosa sta ai lati di una strada

Il Corso non è un tappeto solo: in mezzo la spina, poi un corso di lastre per
il lungo, una banda di cubetti con le caditoie, e il marciapiede. Si scrive in
`pavimentazioni.json`, sotto il luogo, dal bordo della carreggiata verso le
case, uguale ai due lati:

```json
"corso-d-augusto": {
  "strade": [
    {"vie": ["way/1384319077", "way/230584253"],
     "lati": [{"di": "guida grigia", "larga": 0.42}, {"di": "cubetti", "larga": 0.46}],
     "fino_alle_case": "lastre grigie", "colore": "#9c9c98"}
  ]
}
```

- `lati`, fascia per fascia: `guida grigia`, `guida chiara` o `guida bruna`
  (un corso di pietre lunghe), `riga bianca` (vernice), o una pavimentazione: `cubetti`,
  `selciato`, `porfido`, `lastre`, `lastre grigie`, `granito`, `ciottoli`, `mattonelle` (di traverso alla via);
- `fino_alle_case`: ciò che continua dall'ultima fascia ai muri; col suo
  `colore` visto dall'alto, se si sa. Per una strada d'asfalto,
  `"fino_alle_case": "asfalto"` vuol dire da muro a muro, senza marciapiede;
- larghezza e pietra della carreggiata restano parole della mappa (`width`,
  `surface`…) in `correzioni.json`, e l'asse vero si dà coi `punti`: le fasce
  si contano da lì.

Una descrizione senza senso è scartata e contata («strade con le loro fasce
ai lati»). Nel nucleo è un `Beside` (`domain/src/strip.rs`); lo posa
`worldgen/src/ground/streets.rs`.

**Come è stato misurato il Corso** (vale per altre strade). L'ortofoto a 20 cm
non mostra un cubetto, ma una strada dritta sì: raddrizzata lungo la via e
mediata su 10-30 m, una fascia larga mezzo metro diventa una riga netta, al
sole e in ombra, e se ne segue la posizione metro per metro (±0,15 m). Le
proporzioni vengono da una fotografia da terra raddrizzata sul piano del
suolo: il punto di fuga dai bordi delle fasce, la focale scritta nel file (il
chiusino deve tornare tondo). Le due cose si controllano a vicenda.

### Le sponde

Il muro che tiene l'acqua è di pietra finché qualcuno non lo guarda: un
elemento `man_made=quay` con `material` (`brick`, `stone`, `concrete`,
`plaster`) e `colour`, lungo il bordo dell'acqua, dice com'è fatto (nel nucleo
`Bank`). Così sono di mattoni le sponde attorno al ponte di Tiberio.

Ciò che il tempo ha fatto a quel muro, dove una fotografia lo mostra:
`quay:growth` le piante che pendono (`lungo/quota/larga/alta`, separate da
`;`), `quay:stumps` la muratura che sporge (`lungo/larga/sporge/cima`),
`quay:arches` gli archi murati (`lungo/largo/imposta/chiave`),
`quay:weed` quanti metri sopra l'acqua il muro è nero d'alghe. `lungo` si
conta sulla linea, dal suo primo punto; quota e cima in metri sul mare. Una
misura fuori dal muro toglie tutto l'elenco e lascia il muro liscio.

## Ciò che è disegnato nei lastricati

Le fasce di pietra chiara che dividono una piazza in campi, l'anello attorno
a un monumento, un sole al centro: la mappa non li dice e non ha parole per
dirli. Si misurano sulla fotografia dall'alto della Regione a 20 cm e si
scrivono in **`data/osm/pavimentazioni.json`**, luogo per luogo:

```json
"piazza-tre-martiri": {
  "_fonte": "ortofoto 2023-24 della Regione, data/regione/dettagli/tre-martiri.jpg",
  "fasce":  [{"da": [44.05945, 12.56803], "a": [44.05888, 12.56868], "larga": 0.39}],
  "anelli": [{"centro": [44.05925, 12.56853], "raggio": 9.0, "larga": 0.38}],
  "soli":   [{"centro": [44.05925, 12.56853], "disco": 2.6, "punte": 8.58, "raggi": 12, "verso": 140.8}]
}
```

Coordinate in latitudine e longitudine, misure in metri, `verso` in gradi da
nord girando a est. Un anello che non si chiude dice da dove a dove va, in
senso orario: `"arco": [312, 139]`. Una fascia o un anello è di pietra chiara; con
`"pietra": "vernice"` è una riga bianca dipinta (o una striscia pedonale), sul
lastricato o sull'asfalto, alla quota di ciò che ha sotto (`"vernice gialla"`:
le corsie degli autobus); con `"pietra": "scura"` è la guida scura che chi non
vede segue col bastone (davanti alla stazione); con
`"pietra": "grigia"` è della pietra grigia dei cordoli: il bordo di un
marciapiede, l'anello su cui stanno i paracarri di una fontana (in piazza
Cavour: il cordolo davanti a palazzo Garampi, misurato sull'ortofoto a 5,8 m
dal palazzo, quello del lato sud-est, e l'anello della fontana della Pigna); con
`"pietra": "avorio"` è di un bianco più caldo (le fasce di piazza Tre Martiri,
tarate al sole sulle fotografie; un sole lo è sempre); con
`"pietra": "listello"` è un corso sottile della stessa pietra delle lastre
attorno, fra due giunti (la cornice dentro ogni campo di piazza Tre Martiri);
con `"pietra": "cubetti"` sono file di cubetti grigi e chiari (la striscia fra
due fasce). Un sole e gli anelli d'avorio sono posati lastra per lastra. La forma
delle fiamme e i loro giunti sono ricalcati sul sole di piazza Tre Martiri, su
una fotografia dell'autore raddrizzata in pianta (30/12/2026): tondo di 0,8 m di
raggio e cerchio di quattro quarti fino a 1,8 (±0,1); nelle fiamme un giunto
sull'asse e gli altri su cerchi comuni a 3,7, 4,7, 5,7, 6,8 e 7,8 m (±0,1, letti
su cinque fiamme); anello di 72 conci di 5° (dieci giunti misurati, ±0,5°).
STIMA: le fiamme dietro, coperte dalla gente, uguali a quelle davanti; quali
giunti mancano su una metà sola; la lunghezza dei conci degli altri anelli.
`disco` è fin dove arrivano le valli fra una fiamma e l'altra. Un pezzo con numeri senza senso, o fuori dalla mappa, è
scartato e contato nel rapporto («disegni delle pavimentazioni: … posati, …
scartati»). Nel nucleo ogni pezzo è un `Inlay` (`domain/src/inlay.rs`); il
suolo lo posa per primo e il lastricato gli gira intorno
(`worldgen/src/ground.rs`).

### Come sono posati i cubetti

Una strada di porfido ad archi ha gli archi di traverso, una fila dopo
l'altra lungo la via; una piazza li ha di traverso al suo lato lungo. Dove
qualcuno ha guardato e ha visto altro, lo scrive nello stesso file, sotto il
nome del luogo, pezzo per pezzo:

```json
"piazza-cavour": {
  "posa":     [{"contorno": [[44.06, 12.56], …], "verso": 233.3}],
  "ventagli": [{"centro": [44.0606, 12.5659], "raggio": 4.4, "archi": 15, "verso": 18}],
  "malta":    [{"contorno": [[44.0605, 12.5659], …]}]
}
```

- `posa`: un pezzo di piazza e dove guardano i **colmi** dei suoi archi, in
  gradi da nord girando a est. I pezzi possono essere tanti quanti servono,
  ognuno col suo verso; dove due si coprono vale il primo.
  Vale anche per una piazza di lastre a corsi: è la direzione in cui corrono
  (la testa del ponte di Tiberio ne ha due).
- `ventagli`: archi tutt'attorno a qualcosa, coi colmi in fuori: quanti fanno
  il giro e dove guarda il colmo di uno. Contano prima della `posa`.
- `malta`: dove i giunti sono di malta chiara e non di sabbia. I cubetti sono
  gli stessi della posa in cui si trovano, cambia solo il giunto: il bordo del
  pezzo non taglia nessun cubetto.

Le lastre e i cubetti in piano hanno due posture in più:

```json
"piazza-tre-martiri": {
  "quadri": [{"contorno": [[44.06, 12.56], …], "centro": [44.05925, 12.56853], "verso": 140.8, "corsi": "larghi"}],
  "cerchi": [{"centro": [44.05925, 12.56853], "raggio": 8.81}]
}
```

- `quadri`: lastre a spacco in corsi che girano attorno a un `centro`, quadro
  dentro quadro, con un angolo dei quadri verso `verso`: i corsi stanno a 45°
  da quella linea e sugli angoli si incastrano. `corsi`: `larghi` (47 cm) o
  `stretti` (37,5). Dove due contorni si coprono vale il primo.
- `cerchi`: cubetti a due toni in file attorno a un centro, fino a un raggio.

Nello stesso file, sotto il luogo, i ferri che stanno a terra, **solo se
misurati** su una fonte libera:

- `crepe`: le crepe dell'asfalto, `punti` uno dopo l'altro e `larga` (1-4 cm);
  si riempiono di bitume. I rappezzi sono `fasce` con `"pietra": "asfalto nuovo"`
  (uno scavo richiuso, quasi nero) o `"asfalto vecchio"` (una striscia sbiadita);
- `chiusini`: tondi, `centro` e `largo` (il diametro, telaio compreso);
- `caditoie`: griglie, `centro`, `lunga` nella direzione `verso` (gradi da
  nord) e `larga`.

**Ogni strada è diversa.** La fotografia dell'asfalto non ha più crepe
(`scripts/asfalto_liscio.py`): tornavano uguali ogni tre metri. Una strada mai
vista ha un grigio suo, scelto dal nome; di una strada fotografata si scrive il
colore (`surface:colour` con `surface:colour:seen=ground` su un'area d'asfalto) e
si scrivono, dove sono, crepe, rappezzi, chiusini e caditoie.

Si posano per primi, a filo di ciò che hanno attorno (nel nucleo `Cover`,
`domain/src/cover.rs`; `worldgen/src/ground/covers.rs`), e il rapporto li conta.
Ci sono il chiusino della fontana della Pigna, le caditoie del Corso, quelli
della testa del ponte e dell'incrocio con via dei Cavalieri.

Un contorno che non è un contorno, o fuori dalla mappa, è scartato e contato
nel rapporto («posa dei cubetti: …»). Nel nucleo ogni pezzo è un `Bed`
(`domain/src/bed.rs`); lo posano `worldgen/src/ground/arcs.rs`, `slabs.rs` e
`rounds.rs`.

Come si legge il verso su una fotografia: si ricostruisce da dove è stata
scattata (cinque o sei punti di cui si conosce il posto: arcate, colonne,
monumenti, più le quote del terreno), si porta il suolo in pianta e si
confronta la direzione dei giunti con quella di archi disegnati nei due versi.
A occhio si sbaglia: la prima stima della corda, fatta mettendo l'orizzonte a
occhio, era quasi il doppio.

Per un luogo nuovo: si aggiunge il suo riquadro a
`data/regione/dettagli.json`, il flusso `Dettagli Regione` ne salva la foto
in `data/regione/dettagli/` (una richiesta, poche centinaia di kB), e sulla
foto si misura. Conviene raddrizzarla lungo l'asse della piazza e
sovrapporre il disegno alla foto prima di scriverlo: a occhio si sbaglia di
metri.

## Gli alberi

Un albero della mappa (`natural=tree`, o uno ogni tanto lungo un
`natural=tree_row`) non è un punto qualunque: ha un **portamento**,
un'**altezza** e una **chioma**, e di ognuno si sa chi lo dice (la mappa, un
rilievo, o nessuno: allora è una stima tirata dalle misure solite del
portamento, sempre la stessa per lo stesso albero). Le parole che il lettore
capisce, sulla mappa e in `correzioni.json`:

| Chiave | Che cosa dice |
| --- | --- |
| `species`, `genus`, `taxon` (anche `:it`, `:en`) | il nome: *Platanus*, tiglio, *Quercus ilex*, *Pinus pinea*, cipresso, pioppo, una palma, un cedro… Un nome che non è tra questi è una latifoglia qualunque. Nomi a parole intere: *Carpinus* non è un pino |
| `leaf_type`, `leaf_cycle` | senza un nome: `needleleaved` è una conifera, `palm` una palma, una latifoglia `evergreen` una chioma tonda e scura come un leccio |
| `height`, `diameter_crown` | altezza e larghezza della chioma, in metri |
| `circumference` | giro del tronco a petto d'uomo (metri, o `400 cm`) |

I portamenti sono nove (`TreeForm`): platano, tiglio, leccio (e ogni
sempreverde tondo), pino domestico, cipresso, pioppo, palma, latifoglia
qualunque, conifera qualunque. Una misura impossibile (un albero di 140 m,
una chioma larga tre volte l'altezza) è scartata e contata nel rapporto;
l'albero resta.

La mappa di Rimini sa poco: 159 alberi e 76 filari, una sola specie scritta.
Il resto sta in **`data/osm/alberi.json`**, che il gioco legge accanto alla
mappa:

```json
{
  "misure": { "node/123": {"height": 12.4, "diameter_crown": 8.0, "leaf_cycle": "evergreen", "form": "stone_pine"},
              "way/456":  {"height": 13.1, "genus": "Tilia", "count": 14} },
  "alberi": [ {"lat": 44.05732, "lon": 12.57238, "height": 9.0, "diameter_crown": 8.0, "leaf_cycle": "evergreen", "form": "holm_oak"} ]
}
```

- `misure`: ciò che è stato misurato di alberi e filari **della mappa**, per
  elemento, con le stesse parole. Ciò che la mappa dice vince; un nome
  (di chiunque) vince sul solo tipo di foglia. Per un filare: `count` =
  quanti alberi (da capo a capo; senza, uno ogni 8 m), `trees=listed` = i
  suoi alberi sono nell'elenco uno per uno e lungo la linea non se ne mette;
- `alberi`: gli alberi che **la mappa non ha**, ognuno dove è stato visto.
  `form` è il portamento detto senza un nome (`plane`, `linden`, `holm_oak`,
  `stone_pine`, `cypress`, `poplar`, `palm`, `broadleaf`, `conifer`). Uno
  sotto un edificio, a meno di 1,5 m da un albero della mappa o scritto due
  volte è lasciato fuori e contato; fuori dal riquadro della mappa non è un
  errore (l'elenco è di tutta la città, un ritaglio ne prende una parte).

Il file **non si scrive a mano**: lo scrive `scripts/alberi_regione.py` dai
rilievi della Regione già nella repo, e la testa dello script dice come.
In breve, e con la precisione che ha:

- **dove e quanto alto**: ogni cima sopra i 4 m del modello delle altezze
  (`altezze.json.gz`), fuori da edifici, acqua, mura, ponti e ferrovia. Il
  94% della città viene dal modello delle superfici del **2008** (celle di
  2 m: altezza ± 2 m, posizione ± 2-3 m, e gli alberi sono quelli di
  allora: uno piantato dopo non c'è, uno tagliato c'è ancora); solo l'angolo
  verso il mare dal laser del 2019 (± 0,5 m). Ogni albero dice da quale
  (`_rilievo`);
- **chioma**: le celle attorno alla cima sopra metà della sua altezza
  (± 2 m);
- **sempreverde o no**: l'ortofoto 2023-24 è un volo con poche foglie; una
  chioma che vi appare verde oliva e ruvida è in foglia. Dove c'è un
  dettaglio a 20 cm la si riconosce bene; sulla foto a 1 m serve più verde
  per dirlo, e gli altri restano senza `leaf_cycle`;
- **portamento dei sempreverdi**: dalla sagoma misurata (`_forma: "dalla
  sagoma"`): stretto e alto cipresso, largo e alto pino a ombrello, il resto
  chioma tonda. È una **deduzione**, non un riconoscimento. Gli spoglianti
  restano latifoglie qualunque;
- **tra le case** il modello del 2008 non distingue un albero dalla
  sbavatura di un tetto: una cima non verde è tenuta solo in un parco della
  mappa o ad almeno 6 m da ogni edificio, libera tutt'attorno. Nei cortili
  mancano alberi veri: meglio che metterne di finti.

**Dove c'è il laser nazionale** (più di mezzo centro) ci ripassa sopra
`scripts/alberi_dal_laser.py`: a 1 m ogni chioma è la sua, e un albero si
riconosce perché la luce gli passa attraverso (`data/regione/fronde.json.gz`:
primo ritorno in cima, ultimo a terra), attraverso un tetto no. Il rilievo è
del 2008 e la città è di oggi, quindi ogni albero dice che misura ha
(`_misura`):

| `_misura` | Quanti | Che cosa vuol dire |
| --- | --- | --- |
| `laser 2008` | 1.613 | altezza e chioma di allora (± 0,5 m): da quel giorno può essere cresciuto. 282 erano già nell'elenco, 1.331 sono nuovi |
| `laser 2008: l'altezza; …` | 16 | sotto una chioma che è di più alberi insieme |
| `a mano, sull'ortofoto 2023-24` | 112 | li ha scritti qualcuno guardando la foto di oggi: restano come sono |
| `stima: più giovane del laser 2008` | 154 | oggi si vede, nel 2008 lì non c'era una chioma |

(Più 26 alberi e 29 filari della mappa: un filare è alto quanto ciò che sta
sulla sua linea, e solo se nel 2008 c'era.) Sugli stessi alberi il laser dà 1,1 m
in più del modello a 2 m e una chioma più stretta di 0,9; su 32 alberi con
l'altezza letta dall'ombra torna in media esatto (quartili −0,8 e +1,9). 120
alberi sono stati **tolti**: li vedeva solo il modello a 2 m, ed erano la
sbavatura di un tetto o una cima fuori posto.

I nuovi dicono anche se ci sono **oggi** (`_oggi`): 293 sono verdi
nell'ortofoto, degli altri 1.038 non si può dire, perché quel volo è senza
foglie. Non sono stati messi 184 che oggi cadrebbero in mezzo a una carreggiata
del DBTR o dove il suolo è cambiato, 461 fra le case che niente conferma, e 189
nei quattro riquadri già guardati albero per albero. Che cosa **non** si legge:
la specie, il tronco, l'altezza da cui partono i rami, gli alberelli sotto i 4 m.

Ciò che si vede **a occhio** sull'ortofoto a 20 cm, o si legge in una
**fonte scritta**, sta in `data/osm/alberi-visti.json` (lo legge lo script):
`togli` (cime che non sono alberi), `aggiungi` (alberi che i modelli non
hanno), `zone` (in un luogo, i sempreverdi o gli spoglianti sono della
specie che una fonte dice: con la fonte accanto), `misure` (lo stesso per
alberi e filari della mappa), `guardato` (i riquadri passati albero per
albero: lì vale la regola larga, e ogni albero porta `_guardato`), `correggi`
(ciò che si è visto di un albero nuovo). Per ora sono guardati quattro
riquadri di 340 m: Arco d'Augusto, ponte di Tiberio, piazza Cavour con piazza
Malatesta, stazione.

Un posto letto dall'alto sbaglia di un metro o due, e una chioma copre il muro
su cui pende: un albero che cadrebbe **sul lastricato di una banchina, a meno di
2 m dal piede di un muro**, è uno di quelli della strada di sopra, e lì viene messo, 0,8 m
dietro il muro (`trees::above_the_wall`).

Il censimento delle alberature del Comune (una scheda per albero, con la
specie) chiede credenziali: **non è una fonte** per questo progetto, e le
specie restano dedotte e dichiarate come stima. Se un giorno arrivasse un
elenco con una licenza che lo permette, entrerebbe senza toccare il codice: un file
`data/osm/alberi-censimento.json`, elenco di `{"lat", "lon", "species",
"height", …}`; lo script lo mette sopra tutto ciò che ha dedotto.

## Siepi e arbusti

| Come è scritto | Che cosa diventa |
| --- | --- |
| `barrier=hedge` lungo una linea | una siepe tosata; `width` e `height` in metri (senza: 0,7 x 1,3), `colour` il verde |
| `barrier=hedge` con `area=yes` | una siepe che riempie il suo contorno |
| `natural=shrubbery` su un contorno | arbusti; `height` (senza: 0,7 m), `colour` |
| `habit` (parola nostra, su un contorno) | `clipped` tosati in piano, `loose` cespugli uno accanto all'altro, `tufts` ciuffi dritti (lavanda, graminacee), `algae` alghe a pelo d'acqua, in brandelli radi (il contorno sta nell'acqua) |

Fermano come sono disegnati; sotto i 60 cm ci si passa in mezzo. Il prato o la
terra sotto gli arbusti è un'area a parte.

Le siepi attorno all'Arco d'Augusto sono misurate sull'ortofoto a 20 cm:
larghezza dal profilo medio di traverso (±0,2 m), altezza dall'**ombra**. In
`verde-arco.jpg` il sole è a 34° e guarda da 129°: l'ombra dei merli
dell'Arco (18,6 m) è lunga 27 m, quindi un'altezza è 0,69 volte la sua ombra
(±0,2 m).

## Perché non Google Maps e Street View

Si possono **guardare** per farsi un'idea di un posto, come una guida
turistica. Non si possono usare come fonte: i termini d'uso vietano di
copiarne i contenuti, di scaricarli in massa e di ricavarne modelli 3D o
prodotti nuovi. La decisione, con i riferimenti, è in
`docs/adr/0002-dati-aperti.md`. Per vedere com'è fatto un palazzo ci sono le
foto di Wikimedia Commons (licenze libere, con l'autore da citare) e, meglio
di tutto, quelle che l'autore può scattare da sé.

## Ciò che si vede dall'alto: i dati della Regione

OpenStreetMap dice dove sono i muri, non quanto sono alti (32 altezze su
2.023 edifici). La **Regione Emilia-Romagna** pubblica come dati aperti
(CC BY 4.0: va citata la fonte) i suoi rilievi aerei, e il flusso
`Dati Regione` ne prende ciò che serve sull'area della mappa
(`scripts/istantanea_regione.py`, che li chiede ai servizi cartografici della
Regione come farebbe un programma di cartografia):

| File in `data/regione/` | Che cos'è | Da quale rilievo |
|---|---|---|
| `terreno.json.gz` | quota del suolo sul mare, una ogni 2 m | laser 2023-24 (celle di 0,5 m) |
| `altezze.json.gz` | altezza sul suolo di ciò che c'è (tetti, chiome, mura), una ogni metro; e quale rilievo ha dato ogni cella | laser della costa 2019 (1 m) verso mare, **laser nazionale 2008 (1 m)** su più di mezzo centro (vedi «Il laser nazionale»), modello delle superfici del 2008 (2 m) altrove |
| `edifici.json.gz` | per ogni edificio della mappa: quota del suolo e altezze misurate (10°, 30°, 50°, 70°, 90°, 97° percentile) | dai rilievi di sopra |
| `ortofoto.jpg` + `ortofoto.json` | la città fotografata dall'alto, un punto al metro: il colore vero dei tetti | voli della Regione (2023-24) |
| `dettagli/<luogo>.jpg` + `.json` | pochi luoghi fotografati dall'alto alla risoluzione del volo (20 cm), elencati in `dettagli.json`: per misurare ciò che è disegnato a terra. Li prende `scripts/dettagli_regione.py` (flusso `Dettagli Regione`). Nel gioco non entrano | voli della Regione (2023-24) |
| `rapporto.txt` | che cosa è stato chiesto, che cosa è arrivato, con quali diritti dichiarati | lo scrive lo script |

Come entrano nella città:

- **Altezze per edificio** (`edifici.json.gz`): riempiono `height` dove né la
  mappa né le correzioni lo dicono (il 90° percentile: la cima del tetto senza
  camini e antenne); un tetto è piatto se un rilievo fine lo vede piatto e la
  foto non ci vede coppi. Dove un rilievo fine non vede niente su sette
  decimi del contorno, l'edificio è più nuovo di lui e la misura non vale.
- **Altezze cella per cella** (`altezze.json.gz`): dividono gli isolati nei
  loro corpi (`docs/adr/0006-edifici-in-piu-corpi.md`) e mettono la gronda di
  ogni edificio che nessuno ha misurato a mano, guardando la città attraverso
  la stessa sfocatura del rilievo
  (`docs/adr/0015-gronde-dove-le-vede-l-aereo.md`). Per tenere ferma una
  gronda misurata su una fotografia si scrive `gronda` (metri dal suolo)
  sull'elemento, come sulle case degli isolati.
- **Ortofoto** (`ortofoto.jpg`): dà a ogni tetto il suo colore e dice se è di
  coppi o no; dove non è di coppi una casa ha la terrazza
  (`docs/adr/0007-tetti-dalla-foto-aerea.md`); e a ogni piazza di pietra il
  colore del suo lastricato (`docs/adr/0009-lastricati-dalla-foto-aerea.md`).
  La foto non si vede nel gioco. Un punto del tetto scuro e azzurrino
  (luce sotto 96 su 255, blu più del rosso) è **in ombra** e non dice niente:
  la falda di coppi girata dal sole non è una terrazza. Conta da quando le
  case dentro gli isolati hanno ognuna il suo tetto: una casa stretta sotto
  un colmo può avere metà tetto in ombra.
- **Terreno** (`terreno.json.gz`): diventa il suolo della città, su un
  reticolo di 10 m, e dà il livello dell'acqua
  (`docs/adr/0008-il-terreno-vero.md`). Un aereo non vede il piano di un
  ponte antico, che sale sopra le sue rive: dove è stato misurato
  (`bridge:roadway:ele`) entra nel suolo, e ci si cammina.

Tre cose che lo script controlla, perché sono già andate storte una volta:

1. **Ogni cella al suo posto.** I servizi disegnano celle quadrate *in gradi*
   e allargano il riquadro chiesto finché ha la forma dell'immagine: chiedendo
   celle quadrate in metri l'immagine torna schiacciata da nord a sud (28 m di
   errore ogni 100 dal centro, senza alcun avviso). Lo script chiede celle
   quadrate in gradi, legge quale riquadro è stato disegnato davvero e prende
   ogni cella dal suo punto.
2. **Ogni rilievo sul disegno della mappa.** L'altezza media dentro i
   contorni degli edifici è massima quando il rilievo sta dove dice la mappa;
   se spostandolo di qualche metro cresce, il rilievo viene rimesso a posto
   (il modello del 2008 stava 3 m più a nord) e il rapporto lo dice.
3. **Il vuoto non è una quota.** Dove un rilievo non è arrivato il servizio
   risponde con un valore piatto: si riconosce e si scarta.

Se i servizi smettono di rispondere a metà, lo script esce con errore e il
flusso non salva nulla: nella repo resta l'ultima istantanea intera.

**Diritti.** Ogni file porta il nome del servizio, ciò che il servizio
dichiara di sé e la data. Dell'ortofoto si prendono solo i voli di proprietà
della Regione (non le riprese AGEA o CGR, che hanno condizioni loro). Il
credito è in `docs/CREDITI.md`.

## Il laser nazionale

`scripts/laser_nazionale.py` porta in `altezze.json.gz` il laser a 1 m del
Ministero dell'Ambiente (PST-A, voli 13 febbraio – 10 giugno 2008, CC BY 4.0;
fonte e condizioni in `docs/FONTI.md`, dicitura in `docs/CREDITI.md`, perché
così in `docs/adr/0019-il-laser-nazionale-dove-c-e.md`). Scaricato a mano
il 30 dicembre 2026; le tavolette non stanno nella repo.

**Dove c'è**: il 55% della griglia, il 59% del riquadro della mappa. Fiume e
parco Marecchia, ponte di Tiberio, piazza Cavour, stazione, quasi tutta piazza
Tre Martiri. Non l'Arco d'Augusto, né ciò che sta a sud-est di una linea che
passa poco sotto piazza Tre Martiri: lì resta il modello a 2 m, abbassato di
1,30 m. In `modelli` ogni rilievo ha accanto `fonte`, `licenza`, `voli`,
`scaricato`, `rimesso_a_posto_m` (metri a est e a nord) e `spostato_m`.

**Quanto è buono.** Le quote del suolo tornano con quelle della Regione del
2023-24 entro 10 cm (mediana 4 cm). Sui palazzi misurati a mano, quote dal suolo:

| | a mano | laser | |
| --- | --- | --- | --- |
| Torre dell'Orologio, punta della cuspide | 26,6 (dal livello 4,4 sul mare) | 26,3 (stesso livello) | torna; dal 31/12 è 26,3 |
| Torre dell'Orologio, croce | 30,6 (dal 31/12: 29,8) | 28,9 almeno | torna: un filo di ferro, la cella può mancarne la punta |
| Podestà, parapetto e colmo | 16,4 e 19,8 | 16,5 e 19,4 | torna |
| Palazzo Garampi, gronda | 19,4 | 19,5-19,9 | torna |
| Palazzo Garampi, colmo (*stima*) | 24,3 | 22,7 | 1,6 m più basso: corretto il 31/12 |
| Arengo, colmo (*stima*) | 23,75 | 22,6 | 1,1 m più basso: corretto il 31/12 |
| Arengo, cima dei merli | 23,4 | 22,4-22,5 | **0,9 m più bassa** |
| Arengo, torre: terrazza e merli (*stime* ± 2) | 30,0 e 31,3 | 34,7 e 35,4-35,7 | più alta: corretta il 31/12 (34,7 e 36,0) |
| Teatro Galli, cima dell'attico dalla piazza | 24,3 | 23,1 | **1,2 m più bassa** |
| Teatro Galli, colmo dell'avancorpo (dal modello a 2 m) | 31,4 | 29,6 (la lira 31,8) | **1,8 m più basso** |
| Ponte di Tiberio, piano sul mare | 6,1 | 6,0 | torna |
| Stazione, corpi bassi e alti | 5,6 e 10,6 | 5,75 e 10,25 | torna |
| Paolotti, cima della lanterna | 30,8 (± 0,5) | 33,5 (la croce 34,1) | 2,7 m più alta: corretta il 31/12 (33,6; la croce, dalle foto, 36,2) |
| Grattacielo, tetto | 100,4 | 98,2 (i volumi sopra 101) | 2,2 m più basso |

Le righe in neretto **non sono state corrette**: decide l'autore. Quasi tutti i
colmi che non tornano erano stati presi, o controllati, sul modello a 2 m, che
stava 1,3 m troppo in alto.

**Che cosa non si legge a un metro**: camini e antenne (una cella sì e una
no), parapetti e merli più sottili di mezzo metro (mezzo parapetto e mezzo
vuoto), cornicioni e portici (un aereo vede solo da sopra), case più strette di
4 m. **Che cosa non c'è**: tutto ciò che è stato costruito dopo giugno 2008.
Tre edifici più nuovi hanno un'altezza stimata in `correzioni.json`.

**Per rifarlo** bastano le tavolette e due comandi, scritti in testa allo
script; dopo, sempre `rimini-tools above` e `scripts/tetti_dal_laser.py`.
Il flusso `Dati Regione` riscrive `altezze.json.gz` **senza** questo laser:
dopo un'istantanea nuova va lanciato `laser_nazionale.py --da` sull'ultima
versione buona.

**Le mura.** Il gioco dava a ogni tratto di mura 7,5 m e i merli. Il laser ne
legge cinque, dove sopra non ci sono chiome: sono muri di contenimento senza
merli, alti da 1,6 a 4,7 m visti da fuori e poco più del terrapieno dietro
(0,3-0,8 m). Stanno in `correzioni.json` (`barrier=wall`, mattoni) con
l'altezza sopra il suolo **del gioco**, che sotto la linea del muro sta a mezza
scarpata: così il ciglio cade alla quota giusta. Lo spessore è una stima. Non
si leggono, e restano a 7,5 m coi merli: il tratto dietro via Bastioni
Occidentali (case e chiome addossate), le mura attorno al castello, e quelle a
sud-est, dove il laser non arriva.

**I campanili.** Tre torri che la mappa non ha, o ha fuori posto, il laser le
misura: Sant'Agostino (46,2 m), i Servi (43,3), il Tempio Malatestiano (39,6:
il gioco lo faceva di 21, e 7,5 m più a ovest). Sono in `correzioni.json` come
torri per parti (`man_made=tower`, `tower:type=bell_tower`,
`tower:belfry:height`, `roof:height`, `tower:dials=0`); cella e cuspide sono
stime. Una torre scritta come `nuovo/…` **sta per conto suo**: le quote sopra
di lei, e fino a un metro e mezzo attorno, non contano per l'isolato da cui
esce (`Heights::forget`), che altrimenti ne farebbe una casa di dodici piani.

**Cortili e corpi bassi** dentro gli isolati, che la mappa non disegna. Sulla
parte coperta il laser ne vede 31 di almeno 20 m² aperti fino a terra: prima il
gioco ne lasciava aperti 4, adesso 16. Di 22 corpi bassi (2,5-6 m) in mezzo a
case alte il doppio ne aveva giusti 2, adesso 15. Gli altri sono in isolati
descritti casa per casa, dove una casa ha una gronda sola.

**Il suolo.** Contro i due laser (quello del 2008 e quello della Regione del
2023-24, che fra loro tornano: mediana 4 cm) il reticolo di 10 m del gioco
sbaglia di più di 30 cm sul 15% della terra e di più di 50 sul 7%, lontano
dall'acqua. **Non serve il laser nazionale** per correggerlo: quello della
Regione è più nuovo, più fine e già nella repo. E più di metà dell'errore non
viene dal passo: lo stesso reticolo di 10 m, senza la passata che ammorbidisce
e senza riempire le buche, sbaglierebbe sul 6,6%; con 5 m, sul 2,7%. Dove si
vede di più (metri: gioco meno vero):

| Luogo | m² | |
| --- | --- | --- |
| Anfiteatro romano (la cavea è scavata) | 1.985 | +0,6, fino a 3,1 |
| Viale Valturio, il fossato del castello | 1.943 | +0,8 |
| Borgo San Giuliano, via Padella | 1.767 | +0,7 |
| Parcheggio ex Sartini | 2.365 | +0,5, fino a 2,1 |
| Viale Rodi, sotto la ferrovia | 2.085 | +0,65, fino a 2 |
| Via Santa Maria in Corte | 679 | +0,8, fino a 2,2 |
| Binari a est della stazione | 2.000 | −0,5 (il pietrisco) |

## I tetti misurati dall'alto

`scripts/tetti_dal_laser.py` adatta alle altezze di `altezze.json.gz`, dentro
il contorno di ogni edificio della mappa e di ogni corpo in cui il gioco lo
divide, quattro forme: terrazza (`piano`), falda unica (`falda`), due falde
ai lati di un colmo parallelo a uno degli assi del contorno, anche fuori
mezzeria (`due_falde`), padiglione (`padiglione`). Tiene la più semplice che
spiega le quote e scrive `data/regione/tetti.json.gz`:

```json
"way/223836900": [{
  "centro": [44.0614767, 12.5657188], "area": 751.7,
  "rilievo": 2, "celle": 338, "profondo": 9.9,
  "forma": "due_falde", "colmo": 56.1, "sfalsato": -0.2, "pendenza": 0.262,
  "gronda": 12.43, "cima": 15.92, "scarto": 0.3, "scarto_piano": 0.55,
  "misurato": true
}]
```

| Chiave | Che cosa dice |
| --- | --- |
| `centro`, `area` | il baricentro (lat, lon) e l'area del contorno su cui il tetto è stato letto: è da questi che il gioco riconosce di quale edificio o corpo è (i corpi non hanno un nome nella mappa) |
| `rilievo` | da quale modello vengono le quote: il suo posto in `modelli` (0 = laser della costa 2019 a 1 m, 1 = laser nazionale 2008 a 1 m, 2 = modello del 2008 a 2 m) |
| `celle`, `profondo` | quante celle sono state usate, e quanto il tetto arriva lontano da ogni muro (metà della larghezza, per una casa) |
| `forma` | `piano`, `falda`, `due_falde`, `padiglione` |
| `colmo` | verso del colmo, gradi da nord girando a est (fra 0 e 180) |
| `sfalsato` | dove sta il colmo attraverso il tetto: 0 in mezzo, 1 sul bordo a sinistra di chi guarda lungo `colmo`, −1 sull'altro |
| `scende` | per una falda unica: verso in cui scende |
| `pendenza` | metri di salita per metro in pianta |
| `gronda`, `cima` | quote sul suolo della gronda più bassa e della cima, in metri |
| `scarto`, `scarto_piano` | ciò che la forma non spiega (scarto quadratico medio dell'85% delle celle, in metri), e ciò che non spiegherebbe una terrazza |
| `misurato` | se la misura è da credere; se no, `perché` |

Come entra nella città (`crates/osm/src/roofs.rs`, `domain/src/roof.rs`): un
tetto `misurato` va all'edificio o al corpo che ha lo stesso baricentro (entro
1,5 m) e la stessa area (entro il 10%); gli dà forma, verso del colmo,
pendenza (`RoofSurvey`) e, se l'altezza dell'edificio veniva già dal rilievo,
la cima. **Ciò che è scritto vince**: un `roof:shape` diverso nella mappa o
nelle correzioni, un `roof:height`, i piani contati; un palazzo con la facciata
misurata (`front:*`) tiene il suo coronamento; torri, mura e tettoie tengono
le loro forme; di una chiesa si prende solo un colmo. Un tetto dai numeri
senza senso è scartato e contato nel rapporto («tetti misurati dall'alto: …
posati su … nel file, … scartati»). Se i corpi cambiano (un'altra istantanea,
una casa descritta in più) il tetto non trova più il suo contorno e l'edificio
torna alle regole: va rilanciato lo script.

Per scrivere a mano il verso di un tetto ci sono le parole della mappa:
`roof:shape=gabled` con `roof:direction` (verso in cui guarda la falda, cioè
perpendicolare al colmo: gradi da nord o `N`, `NE`…) e, se si sa,
`roof:angle` in gradi; `roof:shape=skillion` con `roof:direction` è una falda
unica che scende da quella parte (senza direzione resta una terrazza).

**Precisione, e dove il dato non basta.** Il primo studio è in
`tetti-dal-laser.md` (consegnato a parte). In breve:

- dove c'è un **laser a 1 m** (il nazionale su più di mezzo centro, quello
  della costa verso mare) si usano le celle a più di 1 m dai muri; pendenza
  ± 10%, cima ± 0,2 m. Non si leggono i tetti sotto i 4 m di larghezza e quelli
  fatti di più pezzi (abbaini grandi, altane, corpi a quote diverse sotto un
  contorno solo): lì nessuna forma spiega le quote, e non si dice niente;
- i tetti sono troppi per guardarli tutti: 60 presi a caso sono stati messi
  sull'ortofoto a 20 cm. Dei primi 28, sei erano letti male, tutti con una
  pendenza lieve (sotto 0,2) e quote che non tornavano: quelli adesso si
  scartano. Degli altri 32, letti con la regola nuova, due o tre sono sbagliati;
- la **luce della foto** li controlla tutti: delle due falde quella verso il
  sole è la più chiara. Dove si può chiedere (212 colmi) torna il 90% delle
  volte. Dove dice chiaramente il contrario (18 tetti) il colmo non si crede: o
  il tetto è stato rifatto dopo il 2008, o è letto male;
- dove c'è solo il **modello del 2008 a 2 m** (Arco d'Augusto e la parte a
  sud-est) la città è vista attraverso un vetro smerigliato: ogni quota è
  sparsa attorno su una campana di 2 m (misurata sui muri lungo le strade).
  Una terrazza alta 12 m vi «pende» di 1,3 m a due metri e mezzo dal bordo, come
  un tetto a falde. Sotto i 17 m di larghezza la forma esce giusta una volta
  su tre, e non si legge;
- dei primi tetti letti, guardati uno per uno sull'ortofoto, dieci erano
  smentiti: stanno nell'elenco `CONTRADICTED` dello script, col motivo;
- una chioma sopra il tetto (verde nell'ortofoto su più del 30% del contorno)
  e niente si dice.

Le pendenze lette confermano quella che il gioco dà a un tetto che nessuno ha
misurato (0,38): sui 404 padiglioni la mediana è 0,38, sui tetti a due falde
0,33.

Per la parte che manca, e per i tetti **di oggi**, serve il modello delle
superfici del laser 2023-24 a 0,5 m, che la Regione ha (CC BY 4.0, fogli di 1
km) ma non pubblica come servizio: lo distribuisce l'Archivio cartografico su
richiesta. Quando arriva, lo stesso script lo legge ridotto alla forma di
`altezze.json.gz`.

Per rifare il file: `cargo run --release -p rimini-tools -- above --file
data/osm/centro-storico.osm.json.gz` (scrive in `target/dall-alto/` gli
edifici come sono costruiti, corpo per corpo), poi `python3
scripts/tetti_dal_laser.py --corpi target/dall-alto/edifici.json`.

Con `--corpi` lo script dice anche ciò che il gioco non userà (`misurato: false`
col suo `perché`): i contorni ridisegnati o divisi in corpi, e i tetti la cui
forma è scritta a mano. **Va rilanciato ogni volta che si finisce un gruppo di
case**, o i tetti di prima restano nel file senza un padrone.

## I tetti visti a occhio dall'alto

Sulle ortofoto a 20 cm (`data/regione/dettagli/`) un tetto si legge. Ciò che
si vede si scrive in `correzioni.json`, sotto l'elemento della mappa, nella
lista `tetti`:

```json
"relation/2970653": { "tetti": [
  { "_nota": "la fonte e che cosa si vede", "dove": [44.0605846, 12.5662378],
    "forma": "capanna", "colmo": 53 }
] }
```

`dove` è un punto del tetto: da lì si trova l'edificio, comunque sia stato
diviso il suo isolato. `forma`: `piano`, `capanna` (vuole `colmo`, gradi da
nord verso est), `falda` (vuole `scende`), `padiglione`. `manto` è il colore,
dove quello letto da solo è sbagliato. La pendenza dall'alto non si vede: è
quella solita. Un tetto senza edificio sotto, o su un palazzo con la facciata
o l'altezza del tetto già scritte, è scartato e detto nel rapporto. Dei 98
tetti sopra i 90 m² nei quattro centri, guardati uno per uno, se ne sono
scritti 9: gli altri tornavano o non si leggevano con certezza. Ciò che sta
sopra i tetti è un altro elenco: vedi «Ciò che sta sui tetti».

I pezzi che un portico o un androne lascia di un edificio stanno sotto **un
tetto solo** (`worldgen/src/roof/shared.rs`): ognuno disegna la sua parte.

## Corpi disegnati a mano

Un attico arretrato, un torrino delle scale: dalle altezze cella per cella
escono sfumati o non escono, ma sull'ortofoto a 20 cm i loro bordi si vedono.
Si disegna **solo la pianta**, sotto l'edificio di cui fanno parte; quanto è
alto lo dice il rilievo, quello di oggi o uno migliore domani:

```json
"way/223788413": { "corpi": [
  { "_nota": "la fonte, lo scarto", "pianta": [[44.0645, 12.5569], [44.0645, 12.5570], [44.0646, 12.5570]] }
] }
```

- vale per gli edifici di cui nessuno ha scritto altezza, piani o gronda, e
  per ciò che le `case` lasciano libero del loro isolato;
- dove due corpi si coprono il terreno è del primo scritto; ciò che nessuno ha
  disegnato è un corpo in più. Un corpo dove non c'è un edificio, o sopra cui
  non è stato misurato niente, non cambia niente; una pianta che non si legge
  ferma l'importazione;
- nel nucleo non c'è niente di nuovo: escono gli stessi corpi dell'ADR 0006
  (`crates/osm/src/drawn_bodies.rs`).

**Un palazzo di un colore solo col suo attico**: i piani sotto la terrazza sono
una `casa` la cui `pianta` è un anello. Si scrive come una linea sola che gira
attorno al palazzo, entra in un punto, gira attorno all'attico nel verso
opposto ed esce dalla stessa linea. L'attico è ciò che resta, coi suoi `corpi`
se ne ha. `cortile` non va bene: quello è un vuoto fino a terra.

## Una via misurata dall'alto: viale San Gottardo

Un viale di case private, senza fotografie da terra: tutto ciò che c'è si legge
sull'ortofoto a 20 cm (`data/regione/dettagli/viale-san-gottardo.jpg`), sul
database topografico e sull'infrarosso. Le voci in `correzioni.json` hanno
`_viale` o un nome che comincia con `nuovo/san-gottardo-`. Il metodo, per
un'altra via:

1. **Raddrizzare la foto lungo la via** (metri dall'inizio in orizzontale,
   metri dall'asse in verticale) e schiarire le ombre: muretti, cancelli,
   aiuole e segnaletica si leggono in un colpo d'occhio.
2. **Misurare lo spostamento fra mappa e DBTR** sugli spigoli delle case. Qui è
   uguale per tutte (0,85 m a est e 0,70 m a sud, scarto 0,2 m): ciò che si
   legge sulla foto o sul DBTR si porta **sul disegno della mappa**, non il
   contrario, o la via si stacca dalla città.
3. **Rimettere a piombo ciò che è alto**: su questa foto una cima è spostata
   di 10-15 cm per metro d'altezza, verso sud-ovest.
4. **La carreggiata** dal DBTR, da muro a muro. Con `"fino_alle_case":
   "asfalto"` il gioco aggiunge 0,7 m per lato: `width` si scrive 1,4 m più
   stretta, e la nota lo dice.
5. **I lotti**: un cortile lastricato (`area:highway=footway`) con le rientranze
   delle aiuole (`leisure=garden`), gli arbusti dentro l'aiuola, muretti e
   ringhiere tratto per tratto. Un varco è un tratto che non c'è: il battente
   dall'alto non si vede, quindi il passaggio è aperto.

Ciò che è alto quanto un muretto non si misura bene: 1,2 m è la ringhiera del
28, dall'ombra (±0,2); gli altri sono stime, dette nelle note. Le facciate sono
quelle generiche finché non arrivano fotografie.

## Ciò che sta sui tetti

Comignoli, canne, lucernari, torrini stanno in `data/osm/sui-tetti.json`
(perché così: `docs/adr/0017-cio-che-sta-sui-tetti.md`):

```json
{
  "zone": [ {"nome": "piazza Cavour", "centro": [44.0607187, 12.565952], "raggio": 85} ],
  "altrove": "stimati",
  "visti": [
    {"cosa": "comignolo", "dove": [44.0603214, 12.5657303], "largo": 1.3, "profondo": 1.1, "alto": 1.8, "verso": 140, "colore": "#cdcccc"},
    {"cosa": "lucernario", "dove": [44.060271, 12.5657737], "largo": 2.6, "profondo": 2.0, "verso": 140}
  ]
}
```

| Chiave | Che cosa dice |
| --- | --- |
| `zone` | le parti di città **guardate per intero**: lì c'è solo ciò che è scritto, e un tetto nudo è nudo davvero |
| `altrove` | che cosa si fa fuori: `stimati` (comignoli e canne con la densità contata nelle zone) o `niente` |
| `cosa` | `comignolo`, `canna` (un tubo, uno sfiato), `lucernario` (a filo del tetto), `pannelli` (solari: file di lastre scure stese sulla falda), `abbaino`, `altana` (terrazza sopra i coppi), `terrazzino` (a tasca, dentro la falda: i coppi lì si tagliano), `torrino` (di scale o ascensore), `impianto` (macchine, evacuatori) |
| `dove` | il centro, `[latitudine, longitudine]` **sulla mappa**, non sulla foto |
| `largo`, `profondo` | i lati in metri: `largo` di traverso al `verso`, `profondo` lungo il `verso` (senza, è quadrato) |
| `alto` | quanto la cima sta sopra i coppi sotto il centro, in metri; non serve a lucernari, pannelli e terrazzini |
| `verso` | dove guarda, gradi da nord verso est (la finestra di un abbaino). Senza, è a squadra coi muri |
| `colore` | quello visto dall'alto: di un comignolo è il cappello |
| `cappello` | `lastra`, `coppi`, `aperto`; senza lo dice il colore (rosso: coppi) o la sorte |
| `tetto` | di un abbaino: `capanna` o `falda` |
| `bordo` | di un'altana: `ringhiera` o `parapetto` |
| `_nota` | per chi legge; c'è scritto quando l'altezza è una stima |

Una cosa che sporge dal suo tetto è spinta dentro fino a 60 cm (la foto e la
mappa non vanno d'accordo meglio di così); oltre è scartata e detta nel
rapporto, come ciò che cade dove non c'è un edificio o al posto di un'altra.
Una parola sbagliata scarta la voce, non il file.

**Come si è letto.** Sui riquadri a 20 cm, tessera per tessera: il centro del
corpo e la punta dell'ombra. L'altezza viene dall'ombra: lunghezza per la
tangente dell'altezza del sole, corretta per la pendenza della falda su cui
cade. I voli della Regione qui sono di fine marzo e ogni striscia ha la sua
ora, quindi il suo sole: azimut e altezza 144° e 43° a piazza Cavour, 142° e
42° al ponte, 126° e 34,6° all'Arco, 125° e 34,6° a Tre Martiri, 154° e 45,7°
alla stazione. Li dicono la direzione delle ombre delle persone e dei pali, la
data che ne viene e due altezze note: la statua di Paolo V (7,75 m) e i merli
dell'Arco (18,6 m).

**La foto non sta sulla mappa.** Le cime sono spostate, e qualche isolato della
mappa è disegnato 3-4 m più in là: lo spostamento è stato misurato isolato per
isolato, facendo scorrere il contorno sulla foto finché i lati cadono sui bordi
dei tetti, e tolto da ogni punto. Errore che resta: posizione ± 0,5 m, lati
± 0,2 m, altezza ± 0,3 m.

Lette 544 cose, scritte 528: le altre 16 cadono dove la mappa non ha un
tetto. Non scritte, perché dubbie: macchie chiare senza ombra, antenne, parabole, tende,
file di sfiati, gli impianti sulle terrazze che non si distinguono uno
dall'altro.

## Il controllo del modello contro il rilievo

`rimini-tools above --file data/osm/centro-storico.osm.json.gz` scrive in
`target/dall-alto/` gli edifici come sono costruiti e quanto è alto il mondo
generato sopra ogni metro quadrato (senza chiome né acqua). Poi `python3
scripts/controllo_modello.py` lo confronta con `altezze.json.gz`, corpo per
corpo, lontano dai muri: due volte, dritto e col gioco sfocato come il
rilievo del 2008 (il confronto onesto: dritto, un gioco perfetto risulterebbe
più alto del vero di circa mezzo metro). Dà i conti **rilievo per rilievo**
(un laser e un modello sfocato non trovano gli stessi errori), elenca i
peggiori centro per centro,
gli edifici sopra cui il rilievo non vede niente (spesso costruiti dopo il
2008) e i volumi che la mappa non ha. Servono numpy e Pillow.

## Il database topografico della Regione (finora solo i ponti)

Quattro file, scritti da `scripts/dbtr_regione.py` (flusso `DBTR Regione`),
CC BY 4.0. Perché ci si può fidare, e di che cosa no, è in `docs/FONTI.md`.

| File in `data/regione/` | Strati che non sono vuoti |
| --- | --- |
| `dbtr-volumi.json.gz` | `EDI_Edificio` (4.682 case), `UVL_Unita_volumetrica` (6.030 pezzi di casa, ognuno di un'altezza sola), `MIN_Manufatto_industriale` |
| `dbtr-suolo.json.gz` | `ACS_…` carreggiate, `ACP_…` marciapiedi e aree pedonali, `ACI_…` ciclabili, `AVS_…` vialetti, `DIV_…` muri e recinzioni, `MED_…` cortili, tettoie, fontane, statue, `MTR_…` manufatti del trasporto |
| `dbtr-verde.json.gz` | `PSR_Area_verde` (233 giardini e aiuole), `ALB_Albero_isolato` (1.346 punti), `VPR_…` |
| `dbtr-acque.json.gz` | `PON_…` (5 ponti), `AAI_Alveo` (solo il deviatore, all'angolo nord-ovest), `OPT_…` (un molo), `GAL_…` |

Tutti fatti così: `strati` → nome dello strato → `oggetti`. Un oggetto ha
`linee` (ognuna coi suoi `punti` in [latitudine, longitudine] e `chiusa`),
oppure un `punto` solo. Più linee in un oggetto: la più grande è il contorno,
le altre i vuoti. `tinta` è il colore con cui il servizio lo disegna e
`legenda` dice che cosa vuol dire.

```python
import gzip, json
data = json.load(gzip.open("data/regione/dbtr-volumi.json.gz"))
for house in data["strati"]["EDI_Edificio"]["oggetti"]:
    outline, *yards = sorted((line["punti"] for line in house["linee"]), key=len, reverse=True)
```

Che cosa correggerebbe, dal più utile:

1. **Le case dentro gli isolati.** 507 isolati di OpenStreetMap contengono da
   2 a 67 case del DBTR: oggi quelle senza catasto né note sono divise a
   sorte. Il contorno qui è quello della casa intera, muro di fondo compreso
   (dal catasto si ricava solo il fronte: vedi «Le case dal catasto»). Le
   `UVL` dicono dove cambia l'altezza: sono il contorno giusto su cui leggere
   gronde e tetti, al posto delle celle.
2. **I cortili**: in `MED_…`, tinta `#EDD48E`, 229 (circa 3 ettari).
3. **Strade e marciapiedi**: la larghezza vera, al posto di quella dedotta
   dalle corsie.
4. **I muri dei giardini**: in `DIV_…`, tinta `#343434`, 47 km. L'altezza non
   c'è.
5. **Aiuole e giardini**: `PSR_…` (piazza sull'Acqua e stazione comprese).

Attenzioni:

- OpenStreetMap sta da mezzo metro a un metro **più a sud** del DBTR: chi mette
  insieme i due li deve prima portare sullo stesso posto.
- **Gli alberi sono un indizio, non un rilievo di oggi**: quello interrogato
  viene dalla carta del 1977-98, e in piazza Malatesta i punti sono quelli di
  prima dei lavori. 212 il gioco li ha già, 75 sono di un filare
  della mappa; degli altri, 848 hanno qualcosa di alto o di verde sopra il
  punto e 211 no; ma l'altezza è quella del 2008, e un albero tagliato dopo c'è
  ancora. Da guardare sull'ortofoto uno per uno prima di metterli.
- La legenda di `MED_…` viene dall'averlo guardato sull'ortofoto: il servizio
  aveva smesso di rispondere. Lo dice la `_nota` nel file.
- Ai bordi della mappa le aree sono tagliate dal riquadro.

## La foglia viva: l'infrarosso (non ancora letto dal gioco)

Dallo stesso volo dell'ortofoto (2023-24), CC BY 4.0, scritti da
`scripts/infrarosso_regione.py` (flusso `Infrarosso Regione`):

| File in `data/regione/` | Che cos'è |
| --- | --- |
| `vegetazione.json.gz` | dove c'è foglia viva, un punto ogni mezzo metro: 0 niente, 1 poca, 2 molta, 3 fitta |
| `infrarosso.jpg` + `.json` | infrarosso, rosso e verde al posto di rosso, verde e blu; un punto al metro, sulla stessa griglia di `ortofoto.jpg` |
| `infrarosso/verde-*.jpg` + `.json` | lo stesso a 20 cm, punto per punto sopra `dettagli/verde-*.jpg` |

`vegetazione.json.gz` è a tratti, riga per riga da nord-ovest: valore, quante
volte, valore, quante volte…

```python
data = json.load(gzip.open("data/regione/vegetazione.json.gz"))
pairs = numpy.array(data["a_tratti"])
leaf = numpy.repeat(pairs[::2], pairs[1::2]).reshape(data["righe"], data["colonne"])
```

Sull'immagine l'indice è `(b1 - b2) / (b1 + b2)`, con `b1` e `b2` le prime due
bande; da 0,1 in su è pianta. Un punto in ombra (luce sotto 40) non dice niente.

Che cosa correggerebbe (`scripts/alberi_regione.py`, al posto del verde oliva
letto sui colori):

- **sempreverde o no**: dei 1.057 alberi che il gioco ha dedotto, 444
  sempreverdi sono confermati, 23 smentiti (cime false, o alberi spogli), 28
  incerti; dei 463 di cui non si sapeva, **200 sono verdi**;
- **le cime false**: una cima «sempreverde» senza foglia viva sotto non è un
  sempreverde;
- **prati e siepi**: dove il prato c'è davvero.

Da solo non distingue una chioma da un prato: serve l'altezza accanto. E un
albero spoglio su un prato appare verde: è il prato.

## I lampioni alti

Un lampione è quello basso con la lanterna, finché qualcuno non lo misura:
`highway=street_lamp` con `lamp_mount=bent_mast`, `height` (da 5 a 20 m) e
`direction` (dove guarda il braccio, in gradi da nord) è un palo di quella
altezza con la testa piatta. Il primo è quello di viale Tiberio.

La mappa ha anche quattro **torri faro** (`man_made=mast`, `tower:type=lighting`):
una alla rotonda di via dei Mille e tre a piazzale Gramsci. Non dice quanto sono
alte: 15 m è una stima, come i sei proiettori in cima e i 45 m a cui arrivano.

## I fianchi dei ponti

Un ponte di strada ha due parapetti di cemento, finché qualcuno non lo guarda:
`bridge:sides=railing` sulla via che lo attraversa gli dà una ringhiera di
ferro coi montanti. Così la passerella galleggiante.

## Le banchine basse

Lungo il porto canale corre una fascia a mezzo metro sul mare, ai piedi del
muro: il reticolo di 10 m del suolo non la può mostrare. Si scrive sotto
l'elemento dell'acqua, nella lista `banchine`, e prende il posto del reticolo
dove sta (ADR 0018):

```json
"way/113883622": { "banchine": [ {
  "_cosa": "…", "_nota": "fonte, che cosa è misurato, che cosa no",
  "linee": [ {"punti": [[44.0638, 12.5651], …], "quote": [0.5, …]}, … ],
  "ciglio": [[44.0642, 12.5648], …],
  "di": ["selciato #93897f", "prato"],
  "muro": "brick #b1896a"
} ] }
```

- `linee`: dall'acqua verso terra, tutte con lo stesso numero di stazioni, ogni
  punto con la sua quota sul mare. La prima sta un metro **sull'acqua** (il
  bordo vero è quello dell'acqua), l'ultima al piede del muro. Al posto delle
  quote si può scrivere `"suolo"`: lì la banchina finisce nel terreno della città,
  senza gradino;
- `ciglio`: dove un pendio, al posto del muro, arriva alla città; uguale
  all'ultima linea dove c'è il muro. Senza, è muro dappertutto;
- `di`: che cosa c'è fra una linea e l'altra, poi sul pendio: `lastre`,
  `lastre_segate`, `selciato`, `mattoni`, `ciottoli`, `ghiaia`, `assito`, `cemento`,
  `asfalto` col colore visto, o `prato`;
- `verso`: da che parte corrono le file di ciò che è posato (gradi da nord),
  se non lungo la banchina;
- `muro`: `brick`, `stone`, `marble` (pietra lucidata), `concrete`, `plaster`, col
  colore, o `corten`; `muro_capi`: quello ai due capi, se è di altro;
- `galleggia`: una passerella sull'acqua, senza muri suoi. Fra due che si
  sovrappongono conta la prima.

Anche una **vasca in una piazza** è una banchina: la piazza bassa, il fondo, il
gradino verso il giardino (piazza Malatesta: 45-50 cm di pietra rosa, letti sul
laser). La passerella che la scavalca scendendo è una banchina scritta prima.
Il velo d'acqua che ci sta sopra è piano, come l'acqua.

**Le terrazze di un prato** (un salto di mezzo metro che il reticolo a 10 m non
vede) stanno accanto, nella lista `terrazze`:

```json
{ "alzata": [[44.0637, 12.5621], …], "quote": [1.57, …], "alta": 0.48,
  "fascia": 1.5, "raccordi": [1.1, 1.8], "muro": "corten" }
```

`alzata` è il piede del muretto, percorso col monte **a sinistra**, con le sue
quote; `alta` quanto è alto; `fascia` quanto è larga la striscia in piano ai suoi
piedi; `raccordi` in quanti metri il suolo torna quello del prato, davanti e
dietro. Ai capi il muretto gira da solo dentro il pendio. Su una terrazza si
posano anche i riquadri di grigliato e le piattaforme (`Inlay` «incassati»). Di
`corten` il muro ha una lastra ogni 2 m e una lucetta tonda ogni 3,2 (stima).
Nel nucleo: `Terrace` (`domain/src/quay/terrace.rs`), due `Quay`.

**Le piattaforme in piano** fra una scala e l'altra stanno nella lista
`piazzole`, scritte come le banchine; vengono prima delle terrazze e delle
banchine: dove si sovrappongono, ci sono loro. Hanno il muro anche sul primo
lato (una banchina lì ha l'acqua). Nella stessa lista, dopo di loro, **il suolo
sotto le scale che toccano una piattaforma**: una salita sola, larga quanto la
scala, da quota a quota (col `ciglio` finisce al prato com'è). Senza, i primi
gradini restavano sotto l'erba: il reticolo del prato sbaglia fino a mezzo
metro. Le fa lo script (`dug_stairs`).

La lista di Rimini non è scritta a mano: la fa `scripts/banchine_regione.py`
da `rive.json.gz`, una sezione ogni 4 m; ciò che il laser non dice (il
moletto, la rampa, il filo delle scale) è in tabelle nello script, col perché.
Dal ponte di Tiberio al ponte dei Mille, sulle due rive, più il piazzale di
mattoni di piazza sull'Acqua (la sua gradonata sono `pavimenti` sotto
`way/1097840401`). **Più a valle non
c'è**: la banchina si legge bene (mezzo metro sul mare, larga 5 m) ma nessuna
fonte dice da dove ci si scende, e chi ci cadesse non ne uscirebbe.

Accanto a una banchina il reticolo del suolo riprende la quota misurata della
città fin sul muro: via Bastioni sta a 4,4 m, non più a 3,5.

## Le rive ogni mezzo metro

`data/regione/rive.json.gz`, scritto da `scripts/rive_regione.py` (flusso `Rive
Regione`), CC BY 4.0: le quote del suolo sul mare, in centimetri, dallo stesso
laser di `terreno.json.gz` ma con le sue celle vere di 0,5 m, fino a 35 m
dall'acqua (porto canale e vasche del castello). Stessa forma di
`terreno.json.gz`; `null` è fuori dalla striscia.

Che cosa dice, attorno al canale:

| Dall'acqua | Quota mediana | Un decimo sotto | Un decimo sopra |
| --- | --- | --- | --- |
| 0,5-2 m | 0,53 m | 0,47 | 1,49 |
| 2-4 m | 0,60 m | 0,48 | 3,24 |
| 4-8 m | 1,33 m | 0,49 | 4,33 |
| 8-15 m | 2,65 m | 0,81 | 4,42 |
| 15-30 m | 3,08 m | 1,53 | 4,44 |

- **La banchina bassa** (ora nel gioco, vedi sopra): una fascia a circa mezzo metro sul mare, da 3 a
  12 m secondo il tratto, e dietro il muro. Sul reticolo di 10 m del suolo
  spariva.
- **Il bordo dell'acqua di OpenStreetMap va bene**: sta a 1,1 m da quello
  visto dal laser (nove volte su dieci entro 2,8). Non c'è da rifarlo: fra i due ponti la
  sponda della città sta 0,7-1,2 m più dentro, quella del Borgo 0,5-1 m più fuori,
  sempre sotto il metro e mezzo. Spostati i due punti
  alla spalla del ponte di Tiberio e, dal ponte dei Mille in giù, tutto il canale
  di 2,1 m verso la città (lì sbagliavano le due rive insieme: laser e ortofoto).
  Il bacino a monte del ponte di Tiberio, coi suoi prati, è fuori di circa 1,8 m
  sulla riva ovest: lasciato, perché lì il bordo è un prato.
- È un modello del suolo: sotto e accanto ai ponti la quota è inventata fra una
  riva e l'altra. Si vede bene a valle del ponte di Tiberio, lato città, dove
  mostra una scarpata che non c'è: lì c'è il muro.

## I dati aperti del Comune (non ancora letti dal gioco)

In `data/comune/`, scritti da `scripts/comune_rimini.py` (flusso `Comune
Rimini`), CC BY 4.0, «Comune di Rimini»:

| File | Oggetti dentro la mappa | Campi |
| --- | --- | --- |
| `edifici.json.gz` | 5.557 contorni | `FOGLIO`, `NUMERO` (il mappale: ce l'hanno in 5.418) |
| `monumenti.json.gz` | 72 punti | `NOME`, `FONDAZIONE` (il secolo), `USO`, `EPOCA`, `STATO_ATT` (intero, resti della facciata, solo fondazioni…) |
| `parchi.json.gz` | 30 contorni | `DENOMINAZI`, `CATEGORIA` (12 aree verdi; il resto rotonde, percorsi e un ponte) |

Ogni oggetto ha `campi` e `linee` ([latitudine, longitudine]; per un monumento
una linea di un punto solo). In testa: fonte, scheda, licenza, data.

**Gli edifici vanno prima rimessi a posto.** Sono pubblicati 0,91 m troppo a est
e 1,79 m troppo a nord del catasto da cui vengono. Lo dice `da_spostare_m`,
coi metri da sommare:

```python
data = json.load(gzip.open("data/comune/edifici.json.gz"))
east, north = data["da_spostare_m"]["est"], data["da_spostare_m"]["nord"]
outline = [(lat + north / 110_950, lon + east / 79_980) for lat, lon in data["oggetti"][0]["linee"][0]]
```

Lo spostamento è lo scarto mediano fra i loro spigoli e quelli delle particelle
con lo stesso numero, nei quattro riquadri di `data/catasto/`; da un riquadro
all'altro cambia di 0,3 m. Fatto questo, metà degli spigoli cade entro mezzo
metro, e le mura cadono sulle mura dell'ortofoto. Monumenti e parchi vengono
dalla stessa piattaforma e potrebbero avere lo stesso scarto: **non misurato**.

Che cosa correggerebbe, dal più utile:

1. **Le mura**: due contorni lungo il parco Cervi e verso l'anfiteatro, uno a
   sud-ovest, uno al castello, con le torri che sporgono e lo spessore vero (in
   media da 1,6 a 2,5 m); sulla mappa sono linee `barrier=city_wall`. E i muri
   lungo le due rive del canale. `controllo_fonti.py` li riconosce: lunghi,
   sottili, senza un edificio della mappa o del DBTR sotto.
2. **Il mappale di ogni casa**, per incrociare il DBTR (che ha la forma) col
   catasto senza chiedere altre particelle all'Agenzia delle Entrate.
3. **Nomi, secoli e stato dei monumenti**: quale palazzo è del Settecento, di
   quale chiesa resta solo l'abside. La vecchia Pescheria: 1747.

Per i contorni delle case si usi il DBTR, non questi: vedi `docs/FONTI.md`.

## Le fonti nuove contro la mappa di oggi

`python3 scripts/controllo_fonti.py CARTELLA` rifà i confronti di queste quattro
sezioni e salva quattro fogli da guardare: ponte di Tiberio, porto canale, Arco col
parco Cervi, stazione. Non tocca niente. Prima di scaricare un dato nuovo dalla
Regione, `scripts/servizi_regione.py` (flusso `Fonti Regione`) chiede ai suoi
servizi che cosa pubblicano e se copre Rimini: `data/regione/servizi.json`.

## Vasi, cavi, lanterne

Le piccole cose di una via abitata, in `correzioni.json` come punti e linee
nuovi, con le parole della mappa dove ce ne sono (chi le legge:
`osm/src/street_things.rs`; si disegnano in `worldgen/src/street_things.rs`):

```json
"nuovo/borgo-olivo": {
  "_nota": "…", "punti": [[44.0639949, 12.5652108]],
  "man_made": "planter", "width": 0.95, "height": 0.72, "colour": "#b8755a",
  "planter:growth": "standard", "planter:over": 2.0, "planter:leaves": "#8a9478"
},
"nuovo/borgo-cavo-1": {
  "_nota": "…", "punti": [[44.0642764, 12.5640338], [44.0642368, 12.5640382]],
  "power": "minor_line", "height": 5.5, "height:end": 5.55, "cable:sag": 0.12, "cable:thick": 0.03
}
```

- **Un vaso** (`man_made=planter`): `width` e `height` sono obbligatorie (un
  vaso di misura qualunque sarebbe inventato); `planter:shape` `round` o `box`;
  `planter:growth` `bush` (cespuglio), `standard` (un fusto con la chioma),
  `climber` (rampicante); `planter:over` quanto sale sopra l'orlo;
  `planter:leaves` il verde. Ferma chi cammina per quanto è largo il vaso.
- **Un cavo** (`power=minor_line` di due punti con `cable:sag`): quanto sono
  alti da terra i due capi, quanto pende in mezzo, quanto è grosso. Sta sopra le
  teste (almeno 2,6 m) e non ferma niente.
- **Una lanterna vista di giorno**: è la luce di prima (`light_source=lantern`)
  con `light:arm`, quanti metri la sua mensola sporge dal muro. Il punto è dove
  sta il vetro, `light:direction` è dove guarda il muro. Solo quelle con
  `light:arm` si disegnano di giorno.

## Insegne, targhe e civici

Ciò che è scritto sulla città sta in `data/osm/insegne.json`, a parte dai muri
(perché così: `docs/adr/0031-le-insegne-lettera-per-lettera.md`; chi lo legge:
`osm/src/signs.rs`; che cosa può esserci: `rimini_domain::sign`; si disegna in
`worldgen/src/signs.rs`). È una lista di **fronti**, ognuno con le sue insegne:

```json
{
  "fronti": [
    {
      "_nota": "Che casa è; la fonte (file); che cosa è misurato e che cosa è stima",
      "edificio": "way/223827942",
      "da": [44.0600001, 12.5650001], "a": [44.0600902, 12.5651103],
      "insegne": [
        { "dove": "cassonetto@4.2:3-3.6x3.4x0.2 luminosa", "testo": "CAFFÈ CENTRALE",
          "fondo": "#1d4a2f", "lettere": "#ffffff", "cornice": "#8a8a88" },
        { "dove": "lettere@9.1:3.4-3.7x2.6", "testo": "Forno", "lettere": "#2a2624", "carattere": "grazie corsivo" },
        { "dove": "targa@0.6:3.2-3.5x0.7", "testo": ["VIA", "GARIBALDI"] },
        { "dove": "civico@2.9:2.1-2.24x0.16", "testo": "14" }
      ]
    }
  ]
}
```

- **Il fronte**: `da` e `a` sono i suoi due capi, `[latitudine, longitudine]`, il
  **sinistro e il destro per chi lo guarda**. `edificio` dice di che elemento è,
  per chi legge. Ogni insegna si appende da sé al **muro più vicino** che guarda
  dalla stessa parte, entro 2,5 m: chi rimisura la facciata non deve toccare
  questo file. L'altezza parte da dove partono quelle della casa.
- **`dove`** usa le parole dei muri: `tipo@asse:da-a x larghezza x spessore`. Metri;
  `asse` è il mezzo dell'insegna, dal capo sinistro del fronte (anche ripetuto,
  `2.4+3.1*5`); `da-a` piede e cima; lo spessore solo dove c'è.

| Tipo | Che cos'è | Se non lo si dice |
|---|---|---|
| `cassonetto` | una scatola sul muro, o un pannello (spessore 0,02) | spesso 15 cm |
| `lettere` | lettere staccate, una per una | spesse 3 cm |
| `dipinta` | scritta dipinta o adesiva sul muro; con `fondo`, su una fascia dipinta | |
| `vetrofania` | scritta sul vetro di una vetrina (22 cm dietro il filo del muro) | |
| `volant` | scritta sul bordo di una tenda: `fuori=` dice quanto sporge la tenda | |
| `bandiera` | tavola di traverso al muro, si legge dai due lati; la larghezza è quanto è lunga, `braccio=` quanto parte lontano dal muro | spessa 12 cm, braccio 15 |
| `croce` | la croce di una farmacia, di traverso al muro | verde, spessa 14 cm, braccio 25 |
| `totem` | un'insegna in piedi per terra: ferma chi cammina; `fuori=` quanto è lontana dal muro | spessa 20 cm |
| `targa` | lastra di pietra col nome di una via | pietra chiara, lettere scure |
| `civico` | numero di porta su smalto | bianco, cifre blu |

Parole dopo le misure: `luminosa` (di notte fa luce), `fuori=0.1` (quanto davanti
al muro sta il suo dietro: sopra una cornice, una lesena), `dietro=4.4` (in fondo a
un portico), `verticale` (una lettera sotto l'altra), `coricata` (si legge dal
basso in alto, di fianco), `tonda` (un disco, o un ovale), `arcuata=0.9` (tonda in
alto, come nell'arco di una porta: quanto sale l'arco).

- **`testo`**: una riga, o una lista di righe. Una riga può essere un oggetto con le
  sue misure: `{ "testo": "dal 1925", "alta": 0.09, "larga": 0.8, "posto": [0.4, 0.05],
  "carattere": "grazie corsivo", "colore": "#aa2020" }`: altezza delle maiuscole,
  larghezza da capo a capo, il posto del suo mezzo (metri a destra del mezzo
  dell'insegna, piede delle lettere sopra il piede dell'insegna). Ciò che non è
  scritto viene da solo: righe in fila e centrate, grandi quanto ci sta.
  `lettere`, `dipinta`, `vetrofania` e `volant` di una riga sola **riempiono**
  l'altezza e la larghezza dette: si misurano dal piede alla cima delle maiuscole.
- **Senza `testo`** l'insegna è vuota: si fa così quando c'è e **non si legge**. Il
  rapporto le conta. Non si indovina un nome.
- **`carattere`**: `lineare`, `grassetto` (se non lo si dice), `grazie`; dopo,
  `corsivo` lo inclina. Sono i nostri caratteri, non quelli dell'insegna.
- **Colori**: `lettere`, `fondo` (la faccia), `cornice` (i fianchi e un orlo di 2 cm
  sulla faccia). `campi`: pezzi della faccia d'un altro colore, sotto le lettere:
  `[{ "posto": [0, 1.1], "largo": 0.5, "alto": 0.6, "colore": "#1b1f4a" }]` (il
  mezzo, come il posto di una riga). `rilievo`: lettere spesse su un cassonetto.

Che cosa viene scartato, e detto nel rapporto (`rimini-tools check`, riga «insegne,
targhe e civici: …», poi i motivi, «fronte 3 insegna 2 way/…»): una parola che non
è fra queste; un testo con un segno che i nostri caratteri non hanno; un **telefono**
(sei cifre di fila) o un **indirizzo web**; ciò che sporge più di 20 cm sotto i
2,2 m; misure senza senso; nessun muro entro 2,5 m. Una scartata non toglie le
altre. Sopra i 2,2 m niente ferma chi passa.

Non si scrivono: marchi disegnati (si scrive il nome), nomi di persone sui
campanelli e sugli studi, manifesti, menu, graffiti.

## Il Borgo San Giuliano

**Contorni.** Sulla mappa gli isolati del Borgo stanno circa 0,9 m più a sud
del catasto e tengono dentro le gronde (mediana su 303 lati; 0,3 m di gronda):
via Marecchia veniva larga 3,0 m invece di 4,0 (mediane). I contorni di 26 isolati sono
stati rimessi sui muri del catasto (`punti`), lato per lato dove il catasto ha
un muro parallelo entro un metro, gli altri spostati dello stesso tanto. Le
fotografie dell'autore lo confermano: il selciato steso in pianta, da muro a
muro, fa 3,9 m (± 0,15).

**Case.** Una per particella (`case` con la sua `pianta`), 263 (sette particelle
senza terreno proprio — scale, passaggi — le riempie l'isolato). Ventiquattro,
lungo via Marecchia, sono misurate su due fotografie dell'autore: la macchina
di ognuna è stata ricavata dai confini del catasto lungo i due fronti (scarti
entro 12 punti dell'immagine), i muri raddrizzati in scala, e lì si leggono
aperture, zone, gronde. Le altre hanno misurati i confini, l'altezza e il
tetto; colori, finestre, porte, persiane e gronde sono **stime**, tirate a
sorte dai tipi che si vedono in quelle due fotografie, e ogni nota lo dice.
Lo sporco (`patina`) è solo sugli otto fronti dove una delle due fotografie lo
mostra.

**I muri dipinti** del Borgo sono opere di artisti: non si copiano. Dove una
fotografia ne mostra uno ci sono una o due campiture lisce di colori qualunque.

**Viale Tiberio**, dal ponte alla rotatoria, si misura su 66 fotografie: una
ripresa sola che cammina lungo il viale (viste larghe 100 gradi, focale 805 punti
su 1915, presa da 2,5 m). Le pose sono state risolte insieme: 2.241 punti legati
fra una foto e l'altra (scarto mediano 0,2 punti), appoggiati agli spigoli del
catasto e alle strisce dell'ortofoto (entro 0,3 m). Da lì ogni facciata si stende
in scala, anche curva, e si legge al decimetro. Per ora ci sono il palazzo tondo
con la sua ala bassa (`nuovo/tiberio-palazzo-tondo`) e le due case di fronte,
all'angolo di via San Giuliano (`relation/2970118`, particelle 144 e 1995).

**Orti e giardini.** Fra le case di via Marecchia e il muro sull'acqua non c'è
una passeggiata: il catasto e l'ortofoto mostrano giardini stretti, uno per
casa, e una fotografia dell'autore dal ponte di Tiberio li mostra chiusi da
muretti, reti verdi e siepi. Sono in `correzioni.json` come
`nuovo/borgo-giardino-…` (il prato, dove l'ortofoto è verde),
`nuovo/borgo-divisorio-…` (sul confine fra due particelle) e
`nuovo/borgo-cinta-…` (verso l'acqua). Il posto è misurato, che cosa li divide
e quanto è alto è una **stima**. A levante della rampa la cinta sta da 1 a 4 m
dentro il confine: lì il terreno del gioco comincia a scendere prima del muro
vero.

**Chiesa di San Giuliano.** La mappa ne disegna un contorno solo. Il laser
nazionale ne vede sei corpi: navata (12,1 × 23 m, colmo 14,8, gronda 12,4),
presbiterio con l'abside tonda (colmo 13,1), un corpo basso a una falda lungo
il fianco sud-ovest (da 10,9 a 9,2 m), quattro cappelle verso la via (8 m), e
il campanile, che la mappa non ha: lato 4,8 m, cima a 23,4. Quote ± 0,2 m,
contorni ± 0,5. Tutto ciò che si vede da terra — mattoni, porta, finestre, cella
campanaria — è una **stima**: nessuna fotografia libera a disposizione.

**Selciato.** Letto stendendo in pianta le due fotografie: carreggiata di
mattonelle a lisca (file di 12 cm a 45°, mattonelle da 12 a 35 cm, le punte a
ponente), larga 2,8 m nel tratto stretto e 4,5 davanti a via Monviso; una guida
di 10 cm; poi le stesse mattonelle di traverso fino ai muri. Nelle altre vie
è una stima.

## Le luci della notte

Le luci della città sono dati (ADR 0020): il tipo è `rimini_domain::light::Light`,
l'elenco intero lo dà `light::of_the_town`. Di ognuna si sa chi la dice:

| Da dove viene | Quante a Rimini | Che cosa è sicuro |
|---|---|---|
| dalla mappa: i lampioni (`highway=street_lamp`) e le torri faro (`tower:type=lighting`) di OpenStreetMap | 149 | il posto; altezza, colore e portata sono stime, salvo dove qualcuno ha misurato il palo |
| viste: su fotografie libere, dell'autore o di KartaView | 54 | il posto, con l'errore scritto nella nota di ognuna; inclinazione, apertura e portata sono stime |
| stimate | 2622 | niente: sono dove le metterebbe chi progetta un impianto così |

Una luce vista si scrive in `correzioni.json` come un punto nuovo:

```json
"nuovo/arco-faro-piedritto-1": {
  "_nota": "SI VEDE acceso a terra … STIMA: inclinazione, apertura, portata.",
  "punti": [[44.0569427, 12.5711929]],
  "light_source": "floodlight",
  "light:height": 0.05,
  "light:direction": 312,
  "light:tilt": 72,
  "light:beam": 70,
  "light:range": 22,
  "light:colour": "#ffd7bc"
}
```

| Chiave | Che cosa dice |
|---|---|
| `light_source` | `floodlight` = faro al piede di ciò che illumina; `lantern` = lanterna o lampada sul muro di una casa |
| `light:height` | quanto è alta da terra, in metri |
| `light:direction` | da che parte guarda (una lanterna: da che parte guarda il suo muro), gradi da nord in senso orario |
| `light:tilt`, `light:beam` | di un faro: quanto guarda in su e quanto è largo il cono, in gradi |
| `light:range` | fin dove arriva, in metri (senza: 20). Una luce che arriva più lontano è più forte |
| `light:colour` | il colore (senza: quello dei lampioni, `LAMPLIGHT`) |
| `light:known=estimated` | nessuno l'ha vista: messa perché una lì ci deve essere |

Un lampione su palo resta `highway=street_lamp`: è una cosa che sta in strada, si
disegna anche di giorno e fa luce perché c'è. Una luce scritta male si lascia
fuori e si dice nel rapporto («luce dalle misure senza senso»).

**L'Arco d'Augusto.** Dodici fari, otto visti e quattro stimati, e quattro lampade
viste sulle case. La fotografia notturna (dell'autore, non è nella repo) è
presa da fuori le mura: con venti punti noti dell'Arco si ricavano posizione e
focale della fotocamera (scarto medio 4 punti dell'immagine su 800) e da lì il
posto a terra di ogni punto luminoso. Cinque fari si vedono accesi (uno nel
fornice, due davanti al piedritto destro, uno per ogni moncone di mura), uno si
capisce dalla chiazza chiara sui ruderi, due stanno in cima al palo che si vede
nelle fotografie di giorno dell'autore. La faccia dell'Arco però è chiara quasi
uguale dal piede ai merli: la luce grande viene da lontano e dal basso, da
qualcosa che nella foto non si vede. Quei proiettori, due per parte, sono
**stimati**. Colori: bianco freddo nel fornice (`#bddcff`), bianco caldo sulla
pietra (`#ffd7bc`), giallo sui mattoni delle mura (`#ffb854`), scelti perché la
cattura dia i numeri della foto: faccia (222,197,171) contro (222,189,157), mura di
destra (189,110,57) contro (174,118,48); il moncone di sinistra viene più chiaro
del vero, (235,163,82) contro (187,124,55).

**Le altre luci viste** (31/12/2026) vengono da undici fotografie serali di
Wikimedia Commons, tutte con licenza libera letta file per file (`CREDITI.md`):

- **Piazza Cavour non ha lampioni**: la illuminano proiettori fra i merli
  dell'Arengo e sotto quelli del Podestà, che guardano in giù. Sul selciato la
  luce è gialla (227 186 113). Il portico dell'Arengo è acceso dentro; quello del
  teatro ha una lanterna più bianca per campata; due proiettori stanno sulle case
  accanto alla Pescheria, che dentro è gialla da cima a fondo.
- **Piazza Tre Martiri**: i pali a due bracci erano già sulla mappa; in più due
  proiettori sulle case accanto alla chiesa e uno, che non si vede, per il
  tempietto.
- **Duomo**: facciata illuminata di fronte, più fredda della strada. **Castel
  Sismondo**: fari a terra lungo il piede delle mura, luce fredda e radente.
  **Ponte di Tiberio**, lato parco: fronte bianca uguale da una riva all'altra,
  volte buie. Di questi si vede che cosa illuminano, non dove stanno: il posto è
  una **stima**, e il ponte avrà un impianto nuovo.

Di giorno si disegnano (`worldgen::fixtures`) le lanterne e i proiettori *visti*, coi
loro bracci; mai quelli stimati, né i fari incassati nel suolo. Un palo che
regge proiettori è un punto suo: `lampione=palo dei proiettori` con `height`.

**Dati pubblici cercati, e non trovati.** Il catalogo dei dati aperti del Comune
non ha niente sull'illuminazione (cercato il 31/12/2026: zero insiemi); fra i
servizi della Regione non si vede un livello di pali o lampioni; del censimento
nazionale PELL dell'ENEA non si è trovato uno scarico aperto coi punti. Restano i
lampioni di OpenStreetMap: pochi in centro, tanti vicino alla stazione e a sud
delle mura.

**Le stime** (`crates/domain/src/light/usual.rs`) seguono i progetti che il Comune
pubblica per i suoi impianti nuovi: pali di 8 m ogni 20 m lungo le strade, 5 m
lungo le ciclabili, 3-4 m nel verde, tutti a 3000 K
([stadio e via Lagomaggio](https://comune.rimini.it/sites/default/files/2023-12/17_RI5_pubblica_illuminazione.pdf),
[via Coletti](https://www.comune.rimini.it/sites/default/files/2023-12/24_Elab_1C%20-%202023-07-25_Prot_260767_CON_OMISSIS.pdf),
[viale Siracusa](https://www.comune.rimini.it/sites/default/files/2024-03/D12_Relazione_specialistica_illuminotecnica_2024_02_20.stamped_0.pdf)):
solo le misure, niente di copiato. I lampioni che la mappa ha dicono lo stesso:
uno ogni 18-24 m, da una parte sola.

| Dove | Che cosa si mette |
|---|---|
| strada carrabile larga almeno 7 m, o di 5,5 m senza case accanto | palo di 8 m ogni 20 m; sui due lati, alternati, da 9 m in su |
| strada stretta e via pedonale | lanterna sul muro a 5 m (o 70 cm sotto la gronda) ogni 26 m, una di qua e una di là |
| piazza da 1.200 m² | file di pali di 6 m ogni 18 m, come in piazza Tre Martiri; niente entro 32 m da un faro visto (chi ha guardato lì i pali non li ha visti); attorno, da 400 m², lanterne sui muri |
| ciclabile | palo di 5 m ogni 20 m |
| vialetto di un parco | palo di 3,5 m ogni 20 m |
| portico | una lampada ogni 10 m, due metri sotto il portico, a 3,3 m |

Mai vicino a una luce che c'è già. Per sostituirle: scrivere quelle vere, o
fotografarle di sera.
