# Architettura

## L'idea in tre righe

La città è **dati validati** (`domain`), il suo aspetto è **geometria
generata** da quei dati (`worldgen`, `materials`), e tutto ciò che tocca il
mondo esterno — file di mappa, fotografie, finestra, tastiera — sta in
**adattatori** che si possono cambiare senza toccare il resto.

```
                    ┌────────────────────────── rimini (src/main.rs) ──┐
                    │  radice di composizione: sceglie mappa e texture │
                    └──────┬─────────────┬──────────────┬──────────────┘
                           │             │              │
   adattatori   rimini-osm │  rimini-scans│   rimini-client (Bevy)
   guidati      (mappa da  │  (texture    │   adattatore guida: finestra,
                 Overpass) │   da foto)   │   camera, tasti, scritte
                           │             │              │
   applicazione            └──── rimini-app ────────────┤   Exploration, porte
                                      │                 │
   puri          rimini-domain ◄──────┴── rimini-worldgen ◄── rimini-materials
                 città, forme,            geometria             texture dipinte
                 camminata, sole          (mesh per superficie)
```

Le frecce delle dipendenze puntano **verso l'interno**; `cargo xtask arch`
controlla la tabella in `xtask/src/main.rs` a ogni build della CI.

## I crate

| Crate | Che cosa fa | Dipende da |
|---|---|---|
| `rimini-domain` | Forme (`Polygon`, `Polyline`), la città (`City` con edifici, strade, aree, barriere, oggetti, luoghi, monumenti), il camminatore, il sole, la proiezione geografica. Puro e deterministico. | `glam`, `libm`, `thiserror` |
| `rimini-materials` | I materiali (`Surface`) e le loro texture dipinte in codice (colore, rilievo, ruvidezza). | niente |
| `rimini-worldgen` | Dalla città ai triangoli: facciate, tetti, suolo, acqua, alberi (un tronco per ognuno, e poche chiome ripetute, portate alla misura di ogni albero: `trees.rs`, `grove.rs`, ADR 0014), mura, arco, ponte (`stone_bridge`: con le sue arcate misurate e ciò che vi è scolpito, se qualcuno le ha misurate). Restituisce mesh per cella di 80 m e per materiale. | domain, materials, `i_overlay`, `i_triangle` |
| `rimini-app` | Il caso d'uso: `Exploration` (camminatore + ora del giorno + comandi) e le porte (`CitySource`). | domain |
| `rimini-osm` | Legge la risposta JSON di Overpass (anche gzip) e ne fa una `City`, con un rapporto di ciò che ha scartato. Sopra la mappa mette `correzioni.json`; sotto, ciò che la Regione ha misurato dall'alto: altezze per edificio (`measures`) e cella per cella (`heights`), con cui divide gli isolati nei loro corpi (`volumes`, ADR 0006) e mette le gronde che nessuno ha misurato a mano (`eaves`, ADR 0015), i corpi che qualcuno ha disegnato sulla foto, alti quanto li dice il rilievo (`drawn_bodies`), le case che qualcuno ha descritto una per una dentro un isolato (`houses`, ADR 0010: ognuna diventa un edificio a sé; i suoi muri apertura per apertura: `seen`), ciò che la mappa non ha o disegna altrove (`added`, ADR 0013), e la foto aerea, da cui prende il colore di ogni tetto e se è di coppi (`photo`, ADR 0007); forma, colmo e pendenza dei tetti che il rilievo lascia misurare (`roofs`, da `data/regione/tetti.json.gz`) e quelli visti a occhio (`seen_roofs`); ciò che sta sui tetti, visto dall'alto o stimato con la regola del nucleo (`on_roofs`, ADR 0017). Dai punti e dalle corsie della mappa ricava la segnaletica (`RoadMark`); da `pavimentazioni.json` ciò che è disegnato nei lastricati (`pavings`, `Inlay`) e come sono posati cubetti e lastre (`Bed`); dal rilievo del terreno il suolo e il livello dell'acqua (`terrain`, ADR 0008). | domain, app, `serde`, `i_overlay`, `jpeg-decoder` |
| `rimini-scans` | Legge i set fotografici da `assets/materials/` (JPEG) e ne fa texture come quelle dipinte. | materials, `jpeg-decoder` |
| `rimini-client` | Bevy: caricamento in un filo a parte, mesh e materiali, cielo e sole, tasti e mouse, scritte, catture automatiche. | domain, app, worldgen, materials, `bevy` |
| `rimini-tools` | Riga di comando: statistiche, pianta SVG, elenco dei luoghi, texture in PNG, l'esportazione della città per il browser (`web`, ADR 0005) e il pacchetto della mappa per un altro programma (`pack`: glTF 2.0 e dati in JSON, ADR 0012, contratto in `docs/PACCHETTO.md`). | tutti tranne client |
| `rimini-web` | Il piccolo server dell'anteprima nel browser: file statici, senza password. Non conosce la città. | `tiny_http` |
| `rimini` | Il programma: incorpora l'istantanea, sceglie le fonti, avvia il client. | tutti |

