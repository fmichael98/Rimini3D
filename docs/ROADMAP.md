# Roadmap

Un compito alla volta, nell'ordine in cui è scritto. Ogni compito è un ramo e
una pull request piccola; quando è unito lo si spunta qui.

## Fatto

- [x] Nucleo: forme, città validata, camminata con collisioni, salto e volo,
      sole per data e ora.
- [x] Generazione del mondo: facciate, tetti, suolo, acqua, alberi, mura,
      arco, ponte ad archi.
- [x] Texture dipinte in codice per ogni materiale.
- [x] Lettura di OpenStreetMap (Overpass JSON), con rapporto e correzioni.
- [x] Istantanea del centro storico di Rimini nella repo e nel programma.
- [x] Client in prima persona: caricamento, cielo, ombre, nomi di vie e
      luoghi, elenco dei luoghi, scheda degli edifici, catture automatiche.
- [x] Set fotografici (Poly Haven) per undici materiali.
- [x] Case a schiera sugli isolati, finestre piatte sui retri.
- [x] CI su GitHub e build per Windows.
- [x] Anteprima nel browser con minimappa, e pacchetto per il server di casa
      (ADR 0005).
- [x] Monumenti a misura (arco d'Augusto dalle misure pubblicate).
- [x] Gronde dove le vede l'aereo e corpi d'isolato interi, non a strisce
      (ADR 0015); controllo del modello contro il rilievo
      (`scripts/controllo_modello.py`). Tetti misurati dove il rilievo basta
      (34) e visti a occhio nei quattro centri (9). Resta: il laser 2023-24 a 0,5 m, da
      chiedere all'Archivio cartografico della Regione.
- [x] Case descritte una per una dentro gli isolati (`case` in
      `correzioni.json`, ADR 0010): ogni casa un edificio a sé, col suo
      fronte, il suo retro e il suo tetto. Fatte le prime quattro, in testa
      al Corso davanti al ponte di Tiberio. Restano: i balconi di una casa; le
      altre case del Corso (`docs/DATI.md`, «Case dentro gli isolati»).
- [x] Case misurate apertura per apertura (`muri`) e ciò che la mappa non ha
      (`nuovo/…`, ADR 0013): via Bastioni Settentrionali dalla testa del
      ponte di Tiberio a via dei Cavalieri, otto case, il muretto e la
      ringhiera del lungofiume, lo slargo. Restano: i lati segnati «da
      fotografare», l'assito di legno e il lastricato dello slargo (suolo),
      le righe bianche ai margini; riportare tutto su OpenStreetMap.
- [x] **Camminare: ferma solo ciò che è disegnato** (ADR 0011, contratto in
      `docs/CAMMINABILITA.md`). Ostacoli con piede e cima, pavimenti e gradini
      nel nucleo (`floor`, `stops`), le stesse regole nell'anteprima web, il
      controllo `rimini-tools cammino`. Si percorrono i portici di Garampi
      (col braccio sul Corso), dell'Arengo e del Teatro, la terrazza, le
      scale, il marciapiede del ponte di Tiberio, i ruderi dell'Arco si
      aggirano, sotto le tettoie si passa. Restano: le discordanze in fondo al
      contratto; i gradini delle `highway=steps`; interni.
- [x] Case dal catasto: il flusso `Catasto` prende le particelle
      dell'Agenzia delle Entrate (CC BY 4.0) per riquadri, e
      `scripts/case_dal_catasto.py` ne ricava i fronti delle case dentro gli
      isolati. Fatti i quattro centri (ponte di Tiberio, Arco d'Augusto,
      piazza Cavour, stazione: 392 case). Restano: le particelle lunghe più
      di 30 m (30, lasciate intere), il muro di fondo vero della
      particella al posto della retta, e leggere le particelle direttamente
      all'importazione quando saranno migliaia.

## Da fare: fedeltà della mappa

1. [x] **Altezze vere.** Dai rilievi aerei della Regione
       (`data/regione/`, flusso `Dati Regione`): altezza di ogni edificio, e
       gli isolati divisi nei loro corpi (ADR 0006).
2. [x] **Passaggi sotto gli edifici** (`tunnel=building_passage`: gallerie,
       androni, vicoli coperti): l'impronta si taglia lungo la strada
       (`osm/src/passages.rs`), i pezzi ai lati restano a terra e quello
       sopra comincia a 3 m (o a `maxheight`), con il suo soffitto; sotto si
       cammina. 28 edifici aperti a Rimini. Resta: il tetto si divide coi
       pezzi; l'imbocco è un taglio dritto, senza arco.
3. [ ] **Portici e logge.** Fatto: dove la mappa disegna un percorso
       `covered=colonnade|arcade` il piano terra si apre come per un
       passaggio (profondo 3,4 m, alto 4, o quanto dice la mappa) e sul lato
       aperto (`colonnade:right|left=open`) stanno i pilastri, uno ogni 3,6 m
       circa (`PropKind::Pillar`). A Rimini la mappa ne ha solo tre tratti,
       sul Corso a sud-est di piazza Tre Martiri. Restano: i portici che la
       mappa non disegna (Palazzo dell'Arengo, via IV Novembre, i lati di
       piazza Tre Martiri: vanno aggiunti a OpenStreetMap o in
       `correzioni.json` da chi li ha visti), gli archi tra un pilastro e
       l'altro.
       Fatto anche: le **facciate su portico ad archi** (`front:*` in
       `correzioni.json`, vedi `docs/DATI.md`), con palazzo Garampi in piazza
       Cavour misurato su una foto libera e **chiuso su tutti i lati**: il
       portico gira sul Corso a livello della strada (tre archi, uscita in
       fondo) e finisce verso l'Arengo con un arco. Restano, per palazzo
       Garampi: camminarci sotto (ramo `cammino`), e le foto del retro, del
       cortile, della parete di fondo sul Corso.
       Il **palazzo dell'Arengo** è fatto allo stesso modo: archi acuti,
       semicolonne, polifore, merli. **Un palazzo si chiude tutto**: con
       `front:sides=like` gli altri muri prendono lo stesso mattone e lo
       stesso coronamento che gira attorno (fatto per l'Arengo: merli,
       dentelli e pietre sui quattro lati). Restano, per l'Arengo: le
       finestre del fianco verso Garampi e del retro (non viste su foto
       libere), la torretta d'angolo e il corpo più alto all'estremo ovest,
       il corpo di raccordo col Podestà, l'interno della loggia.
       **L'Arengo è chiuso** (zona Cavour): la quadrifora della sala e la
       scala esterna sul fianco verso Garampi, tre bifore e una monofora sul
       retro, la torre campanaria (un edificio senza portico:
       `front:arcade=0`), il tetto dietro i merli; i muri si descrivono uno
       per uno con `front:wall:<verso>` (`docs/DATI.md`). Il «corpo più alto
       all'estremo ovest» non c'è: nelle foto è il fianco dell'Arengo sopra
       il Podestà, che è più basso. **I raccordi col suolo** (dagli appunti
       dell'autore): ogni fronte a portico sta sulla piazza ai piedi dei suoi
       gradini, i gradini e i plinti arrivano al lastricato anche dove
       scende, l'Arengo ha la sua terrazza davanti alla loggia, la scala che
       gira l'angolo e le semicolonne su cui poggiano gli archi
       (`docs/DATI.md`, «Dove sta un palazzo, e i suoi gradini»). La scala ha il leone,
       le lapidi e l'arco sotto la rampa. Restano: la croce della torre, la parete
       di fondo della loggia con i suoi archi a grata.
       **Il Podestà e il corpo di raccordo** (`docs/DATI.md`, «Palazzi comunali
       del Trecento»): fronte, retro e fianchi a timpano, la porta in cima
       alla scala a due rampe, **una terrazza sola** dall'Arengo al Podestà.
       Restano: le foto del fianco verso il teatro e dei retri dietro gli
       alberi.
4. [ ] **Monumenti con la loro forma.** Uno per volta, con foto di
       riferimento di licenza libera e misure da una fonte:
       arco d'Augusto (fornice, semicolonne, frontone), ponte di Tiberio
       (parapetti, edicole), Tempio Malatestiano (facciata dell'Alberti,
       arcate laterali), Castel Sismondo (torri, scarpa), Arengo e Podestà
       (merli, bifore, loggia), Teatro Galli, fontana della Pigna, torre
       dell'Orologio. Le misure vanno in `correzioni.json`, le forme in
       `worldgen/src/monuments.rs`. Fatto: il **Tempietto di
       Sant'Antonio** (`Temple`: pianta regolare, gradini, colonne agli
       angoli, cornice, cupola con lanterna; lo riconosce chi legge la
       mappa da `building:shape` + `roof:shape=dome`). Fatta anche la **torre
       dell'Orologio** (`ClockTower`: base di pietra, fusto di mattoni con i
       due quadranti verso la piazza, cella campanaria, cuspide; altezze
       stimate da una foto libera, da verificare). Ai suoi piedi la loggia a
       tre campate: due arcate aperte, sotto cui si passa, ai lati del
       pannello del monumento ai caduti. Fatte la **fontana della Pigna**
       (`Fountain`: due vasche, due tamburi, pigna, cannelle, paracarri) e il
       **monumento a Paolo V** (`Statue`: basamento ottagonale e una figura
       seduta generica), di marmo dipinto apposta (`marble`); restano i
       rilievi e gli stemmi veri, il numero dei lati e il verso della statua
       da verificare sul posto. Fatto il **teatro Galli** (`Playhouse`,
       `playhouse:*` in `docs/DATI.md` «Teatri misurati»), com'è oggi, chiuso
       su tutti i lati: portico e loggia con le colonne, fianchi campata per
       campata, sala e palcoscenico ricostruiti, navata col timpano; restano,
       e servono foto: il fianco verso via Poletti, quello del palcoscenico,
       il retro; poi camminare nel portico (pavimento a 0,9 m, cinque alzate,
       aperto davanti e ai due capi). Fatta la **vecchia Pescheria**
       (`Loggia`, `loggia:*` in `docs/DATI.md`), chiusa su tutti i lati e
       percorribile dalla piazza ai vicoli; restano da fotografare tre fontanelle e le case
       dei vicoli, e da
       misurare la luce dell'arcone di dietro. Il tetto di San Francesco di Paola ha il suo colore
       grigioverde, non ancora la forma a ottagono; le `building:part` sono ancora scartate. Del Tempietto vanno
       verificati sul posto altezza, verso della porta e colori.