## Convenzioni di misura

- **Pianta**: `Vec2` = (est, nord) in metri dall'origine della città (il
  centro degli edifici). I contorni girano in senso antiorario.
- **Mondo 3D**: (est, su, **sud**): `to_world(pianta, quota) = (x, quota, −y)`.
  È il sistema di Bevy con il nord verso −Z.
- **Direzioni**: imbardata 0 = nord, positiva verso ovest; le bussole a
  schermo usano i gradi da nord in senso orario (`bearing_degrees`).
- **Tempo**: passi fissi, `TICK_RATE = 120` al secondo.
- **Texture**: u verso destra, v verso il basso; normali in convenzione
  OpenGL; nel terzo file rosso = occlusione, verde = ruvidezza, blu = metallo.
- **Quote**: metri sul mare. Il suolo è un reticolo di triangoli
  (`Terrain`, ADR 0008) e `City::ground(punto)` ne dà la quota; lastricati e
  marciapiedi stanno sul suolo, le carreggiate d'asfalto un cordolo più in
  basso (`KERB`, 12 cm), l'acqua al livello misurato. Chi cammina ha i piedi
  sul suolo, o sul pavimento più alto che un passo raggiunge
  (`City::support`: gradini, portici, banchine). Una città senza rilievo è piatta a quota 0, con l'acqua 3 m
  sotto: così è il borgo di prova.

## Stati non validi non rappresentabili

| Dato grezzo | Tipo validato | Che cosa garantisce |
|---|---|---|
| lista di punti | `Polygon` | ≥ 3 punti distinti, area ≥ 0,2 m², antiorario, non intrecciato, riquadro già calcolato |
| lista di punti | `Polyline` | ≥ 2 punti distinti, lunghezza > 0 |
| una luce della notte: che cos'è, dove, quanto alta, da che parte guarda, colore, portata, chi lo dice (`LightSpec`) | `Light` con `LightKind` e `light::Known` | sta fra terra e 40 m, arriva fra 0,5 e 120 m, un faro o una lanterna guardano da qualche parte; si sa sempre se è della mappa, vista o stimata. Tutte insieme le dà `light::of_the_town` (ADR 0020) |
| `BuildingSpec` | `Building` | impronta valida ≥ 3 m², altezza, piani, tetto, finitura e colore sempre presenti (dati o stimati, e si sa quale: `HeightSource`) |
| i due capi del fronte di una casa dentro un isolato, quanto è profonda, che cosa se ne è visto (`LotSpec`, `HouseLook`) | `Lot` (dentro `Building`; più case di un isolato: `lot::fitted`) | i capi stanno sul muro dell'isolato, il fronte è largo almeno 2,5 m e non gira l'angolo, le finestre contate ci stanno e la porta è in uno dei loro assi; due case dello stesso isolato non hanno mai un pezzo di muro in comune. Porta, piano terra e persiane sono `enum` (`Door`, `GroundFloor`, `Shutters`): «nessuno l'ha detto» è un caso a sé |
| l'edificio da cui un passaggio ha ritagliato un pezzo | `Whole` (dentro `Building`), `WallOfWhole` | un pezzo sa di che edificio è, e un suo muro di quale muro dell'edificio intero fa parte (anche in fondo a un portico): tutti i pezzi prendono aspetto e case della schiera dall'edificio intero, mai dal proprio numero |
| che cosa c'è nei muri di una casa, apertura per apertura | `SeenWalls` con `OpeningSpec`, `Side` (dentro `Building`, col suo `Lot`) | la casa ha un fronte e dei lati; ogni apertura sta nel suo muro, sotto la gronda, fuori dalle altre; un muro che nessuno ha visto è liscio, uno visto e senza aperture è un caso a sé; un balcone (`BalconySpec`) sta sul suo muro, sopra le teste |
| di che cosa è fatto un muro o una ringhiera | `BarrierMake` (dentro `Barrier`) | spessori, copertina, passo dei montanti e altezza all'altro capo che un muro può avere; un muro spesso ferma alle sue facce |
| punti, tipo, larghezza | `Street` | linea valida, larghezza fra 1,2 e 40 m, pavimentazione sempre definita; corsie e senso unico se la mappa li dice; il colore visto dall'alto e ciò che sta ai lati, se qualcuno li sa |
| il colore in cui si è visto il suolo di una piazza | `Tone` (dentro `Area`) | si sa sempre da dove: dall'alto (un'indicazione) o da terra (il colore della pietra) |
| che cosa sta ai lati di una carreggiata, fascia per fascia, fino alle case | `Beside` con `Strip` e `Make` (dentro `Street`) | al più otto fasce, ognuna di pietra e larga fra 8 cm e 6 m; almeno una cosa è detta |
| un chiusino tondo o la griglia di una caditoia | `Cover` | un posto, una misura fra 8 cm e 2 m, una direzione se ha gli angoli |
| la linea di una sponda e di che cosa è il suo muro | `Bank` | una linea vera; sa quale bordo d'acqua è suo |
| tipo, punto, direzione, larghezza | `RoadMark` | strisce pedonali, stop o precedenza: direzione che esiste, larghezza positiva |
| capi e larghezza; centro, raggio e fascia; centro, disco, punte e raggi | `Inlay` | una fascia ha una lunghezza e si vede; un anello è più largo della sua fascia; i raggi di un sole escono dal disco e sono tra 3 e 64; fasce e anelli dicono di che pietra sono (`Stone`: chiara, grigia, scura, vernice bianca o gialla, o grigliato di ferro nella sua cornice: `Inlay::boards` ne mette una fila lungo una linea) |
| contorno e verso; centro, raggio e quanti ventagli; contorno | `Bed` | un pezzo di piazza vero, archi che guardano da qualche parte, ventagli che fanno il giro (fra 3 e 128); giunti di malta. Dove nessuno ha guardato, una piazza ad archi è posata lungo il suo lato lungo |
| il bordo di un tetto visto dalla strada; pluviale, zona, cassetta di fiori su un muro | `RoofEdge` con `Soffit` (dentro `HouseLook`), `Hung` con `Downpipe`, `Patch`, `FlowerBox` (dentro `SeenWalls`) | un tetto sporge fra 5 cm e 1,2 m, dai fianchi per conto suo; ciò che sta su un muro sta dentro il muro e sotto la gronda |
| il percorso di un fronte che gira con la via o attorno a uno spigolo | `FrontLine` con `Spot` (dentro `SeenWalls`, da `HouseLook::curved`) | corre sul contorno della casa da un capo all'altro, senza spigoli oltre i 60 gradi e senza portico; ogni metro ha il suo posto, la sua direzione in fuori e il suo sguardo |
| un vaso con la sua pianta | `Planter` con `PotShape`, `Growth` (dentro `PropKind::Planter`) | larghezza, altezza e pianta che un vaso ha; ferma per quanto è largo |
| un'insegna, una targa, un numero civico: che cos'è, dove sul muro, quanto grande, che cosa dice riga per riga, in che carattere e colori, se è luminosa (`SignSpec`, `LineSpec`, `Field`) | `Sign` con `SignKind`, `Outline`, `Line` | misure che un'insegna può avere; ciò che sporge più di 20 cm sta sopra i 2,2 m; solo caratteri che i nostri font hanno, mai telefoni né indirizzi web; i pezzi d'un altro colore stanno sulla sua faccia. «Non si legge» è un'insegna senza righe. Un totem ferma chi cammina (`Sign::stands`), una luminosa è una luce (`Sign::light`) |
| un cavo fra due case | `Cable` | due capi sopra le teste, anche nel mezzo dove pende |
| che cosa c'è a terra | `Paving` | asfalto, selciato, cubetti a file, porfido ad archi, lastre, lastre a spina, mattonelle a lisca, lastre segate a corsi, granito, ciottoli, tavole, ghiaia, cemento, mattoni, grigliato, prato consumato: `is_stone` dice se è pietra (a raso da muro a muro, con un colore che si vede dall'alto) |
| centro, lati, raggio, verso della porta, muri, cupola, colori | `Temple` | tra 4 e 16 lati uguali, pianta tra 1 e 15 m di raggio, muri in cui si entra, una cupola che non è una guglia; il contorno è già calcolato |
| verso, archi, pavimento, imposta, pilastri, profondità, cornice, file di finestre | `ArcadeFront` (dentro `Building`) | un muro dell'edificio che guarda da quella parte, archi larghi almeno 1,2 m che stanno sotto la loro cornice, finestre una fila sopra l'altra; interasse e raggio sono già calcolati |
| come sono fatti gli altri muri di un palazzo con la facciata misurata | `Sides` (dentro `Relief`): qualunque, oppure come la facciata con le loro file di finestre (`SideRow`) | file una sopra l'altra, sotto la cima del muro, finestre che non si toccano; merli e pietre continuano col passo della facciata (`Battlements::along`, `StoneRow::along`) |
| ciò che qualcuno ha visto in un muro preciso di un palazzo: polifore, aperture a tutto sesto, la scala costruita contro di esso | `SideWall` con `Arched` e `Flight` (dentro `Relief`); `Openings` è ciò che ne tocca a un tratto di muro | il muro esiste e non è la facciata sul portico, nessun muro è descritto due volte; ogni apertura sta nel suo muro, sotto la cima, staccata dalle altre; una scala sta contro il muro e non è più ripida dei suoi gradini |
| la terrazza davanti a un fronte, e la prima rampa di una scala che gira l'angolo | `Terrace` (dentro `Relief`), `CornerFlight` (dentro `Flight`) | una terrazza c'è solo davanti a gradoni lungo il fronte, profonda da 0,3 a 20 m; la prima rampa finisce sotto la seconda e non è più ripida dei suoi gradini. Ciò che si calpesta (`Tread`: gradini, terrazza, pavimenti, con pianta e quota) si chiede al fronte dicendogli com'è il suolo; a che quota sta un edificio lo dice `standing::level` |
| leone, lapidi e arco di una scala contro un muro | `Trim` con `Tablet` e `UnderArch` (dentro `Flight`) | lastre dentro la faccia del ripiano; un arco che sta sotto la sua rampa e sotto cui passa una persona |
| stipiti, conci, fascia curva e cancello di una porta | `Portal` con `Hood` (dentro `Gothic`) | una ghiera che non si stringe verso la chiave, una fascia sopra di essa, un cancello sotto l'imposta |
| i gradini di una scala disegnata dalla mappa come una linea | `Walkway::climbing` da un `Ascent` (`floor/ascent.rs`) | alzate tutte uguali che una gamba sale, mai sotto il terreno; dove il terreno non sale non è una scala |
| merlo di mezzo a gradini, timpani, cornice di archetti, grate, buche pontaie, colori di ghiere e copertine | `Gothic` con `HighMerlon`, `Archetti`, `Grate`, `Putlogs` (dentro `Relief`); `MerlonPlace` è dove sta ogni merlo e quanto sale | il merlo di mezzo vuole merli in numero dispari e un vano da ogni parte; gli archetti stanno tra l'ultima apertura e la cima del muro; le grate poggiano sotto l'imposta e il cancello è un'arcata che c'è; un timpano vuole i merli |
| la scala a due rampe davanti a una porta; la terrazza del vicino su cui un fronte sta | `Ramps` (`Stair::Ramps`), `CommonFoot` | rampe non più ripide dei loro gradini, che non salgono più del pavimento; una linea davanti al fronte, e solo per chi non ha una terrazza sua |
| i fianchi a cui gira un portico: archi, finestre, pluviali, e se dietro il portico finisce o continua sulla strada | `Flank` con `FlankArch` e `Beyond` (dentro `Relief`); `Turned` è ciò che ne tocca a un tratto di muro | solo con l'ordine di lesene e su uno spigolo retto; archi uno dopo l'altro lungo quel muro, con un pilastro fra l'uno e l'altro; finestre staccate fra loro e dai pluviali |
| un fronte senza archi i cui muri sono tutti «come i lati» | `ArcadeFront` senza portico (`is_walled`): una torre, un corpo basso | niente di ciò che ha solo un portico (volte, finestre sugli archi, parete di fondo); le misure di un portico che non c'è sono azzerate, le finestre scritte per il fronte passano al muro che guarda da quella parte |
| fronte a tre fornici, archi dei fianchi e del fondo, quote, banchi di una loggia aperta | `Loggia` (dentro `Building`, che ne prende contorno e gronda) | archi e lesene uno accanto all'altro dentro il fronte; archi dei fianchi larghi almeno 1,2 m; quote una sopra l'altra e nessun arco nella cornice; banchi che lasciano un corridoio. Ciò che vi sta in piedi (`Loggia::stands`) è una lista sola, per chi disegna e per chi cammina |
| facciata a tre archi e quattro semicolonne, fianchi ad arcate, chiesa vecchia, abside, campanile, ciò che è rimasto a metà sopra la cornice | `Basilica` (dentro `Building`, che ne prende contorno e gronda) | la chiesa vecchia sta dentro il rivestimento; colonne e archi uno accanto all'altro nella facciata, archi sotto l'architrave; tutti gli archi di un fianco dentro il fianco; quote una sopra l'altra; il campanile sta sulla chiesa e sale oltre il tetto |
| sala a molti lati, lanterna, rosone, avancorpo e ali di una chiesa | `Church` (dentro `Building`, che ne prende contorno e gronda) | spigoli che girano attorno a una sala dietro il fronte; quote una sopra l'altra; rosone dentro il fronte, sopra l'avancorpo e sotto il fregio; ali fuori dalla sala e più basse |
| forma, verso del colmo, pendenza di un tetto misurato dall'alto | `RoofSurvey` (dentro `Building`; `RoofForm`: terrazza, falda unica, due falde, padiglione) | un verso che esiste, una pendenza che un tetto può avere (da 0,05 a 1,5), un colmo che sta sul suo tetto (oltre i sette decimi verso il bordo è una falda unica, e va detta così); ciò che è scritto della forma vince: una misura d'altra forma non resta nell'edificio |
| ciò che sta su un tetto: comignolo col suo cappello, canna, abbaino, lucernario, pannelli solari, altana, terrazzino a tasca, torrino, macchina | `OnRoof` con `OnRoofSpec`, `OnRoofKind`, `Known` (dentro `Building`, con `Building::put_on_roof`) | misure che una cosa così può avere; sta tutta sul suo tetto (al più 15 cm oltre il filo del muro) e non al posto di un'altra; un lucernario e un terrazzino non hanno un'altezza; si sa sempre se qualcuno l'ha **vista** o è **stimata** |
| di che cosa è fatta una cosa (per colpi, urti, shader) | `Matter` (nucleo); nel mondo generato ogni pezzo è (`Surface`, `Matter`, geometria) | ogni superficie ha la sua materia; chi è disegnato in un modo e fatto in un altro lo dice (`Chunk::made_of`); ogni materia sa come cede e se ferma un corpo |
| vasche, tamburi, pigna, cannelle e paracarri di una fontana | `Fountain` (un `Monument`) | vasche una dentro l'altra e ognuna più alta di quella attorno; tamburi che stanno l'uno sull'altro ed escono dall'acqua; pigna su un collo su una calotta; cannelle sopra l'acqua in cui versano; paracarri fuori dalla vasca |
| basamento e figura di una statua | `Statue` (un `Monument`) | zoccolo e cornice larghi almeno quanto il fusto e non più del triplo; spigoli tagliati per meno di mezza faccia; un po' di fusto tra zoccolo e cornice; la figura è una posa e un'altezza, mai un ritratto |
| portico su pilastri con la trave piatta: pilastri uno per uno, ringhiere, gradini, pavimento, capi, parete di fondo | `Colonnade` con `Arm`, `ColonnadeSpec`, `End` (dentro `SeenWalls`) | corre una volta sola lungo il fronte o un fianco; pilastri dentro il loro tratto e con un varco fra l'uno e l'altro; dietro i pilastri ci passa una persona; niente ringhiera davanti a una scala; aperture sotto la trave; i capi aperti seguono il fianco vero della casa, anche sghembo |
| forma degli archi (tutto sesto o acuti a due centri), semicolonne, gradoni, polifore, merli, file di pietre | `ArchShape`, `Order`, `Stair`, `Polifora`, `Crown`/`Battlements`, `StoneRow` (dentro `ArcadeFront`) | un arco acuto sale almeno quanto uno tondo e non oltre tre volte la mezza luce; le volte a crociera solo su archi tondi; polifore sopra la cornice, fuori dalle testate e dalle altre aperture; merli su un parapetto sopra le finestre, con un vano fra l'uno e l'altro |
| rientranza delle tende, cornicione, volte, bugnato e colonne d'angolo, nicchia, pluviali, aperture della parete di fondo | `Relief` (dentro `ArcadeFront`) | tende dietro il filo del muro; cornicione sopra le finestre; colonna che sta nel suo pilastro e sotto la cornice; nicchia sopra il portico e fuori dalle finestre; pluviali dentro la facciata, mai davanti a un vano né giù per un arco; porte che partono dal pavimento, aperture sotto gli archi e mai una sull'altra; si sa già se la facciata gira ad angolo retto ai due capi |
| dove guarda il fronte, aperture dei due fronti una per una (archi, porte ad arco, porte, finestre), lesene, zoccolo, trabeazione, attico, parapetto, orologio | `Elevation` (dentro `Building`; `Bay`, `Pilaster`, `Parapet`, `Clock`) | un muro che guarda da quella parte; ogni apertura dentro il suo edificio e sotto la trabeazione, un arco che ha posto per il suo mezzo cerchio, nessuna dentro un'altra; lesene dentro il fronte e mai davanti a un'apertura; un quadrante che sta nella sua edicola |
| corpi in fila, navata, due ordini di colonne, archi, finestroni e porte del portico, timpano, campate dei fianchi | `Playhouse` (dentro `Building`, che ne prende contorno e gronda) | corpi uno dietro l'altro; una navata più stretta dei corpi e più alta dei muri; ogni ordine in piedi sul precedente; archi che passano tra le colonne e sotto la trabeazione; portico con posto fra i suoi due muri; lunette e orologio dentro il timpano; ogni campata dentro un corpo solo, senza toccare la vicina, aperta solo dove dà nel portico; ciò che nessuno ha visto è un caso a sé (`Ground::Blank`, `Above::Blank`) |
| piede e cima di ciò che sta in piedi; contorno, quota e sotto di ciò su cui si sta; alzata, pedata e numero dei gradini | `Reach`, `Obstacle`, `Floor`, `floor::flight`, `Walkway`, `Access` (nucleo, `floor`; ADR 0011) | una cima sopra il suo piede; un pavimento con una quota, e il suo sotto più in basso; gradini che una gamba sale (alzata fino a 30 cm, pedata da 20) e mai più di 60; un ostacolo dice da dove misura le sue quote (`Datum`), che cosa ferma (`Against`) e di che cosa è fatto (`Matter`); ciò che regge è un caso a sé dal suolo (`Support`) |
| linea di un binario; contorno e quote di un marciapiede dei binari | `Track`, `Platform` con `Slice` (`domain/src/railway.rs`) | un binario lungo almeno 2 m; un marciapiede alto fra 0,2 e 1,6 m sul suolo o con le quote lette dal rilievo, in ordine e mai più ripide del 15%. Si dà a fette di traverso quasi in piano, le stesse per chi ci cammina e per chi le disegna; una strada che attraversa i binari è un marciapiede bassissimo a filo delle rotaie (`Use::Crossing`) |
| pilastri, passo, solaio e trave della pensilina di un marciapiede | `Canopy` (dentro `Building`, solo per una tettoia) | pilastri con un vano fra l'uno e l'altro, in fila nel mezzo del contorno; sotto la trave restano 2,2 m. Dove stanno i pilastri lo sa il nucleo: li disegna e li fa urtare la stessa lista |
| contorno, portamento, altezza e verde di una massa di arbusti | `Shrubs` con `ShrubHabit` (siepe tosata, cespugli, ciuffi) | un contorno che copre del terreno, un'altezza tra 10 cm e 6 m; ferma chi cammina solo ciò che passa il ginocchio (`KNEE`, 60 cm) |
| centro, lato, verso dei quadranti, base, fusto, cella, cuspide, quadranti | `ClockTower` | pianta quadrata tra 2 e 20 m, nessuna parte che scende, una cella per le campane, un fusto che ha posto per i suoi quadranti (al più due) |
| loggia, quadranti, cella e cuspide di una torre; tamburo, cupola e lanterna di un tempietto, misurati | `TowerSurvey` (dentro `ClockTower`), `TempleSurvey` (dentro `Temple`) | ogni parte finisce sopra quella su cui sta; archi dentro la fronte della loggia; quadranti dentro il fusto e staccati. Da lì vengono i pilastri che fermano e il disegno (`worldgen/src/clock_tower.rs`, `temple.rs`) |
| opere di un castello con scarpa, cordone, coronamento e ciò che c'è su ogni lato; passaggi, tetti, muri strappati | `Castle` (un `Monument`) con `Work`, `Side`, `Crown`, `Skin`, `Feature`, `Passage`, `Slope`, `Tear` (ADR 0024) | piante in senso antiorario; scarpa solo sotto un cordone, cordone sotto la cima; loggia, beccatelli e terrazza con le quote in ordine; ogni cosa dentro il suo lato e sotto la cima; un passaggio che attraversa davvero un'opera, alto da passarci; falde piane. Ciò che ferma chi cammina (`Castle::standing`) viene dalle stesse opere, a fette dove la scarpa rientra |
| contorno, buchi | `Area` | contorno valido; i buchi sbagliati si scartano; un velo d'acqua (`film`) solo su un lastricato, e mai più di 12 cm: più fondo è una vasca, e non ci si cammina |
| misure | `Arch`, `ArchBridge` | misure positive, piedritti che esistono, da 1 a 20 arcate |
| forma, altezza e pavimento di un paletto o di una sfera di ghisa | `Bollard` (dentro `PropKind::Bollard`) | alto fra 0,2 e 1,6 m, su un pavimento al più un metro sopra il suolo; ferma per quanto è largo |
| conci di un arco rimasto senza muro, uno per uno, coi loro toni; sassi al piede | `Blockwork` con `Block`, `Guard` (dentro `Arch`) | da 12 a 200 conci per faccia, ognuno con quattro spigoli in ordine, nessuno nel fornice né sopra un altro; ogni spalla tocca terra; i gradoni che fermano (`steps`) vengono dai conci |
| podio, colonne, trabeazione e timpano, clipei, ghiera, cima di mattoni e merli, stato delle due facce, monconi delle mura, resti a terra | `ArchSurvey` (dentro `Arch`) | colonne fra il fornice e i capi della porta, su un podio e sotto la trabeazione; trabeazione sopra la chiave, ogni parte sopra la precedente, il timpano sotto la cima del muro; clipei che stanno nei pennacchi; merli con un vano fra l'uno e l'altro; un fusto mozzo finisce tra la base e dove stava il capitello; lastre nei mattoni, sopra la pietra; monconi più bassi della porta e non più spessi; resti bassi e vicini |
| ciò che resta di una porta pezzo per pezzo: conci, rotture, toppe, fori, mura con la loro sagoma, massi; ghiera, rocchi e tratti di modanatura; toni; ciuffi | `Ruin` con `Piece`, `Make`, `Shade`, `FaceRuin`, `Voussoir`, `Drum`, `Stretch`, `Sample`, `Tuft` (dentro `ArchSurvey`, ADR 0027) | ogni pezzo è un contorno che non si incrocia, col davanti prima del dietro; la ghiera fa il giro una volta sola; ogni rocchio finisce sopra quello su cui sta; un tratto va in avanti; una massa è fatta di qualcosa. Ciò che ferma chi cammina è la massa alla sua altezza, tratto per tratto |
| luci, pile, chiavi e frecce una per una; obliquità; parapetto, cornice, edicole, speroni | `BridgeSurvey` (dentro `ArchBridge`) | tante pile quante arcate meno una, arcate che stanno nel ponte anche sulle due facce spostate dall'obliquità, pietra sopra ogni chiave, una cornice che non scende negli archi, edicole che stanno su una pila; le posizioni delle arcate sono già calcolate |
| portamento, altezza, larghezza della chioma, tronco, ognuno con chi lo dice | `Tree` (dentro `PropKind::Tree`) | altezza tra 1,5 e 50 m, chioma tra 0,5 e 35 m e mai più larga di due volte e mezza l'altezza, tronco tra 4 cm e 4 m; ciò che nessuno ha misurato è tirato dalle misure solite del portamento (`TreeForm`) col seme dell'albero, sempre uguale, e segnato come stima (`Source`: mappa, rilievo, stima) |
| che cosa il tempo ha lasciato su un muro: colature, nero, umido, verde, sale, macchie, scaglie, mattoni di altro tono | `Patina` con `MarkSpec`, `Mark`, `Wear`, `Ledges`, `Beneath` (`domain/src/patina.rs`); su che cosa sta: `Subject` | almeno un segno; ognuno con una forza tra 0 (escluso) e 1, quote in ordine, una discesa o una salita tra 5 cm e 8 m; da un davanzale pende solo ciò che cola, su un pavimento ci sono solo macchie; di ognuno si sa se è **visto** o **stimato** (`Known`). Sta in una tabella della città (`City::patina_of`), non dentro i tipi degli edifici |
| `CityParts` | `City` | almeno un elemento, confini, griglie di ricerca, ostacoli già calcolati |
| numero | `Axis`, `LatLon`, `Daytime` | −1…1; sulla Terra; ora fra 0 e 24 |
| il piede di un muretto in un prato con le sue quote, quanto è alto, quanto è larga la fascia in piano | `Terrace`, che ne fa due `Quay` | il salto è uno, e tutt'attorno il suolo torna quello del prato |
| linee lungo l'acqua, stazione per stazione, ognuna con la sua quota; dove il pendio tocca la città; di che è fatta ogni fascia | `Quay` con `Facet` e `Laid` (dentro `Terrain`); `Fall` è il muro dove il suolo scende | tante stazioni su ogni linea, fasce con una larghezza, linee che non si incrociano, niente di ripido come un muro che non sia detto muro. I suoi piani sono il suolo (`Terrain::height_at`), ciò che si disegna e ciò che si calpesta; sotto la città c'è il reticolo (`lattice_at`) |
| capi, larghezza e campate dell'impalcato di un ponte d'oggi | `Deck` (dentro `Street`) | da 2 m in su, largo fra 1 e 60 m |
| passo, colonne, quote | `Terrain` | celle larghe almeno 10 cm, quote che riempiono colonne e righe, tutte numeri di questo pianeta |
| byte | `rimini_osm::Import` | una città valida **e** il rapporto di ciò che è rimasto fuori |