5. [ ] **Specchi d'acqua bassi** (`water=reflection_pool`, piazza
       Malatesta): oggi sono pavimento.
6. [ ] **Ferrovia e stazione**: binari, pensiline.
       Fatto: il **fabbricato viaggiatori** in quattordici corpi con il
       prospetto misurato (`elevation:*`, `docs/DATI.md` «Prospetti
       misurati»): corpo centrale con tre arcate e orologio, collegamenti
       a cinque archi, padiglioni, ali; zoccolo, trabeazione e parapetto su
       tutti i lati. Restano: le finestre vere delle ali e il lato binari
       (servono foto), le testate, mensole e specchiature, i lampioni a
       braccio; l'atrio e il sottopasso (interni); camminare dentro l'atrio.
       Fatta anche la **ferrovia** (`docs/DATI.md`, «Binari, marciapiedi,
       pensiline»): binari con letto, traverse e rotaie; sei marciapiedi
       rialzati alla quota del rilievo laser, con le rampe, su cui si
       cammina; attraversamenti a raso; quattro pensiline su una fila di
       pilastri. Restano: scambi, respingenti, linea aerea e portali,
       segnali, panchine e chiusi delle scale; il ponte ferroviario sul
       porto (i binari si fermano alle sue teste); i sottopassi (7e).
       Fatto il **piazzale** (`docs/DATI.md`, «Il piazzale della
       stazione»): lastricato chiaro con fasce e guida scura, aiuole,
       spartitraffico, corsie e strisce, banchine del Metromare con le loro
       pensiline. Attorno, chiusi dove una foto libera li mostra: palazzo
       d'angolo di via Dante, palazzo di mattoni, ex magazzino merci,
       grattacielo, palazzina azzurra. Restano: colori di oggi del palazzo
       d'angolo (la foto è del 1970), la pensilina rossa (altezza e
       sostegni), le pensiline degli autobus, panche e paletti, gli alberghi
       e gli altri edifici che nessuna foto libera mostra.
7. [x] **Dislivelli**: il terreno vero dal rilievo della Regione, su un
       reticolo di 10 m; tutto ci si appoggia, acqua al suo livello (ADR 0008).
7e. [ ] **Sottopassi veri.** Dei 21 «tunnel» della mappa, 6 erano voltoni
       (sotto l'arco d'Augusto, vicolo del Voltone…) e ora sono strade a
       terra che aprono ciò che attraversano (`vaults` in `convert.rs`).
       Restano fuori 15 tratti, di due specie:
       - **sotto un rilevato** (4: le ciclabili sotto la circonvallazione,
         via Gadames): il suolo sopra è più alto di 2–3 m. Serve un secondo
         livello nel punto coperto: una trincea con la sua quota agli
         imbocchi (muri di sostegno, il suolo ritagliato), il tratto coperto
         con pavimento, pareti e soletta, e chi cammina che resta al livello
         da cui arriva (fra le quote possibili sotto i piedi, la più vicina
         a quella del passo prima). Nucleo, mondo e pagina web insieme.
       - **i sottopassaggi della stazione** (11): sotto i binari, con le
         scale. Come sopra, più le scale.
7f. [x] **Ponti stradali**: dove una strada `bridge=yes` passa sull'acqua
       ha la soletta (fianchi e sotto), un parapetto per lato e pile dove le
       sponde distano più di 22 m (`worldgen/src/bridges.rs`). Resta: i ponti
       sopra strade e binari, che oggi sono strada qualunque; parapetti di
       ferro dove sono di ferro.