## Il percorso dei dati

1. `data/osm/centro-storico.osm.json.gz` (dal flusso `Dati OSM`) è incorporato
   nel programma con `include_bytes!`, insieme a `correzioni.json`, alle
   altezze, alla foto aerea e al terreno di `data/regione/` (dal flusso
   `Dati Regione`).
2. All'avvio il client apre la finestra e lancia un filo: `CitySource::load`
   (→ `rimini_osm::read`) → `rimini_worldgen::build` → texture
   (`rimini_scans` dove c'è un set, altrimenti `rimini_materials::paint`).
3. Il filo consegna mesh e immagini già pronte; il filo principale le passa
   alla scheda video e comincia l'esplorazione.
4. A ogni passo: tasti e mouse → `WalkInput` → `Exploration::tick` →
   `Walker::step` (ostacoli e pavimenti dalle griglie della città: ferma
   solo ciò che è disegnato, ADR 0011) → la camera segue, interpolando fra
   gli ultimi due passi.

## Facciate: tre livelli di cura

`worldgen/src/building.rs` guarda dove dà ogni tratto di muro:

- **su una strada o una piazza** → fronte completo: finestre in rientranza,
  davanzali, cornici, persiane, porte, botteghe;
- **fronte lungo di un edificio senza nome** → è una schiera: diviso in case
  di 5–10 m, ognuna con i suoi colori (la mappa disegna molti isolati del
  centro come un edificio solo). Se un passaggio l'ha tagliato, i pezzi si
  dividono come l'edificio intero (`building/row.rs`);
- **casa che qualcuno ha descritto** (`Building::lot`, dall'elenco `case` di
  `correzioni.json`) → una casa sola, per lungo che sia il fronte: sul muro
  del suo fronte le finestre contate e la porta dove è stata vista
  (`asked_of`), persiane e botteghe come sono state viste (`Style::of`);
- **casa coi muri misurati** (`Building::seen`) → ogni apertura al suo posto
  (`building/seen.rs`), niente a sorte, lisci i muri che nessuno ha visto;
  il suo portico su pilastri, se ce l'ha (`building/piers.rs`);
- **su un cortile o un retro** → stesse finestre, disegnate piatte: un decimo
  dei triangoli, e dalla strada non si vedono.

Una facciata su portico (`ArcadeFront`) non passa di qui: la costruisce
intera `worldgen/src/arcade.rs`, e il suo rilievo è modellato, non dipinto.
Il muro si apre a ogni finestra (`arcade/wall.rs`: un muro forato è tagliato
lungo tutti i fili dei suoi vani, così nessun pezzo finisce a metà del lato
di un altro); cornici, capitelli e basi sono **profili fatti correre lungo
un percorso** (`arcade/moulding.rs`: `sweep` gira gli angoli a quartabuono e
chiude le due testate; il fuori è alla destra di chi percorre); il portico
ha le sue volte a crociera (`arcade/portico.rs`), i pilastri d'angolo
bugnato e colonne (`arcade/ends.rs`). Gli altri muri di un palazzo
«come la facciata» li fa `arcade/sides.rs`; il fianco a cui gira il portico
`arcade/flank.rs`, e il braccio che continua sulla strada `arcade/arm.rs`
(ciò che corre lungo la facciata gira l'angolo e segue tutto il fianco in un
solo percorso); gradini, terrazza e pavimenti `arcade/treads.rs`, da ciò che
il nucleo dice calpestabile (`ArcadeFront::treads`). `sides.rs` mette ciò che qualcuno ha visto in
ognuno e la scala che gli sta contro (`arcade/flight.rs`); Ciò che hanno in più i palazzi comunali del
Trecento sta in moduli suoi (`arcade/archetti.rs`, `grate.rs`, `ramps.rs`, `portal.rs`; le figure
scolpite in `carved.rs`; timpani e
buche pontaie in `crown.rs`); il tetto di chi
finisce coi merli su tutti i lati sta dietro il parapetto
(`roof/behind.rs`). Un palazzo così costa circa
ventimila triangoli; un test ne fissa il tetto a sessantamila.

Un teatro misurato (`Playhouse`) non passa di qui: `worldgen/src/playhouse.rs`
ne costruisce i muri, le colonne (`orders`), il fronte, il portico, i fianchi
e la navata in un sistema che parte dal pavimento del portico; i tetti bassi
attorno alla navata sono quelli di ogni edificio (`roof.rs`, a padiglione sul
contorno misurato). Costa circa quarantamila triangoli.

Una loggia aperta (`Loggia`) nemmeno: `worldgen/src/loggia/` ne fa il fronte,
i fianchi, il retro, il tetto visto anche da sotto, il pavimento e ciò che c'è
dentro, coi muri forati e le modanature di teatro e portici. Costa circa
dodicimila triangoli.

Una chiesa a pianta centrale (`Church`) nemmeno: `worldgen/src/church/` ne fa
la sala lastra per lastra, il rosone, il tetto, la lanterna, l'avancorpo e le
ali. I vicini guardano quanto è alta **lì dove si appoggiano**
(`Building::wall_top_near`): contro un'ala bassa il loro muro resta. Costa
circa novemila triangoli.

Ciò che sta sui tetti (`worldgen/src/on_roof.rs`: comignoli e canne in
`stack.rs`, abbaini in `dormer.rs`, terrazze in `terrace.rs`) viene dopo il
tetto e gli chiede quanto è alto, guardando i triangoli già fatti sotto di sé
(`Chunk::triangles_since`): vale per ogni forma di tetto, anche dietro i merli.
Un terrazzino a tasca taglia i coppi che ha sopra (`Chunk::cut_since`,
`mesh/cut.rs`).

Per ultima viene la **patina** (`worldgen/src/patina.rs`, ADR 0021): rilegge le
facce che un elemento ha aggiunto (`Chunk::faces_between`), le distingue per il
verso in cui guardano (`patina/side.rs`), trova da dove cola l'acqua
(`patina/ledge.rs`) e posa i veli ritagliati su di loro; dove è caduto
l'intonaco, toppe di mattoni (`patina/bare.rs`). Chi costruisce non deve fare
niente.

## Dove mettere le cose nuove

- Una regola del camminare o un comando → `domain/src/walk.rs`,
  `app/src/exploration.rs`, con il suo test.
- Un tag di OpenStreetMap da capire → `osm/src/convert.rs`, con un caso nella
  mappa scritta a mano dei test.
- Un dato che la mappa non ha → `data/osm/correzioni.json` (e, quando si può,
  direttamente su OpenStreetMap).
- Sporco, colature, muffa, intonaco caduto → una riga `patina` nei dati
  (`docs/DATI.md`, «Superfici vissute»), non codice in un monumento. Un modo
  nuovo di sporcarsi → una striscia in `materials/src/stains.rs` e un caso di
  `Wear`.
- Un materiale → `Surface` in `materials`, il suo pittore in `paint.rs`, e se
  c'è una scansione adatta una riga in `assets/materials/elenco.json`.
- Qualcosa da vedere a schermo → `client`, leggendo `Session`.
- Il gioco vero (sparatutto, gare) → un nuovo modulo in `app` accanto a
  `exploration.rs`, con le sue regole in `domain`; il client lo mostra.