7g. [ ] **Soglie**: su un pendio la porta di un edificio può restare mezzo
       metro sotto o sopra la strada. Portare la soglia alla quota del suolo
       davanti alla porta (gradini, o il piano terra che segue la via).

7a. [x] **Colori veri dei tetti** dall'ortofoto della Regione: ogni corpo
       ha il colore che si vede dall'alto, e una terrazza dove non si vedono
       coppi (ADR 0007). Resta: dividere un corpo anche dove cambia il
       colore, non solo l'altezza.
7b. [ ] **Colori veri delle pareti**: servono foto dalla strada con licenza
       libera (Mapillary, Wikimedia Commons, o quelle dell'autore) e poi
       `building:colour` in `correzioni.json`. Oggi è una tavolozza.
7c. [x] **Strade vere**: pavimentazioni posate lungo ogni via, con una
       tinta per strada e chiazze d'usura; carreggiate più basse di un
       cordolo (12 cm), cordoli di pietra, marciapiedi; strisce pedonali,
       stop, precedenze e linee di corsia dalla mappa; piste ciclabili rosse.
7h. [x] **Disegni dei lastricati**: le fasce di pietra chiara, gli anelli e
       i soli che la mappa non dice, misurati sull'ortofoto della Regione a
       20 cm (`data/regione/dettagli/`, flusso `Dettagli Regione`) e scritti
       in `data/osm/pavimentazioni.json`. Fatta piazza Tre Martiri (griglia
       dei campi, fasce doppie lungo il Corso, sole a dodici fiamme, anello
       del Tempietto; dal 31/12/2026 anche lastre a quadri posate una per una,
       listelli, cubetti e griglie, misurati sulle fotografie dell'autore; il sole
       e gli anelli lastra per lastra, i cubetti in cerchio uno per uno). Restano: piazza Cavour, piazza Malatesta, piazza
       Ferrari; le fughe tra le pietre delle fasce (oggi sono lisce).
7i. [x] **Il colore vero dei lastricati**: ogni piazza di pietra ha il
       colore che il suo suolo mostra al sole nell'ortofoto della Regione
       (ADR 0009): Tre Martiri grigia, Cavour più bruna. Restano le strade.
7j. [ ] **Pavimentazioni vere, strada per strada** (inventario in
       `pavimentazioni.md`, fra le schede di lavoro). Fatto: i tipi (porfido ad
       archi, listelli a spina, granito, ciottoli, cordoli e fasce a pietre
       lunghe), i tag che li dicono (`docs/DATI.md`, «Pavimentazioni»), piazza
       Cavour (porfido ad archi, cordoli dei marciapiedi, anello della
       fontana), la carreggiata di granito del ponte di Tiberio, le linee di
       corsia solo dove ci sono; il Corso da piazza Cavour a largo Giulio
       Cesare (spina, corsi, bande di cubetti e asse misurati) e verso il
       ponte (colore, riga bianca e strisce dall'alto; la posa dei cubetti è
       una stima); la testa del ponte di Tiberio lato Corso, via Bastioni
       Settentrionali e lo slargo di via dei Cavalieri; le strade di pietra
       da muro a muro; i primi chiusini e caditoie, dove una fonte libera li
       mostra. Restano: quelli di tutto il resto della città, il
       cordolo e il marciapiede davanti ai palazzi del Corso verso l'Arco, il
       piazzale dell'Arco, la testa del ponte verso il Borgo, le vie di
       cubetti mai viste da terra, la stazione; i marciapiedi rialzati di piazza
       Cavour (oggi a raso); formati misurati sul posto al posto
       delle stime.
7k. [x] **Il selciato di piazza Cavour posato come nel vero**: cubetti in
       squadra (prima erano rombi), messi giù uno per uno con la mano di chi li
       posa; archi larghi 1,6 m coi colmi verso il teatro, ventagli attorno
       alla fontana, malta nei giunti dove si vede (le «file di cubetti
       bianchi» erano quasi certamente questo; `docs/DATI.md`, «Come sono posati i cubetti»).
       Restano: il verso negli ultimi venticinque metri davanti al teatro
       (stimato: da vedere sul posto), il chiusino tondo, la botola, la
       caditoia dentro l'anello.
7l. [x] **Ciò che sta sui tetti**: comignoli, canne, lucernari, torrini letti
       sull'ortofoto a 20 cm nelle cinque piazze (528) e stimati altrove con
       la densità contata lì (ADR 0017). Restano: guardare le altre zone a
       20 cm che già ci sono (i tre tratti del Corso), le antenne, i pannelli
       solari, le vetrate dei cortili coperti.
7d. [ ] **Ciò che la mappa non dice delle strade**, dall'ortofoto a 20 cm:
       stalli di sosta (blu e bianchi), strisce e frecce non mappate,
       asfalto o pietra via per via. Poi: scivoli agli attraversamenti,
       simboli delle ciclabili, e il passo che scende dal marciapiede (oggi
       i piedi stanno alla quota del marciapiede anche sulla carreggiata).
7m. [x] **Ponti, rive e banchine** (30 dicembre): il ponte di Tiberio al suo
       posto, i ponti dei Mille e della Resistenza interi, la banchina bassa
       sulle due rive fino al ponte dei Mille con le scale che ci scendono, la
       passerella a filo d'acqua (ADR 0018); i colori, le croste e le lastre
       rotte del ponte di Tiberio letti sulle fotografie; la gradonata e il
       piazzale di mattoni di piazza sull'Acqua, le sedute, le scale
       di ferro e le terrazze dei prati, le piante e l'arco murato sul muro della
       città, i due speroni in rovina, la rampa del Borgo, il lampione alto;
       i prati fra il ponte e il parco (31 dicembre): grigliato, sedute, erba
       consumata, il parapetto della riva, le pietre non rimontate; le terrazze di
       corten alte come sono, il piazzale di mattoni rossi coi gradoni, i pini;
       si arriva a ogni ponte in un piano solo, le alghe a pelo d'acqua al posto
       delle canne, gli alberi sopra i muri, le scale dei prati salibili gradino
       per gradino dalle piattaforme. Restano: il ponte dei Mille com'è (tubi,
       ringhiera coi vasi, lastre) dalle fotografie; la banchina più a valle
       (e sotto il ponte dei Mille), il ponte della ferrovia, la passerella
       ciclabile di legno a est, le ringhiere vere dei ponti e delle scale.
7l. [ ] **Usare le fonti nuove** (`docs/FONTI.md`; i dati sono già in
       `data/regione/` e `data/comune/`, il gioco non li legge ancora:
       `docs/DATI.md` dice come). Nell'ordine in cui rendono: le case del database topografico
       dentro gli isolati, coi cortili; sempreverdi e cime false
       dall'infrarosso; i muri dei giardini; le mura con lo spessore e le
       torri vere (dal Comune); strade e marciapiedi larghi come sono.
7n. [x] **Il laser nazionale a 1 m** (ADR 0019, `docs/DATI.md`): altezze,
       corpi e tetti misurati su più di mezzo centro, il 2008 a 2 m rimesso
       a zero altrove, alberi uno per uno, le mura verso il parco alte come
       sono, tre campanili. Restano: decidere sulle misure a mano che il laser smentisce
       (Arengo e la sua torre, colmo di Garampi, teatro Galli, lanterna dei
       Paolotti: tabella in `docs/DATI.md`); celle e materiali dei campanili
       di Sant'Agostino, dei Servi e del Tempio (l'altezza è misurata); il
       suolo meno ammorbidito (o a 5 m); Castel Sismondo diviso nei suoi
       corpi; le chiese con le navate basse; il laser 2023-24 della Regione
       per la parte a sud-est.

## Da fare: resa

8. [ ] **Alberi veri**: chiome con foglie a ritaglio, specie diverse
       (platani dei viali, lecci, pini).
   Fatto (agente `verde`, dicembre 2026): un albero ha un portamento
   (`TreeForm`: platano, tiglio, leccio, pino domestico, cipresso, pioppo,
   palma, latifoglia e conifera qualunque), un'altezza e una chioma, ognuna
   con la sua fonte (mappa, rilievo, stima); una forma per portamento, della
   misura vera; corteccia chiara a placche e aghi dipinti apposta; gli alberi
   che la mappa non ha vengono dai rilievi della Regione
   (`scripts/alberi_regione.py` → `data/osm/alberi.json`). Guardati uno per
   uno sull'ortofoto a 20 cm attorno all'Arco d'Augusto, al ponte di Tiberio
   e a piazza Cavour. Restano: la stazione e il resto della città da guardare; contare i tronchi
   dei filari; il censimento del Comune (specie certe), se arriva;
   prati e aiuole.
   Fatto (agente `alberi`, dicembre 2026): chiome di fronde ritagliate su
   uno scheletro di rami, una per portamento, in due livelli di dettaglio,
   ripetute e portate alla misura di ogni albero (ADR 0014). Restano: il
   vento, gli alberi spogli d'inverno.
   Fatto (agente `verde2`, dicembre 2026): siepi e arbusti di foglie vere, le
   siepi dell'Arco misurate; la stazione guardata albero per albero (platani,
   lecci di via Dante, giardini, aiuole); il pino di via dei Cavalieri e la
   testa del ponte. Restano: altezza e larghezza delle siepi fuori dai
   dettagli a 20 cm, i giardini privati in ombra, l'erba dei prati.

9. [ ] **Livelli di dettaglio**: edifici lontani semplificati
       (`VisibilityRange` di Bevy), per scendere sotto i 2 milioni di
       triangoli a schermo.
10. [ ] **Intonaci vissuti**: macchie di umido in basso, colature sotto i
        davanzali, zoccolature scrostate (oggi il colore è uniforme).
11. [ ] **Dettagli di strada**: grondaie e pluviali fra una casa e l'altra,
        insegne (inventate), tende, lampioni a braccio sui muri, dehors,
        biciclette, cassonetti.
11a. [ ] **La città per centri** (richiesta dell'autore, dicembre 2026): si lavora
       da quattro centri (piazza Cavour, Arco d'Augusto, Ponte di Tiberio,
       Stazione) e ci si allarga solo dopo aver chiuso lì palazzi e strade.
       Un palazzo si chiude su tutti i lati prima di passare al successivo.
       In parallelo: la pavimentazione vera strada per strada, e la
       vegetazione accurata (specie, posizione, altezza misurata).
       Zona dell'Arco: fatto l'**Arco d'Augusto com'è oggi** (due facce
       diverse, colonne intere fuori e mozze dentro, trabeazione, timpano,
       clipei, cima di mattoni coi merli, monconi delle mura, resti delle
       torri; al posto giusto, 4,4 m dal contorno della mappa). Secondo giro
       (ADR 0027): **pietra per pietra**, coi danni, i mattoni nel loro
       colore, le mura con la loro sagoma, i ruderi, panche, paracarri e
       paletti, il selciato a due toni che attraversa largo Giulio Cesare.
       Restano: i fianchi e la cima (mancano fotografie), le teste
       dei clipei (rilievi generici, per scelta), l'aiuola tonda di fiori.
       Fatti i **palazzi in fondo al Corso** sui loro portici, che si
       percorrono (Poste, isolato di fronte, civici 27-13, palazzo 12-16,
       ADR 0016). Restano i lati che nessuna fotografia libera mostra (lisci),
       l'attico arretrato dell'isolato di fronte alle Poste, il timpano e il
       fregio del palazzo 12-16. Fatti anche il marciapiede col cordolo
       attorno a quel palazzo e, nel prato a sud-ovest, il rudere, il
       muretto e le panche che la mappa non ha; le mura verso il mare alte
       come le vede il rilievo. Restano i paracarri e i gradini del
       marciapiede, e il prato a nord-est (coperto da tende nell'ortofoto).
11b. [ ] **Interni degli edifici pubblici** (dopo gli esterni): atrio della
       stazione, loggia e sale dell'Arengo, teatro Galli, chiese. Servono:
       un edificio in cui si entra (porte, stanze, quote dei pavimenti nel
       nucleo; chi cammina sta sul pavimento e non sul terreno), le misure
       delle sale da fonti libere (piante pubblicate, foto con licenza),
       ciò che non si trova dichiarato stima. Le schede degli edifici
       raccolgono già ciò che si trova sull'interno.
11c. [ ] **Mapillary** come fonte di fotografie di strada: le immagini sono
       CC BY-SA, ma le condizioni d'uso escludono la raccolta automatica
       fuori dalla loro API, che vuole una chiave dell'autore. Da fare, se
       l'autore la crea: un flusso che scarica le foto di una zona e le
       lascia fuori dalla repo; nel gioco entrano solo le misure, con
       l'attribuzione in `docs/CREDITI.md`.
11d. [ ] **Materia e danni** (richiesta dell'autore): ogni pezzo del mondo
       dice di che cosa è fatto (`Matter`: fatto, anche nell'anteprima web).
       Restano: la materia negli ostacoli (`Obstacle`) per gli urti, lo
       strato sotto l'intonaco, telaio e vetro distinti; poi gli effetti:
       fori e schegge per materia, vetri in frantumi, suono dell'urto.
12. [ ] **Sera e notte**: lampioni accesi, finestre illuminate.
13. [ ] **Nuvole** e tempo variabile.
14. [ ] **Acqua** con riflessi e onde.
15. [ ] **Suoni**: passi sul selciato, campane, piazza, rondoni.

## La mappa per un altro programma (decisione del 29/12/2026)

Questa repo costruisce solo la mappa; il gioco sta altrove e la scarica da
qui (ADR 0012, contratto in `docs/PACCHETTO.md`).

- [ ] **Porta Montanara, sesto centro**: fatti la porta (concio per concio, al
  suo posto e coi suoi colori, senza fessure), i nove basoli romani sotto il
  fornice, il suo suolo con sfere, paletti e catene, le mura ai due lati come
  muri di sostegno col parapetto, le case dello slargo (la rosa misurata), il
  fondale di via Garibaldi, San Gaudenzo col suo arcone, il campanile al suo
  posto con l'orologio, la ex stazione con l'intonaco caduto, gli alberi e le
  aiuole di piazza Mazzini. Restano: il pannello, le torri e il seguito delle
  mura fino all'Arco (altezza stimata), le facciate mai viste (elenco delle
  foto nella scheda).
- [x] **Piazza Tre Martiri, quinto centro**: sedici fronti misurati su otto
       fotografie messe insieme, diciassette tratti di portico percorribili,
       torre, tempietto e chiesa parte per parte. Restano: fondo dei portici,
       retri, fianchi su via Garibaldi e sul Corso (da fotografare), attici
       arretrati, vasi e cestini. Secondo giro sulle fotografie dell'autore:
       torre, tempietto e chiesa rimisurati, rientri ai lati della torre,
       pluviali, lampioni a due bracci, sole a dodici raggi, anelli veri.
       Lo sporco dei tre monumenti aspetta lo strumento delle patine.
- [x] **Castel Sismondo e piazza Malatesta**: la rocca opera per opera (ADR 0024),
       il portale, la corte e la corte grande percorribili, la vasca in cui si
       cammina, il gradino di pietra rosa, la passerella in discesa, il giardino,
       il retro del teatro Galli. Restano: il lato sud-est (da fotografare), i
       pluviali della corte, pali e rastrelliere, il riflesso del castello
       nell'acqua (da decidere con l'autore).
- [x] **Viale San Gottardo**, dal parco 25 Aprile a viale 23 Settembre: strada
       al suo posto e senza marciapiedi, il 32 col suo attico, lotti, muretti,
       giardini, alberi, cose sui tetti e pannelli solari, tutto letto
       dall'alto. Restano: le facciate (da fotografare), i battenti dei
       cancelli, la pergola del 28, la fila di case oltre il bordo ovest.
- [x] **Superfici vissute**: uno strumento per tutti (ADR 0021, parola `patina`
       nei dati): colature, nero, umido, verde, sale, macchie, scaglie, intonaco
       caduto, riprese. Usato dalla vecchia Pescheria e dalla casa crema alla sua
       sinistra. Restano: stenderlo dove le fotografie lo mostrano (torre,
       tempietto e chiesa di Tre Martiri, ponte di Tiberio, Arco, duomo, sponde),
       crepe e bordi scheggiati, lastricati lucidi dove si cammina.
- [x] `rimini-tools pack`: la città in glTF 2.0 senza estensioni, con gli
      alberi come istanze, i dati di `docs/CAMMINABILITA.md`, i luoghi, le
      istruzioni e i crediti; il comando rilegge ciò che scrive e lo confronta
      col mondo generato.
- [ ] **Porta Galliana** e il suo incavo: posto, verso e misure dalla fotografia
      dell'autore messa in posa con l'ortofoto; quote dal laser del 2023-24. Fatti:
      il muro con l'arco mattone per mattone e concio per concio, i due ruderi, il
      muro sul porto, acciottolato, gradoni, passerella, giardino. Fatti
      anche acqua, faretti, alberi, rampicante, erba sui muri, la casa gialla di fronte.
      Restano: ringhiera a lame e gradoni di corten (appena la superficie c'è), la
      targa della via, botole del ghiaietto, le due facce che nessuno ha fotografato
      (sull'acqua, e dietro i ruderi).
- [x] **Luci della notte come dati** (ADR 0020): lampioni e torri faro della
      mappa, fari letti sulle fotografie (Arco, piazza Cavour, Tre Martiri, Duomo,
      Castel Sismondo, ponte), il resto stimato coi numeri dei progetti del Comune;
      `luci.json` nel pacchetto, «Notte» nell'anteprima, il ponte che si specchia
      nel bacino. Restano: fotografare di sera Corso, borgo, viali e l'altro lato
      del ponte (`DATI.md`, «Le luci della notte»), i fari nuovi del ponte, il
      fascio bianco sulla lapide della torre, la notte nel gioco Bevy.
- [x] **Borgo San Giuliano**: isolati rimessi sui muri del catasto, 263 case,
      selciato a lisca, via Marecchia dalle due fotografie dell'autore (24 case
      misurate, con gronde, pluviali, cassette di fiori, cavi, lanterne); orti e
      giardini chiusi fra le case e l'acqua; chiesa di San Giuliano corpo per
      corpo dal laser, col campanile. Restano: le facciate della chiesa e delle
      altre vie, il pavimento delle piazzette (oggi stimati: elenco delle foto
      che servono in `schede/borgo-da-fotografare.md`, fuori dalla repo).
- [x] **Il Duomo** (Tempio Malatestiano, ADR 0025): facciata, fianchi, fine del
      rivestimento, porta laterale, tetto, abside e campanile misurati; intagli
      dipinti, sporco e danni dove le fotografie li mostrano; sagrato più basso
      della via coi due gradini e i suoi paracarri. Restano: il lato sinistro
      dietro la cancellata, i palazzi attorno, l'interno.
- [ ] **Viale Tiberio** dalle fotografie: fatti il palazzo tondo (fronte curvo,
      ADR 0030) e le due case all'angolo di via San Giuliano. Restano: le altre
      case dei due lati, la strada coi suoi arredi, i pini, il giardino verso la
      rotatoria.
- [x] **Le texture non si ripetono** (ADR 0023): nella pagina intonaco, prati,
      asfalto, mattoni, pietre, lastre e coppi prendono ogni volta un pezzo
      diverso della loro immagine, sui giunti veri. Restano: il gioco Bevy, il
      porfido ad archi e le lastre a spacco (hanno solo il tono).
- [x] **Giorno meno piatto** (ADR 0022): sole radente, ombra che dipende da quanto
      cielo si vede, luce rimandata dai muri, ombre anche sul telefono, nuvole e
      foschia. Restano: l'ora a scelta (se serve), provarlo su un telefono vero.
- [ ] Accendere il flusso `Pacchetto mappa` (scritto, mai lanciato: parte solo
      a mano, e su GitHub compare quando il file è su `main`).
- [ ] Provarlo nei motori veri: Unreal Engine 5, Bevy, Godot, Blender.
- [ ] Livelli di dettaglio e, se serve, collisioni già pronte per il motore
      scelto.

## Da fare: il gioco

16. [ ] Decidere con l'autore: sparatutto, gare, o tutti e due (vedi i
        messaggi di apertura del progetto). Poi un ADR e i compiti.
17. [ ] Persone per strada (se serve al gioco).
18. [ ] Menu vero: opzioni grafiche, sensibilità del mouse, tasti.
19. [ ] Mappa a schermo con la posizione.

## Debiti noti

- `tools/src/map.rs`, `props.rs`, `monuments.rs::bridge`, `ground.rs`,
  `roof.rs::gabled` hanno funzioni oltre le 100 righe, segnate con
  `#[expect]` e il motivo. Si possono spezzare quando ci si rimette mano.
- Il caricamento passa tutte le mesh alla scheda video in un solo
  fotogramma: un attimo di blocco alla fine della schermata iniziale.
- Le catture su rendering software non provano la velocità: su una scheda
  video vera il gioco non è ancora stato misurato.
