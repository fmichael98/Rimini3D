# Crediti e licenze

## La licenza del programma

Codice, strumenti, documenti e texture dipinte in codice: GNU General Public
License, versione 3 o successiva (`LICENSE`). Ciò che segue tiene la licenza
della sua fonte.

## Mappa

I dati della città (edifici, strade, piazze, acqua, mura, alberi, nomi) vengono
da **OpenStreetMap**: © OpenStreetMap contributors, distribuiti con la Open
Database License (ODbL) 1.0 — <https://www.openstreetmap.org/copyright>.

L'istantanea usata dal gioco è in `data/osm/` insieme alla richiesta che l'ha
prodotta e alla data. Il gioco mostra questo credito nella schermata di
caricamento e a schermo durante l'esplorazione: la licenza lo chiede, non va
tolto.

Quasi tutti gli edifici di OpenStreetMap a Rimini (1.886 su 2.026
nell'istantanea) portano l'etichetta `source=Regione Emilia Romagna`: chi li
ha disegnati li ha presi dalla cartografia regionale.

## Rilievi aerei

Le quote del terreno, le altezze di edifici e alberi e la fotografia
dall'alto in `data/regione/` vengono dai **servizi cartografici della Regione
Emilia-Romagna** (<https://geoportale.regione.emilia-romagna.it>): modello del
terreno RER 2023-24, rilievo laser della costa 2019, modello delle superfici
2008, ortofoto dei voli della Regione (anche i dettagli a 20 cm su cui sono
misurati i disegni dei lastricati). Dati aperti, licenza CC BY 4.0: fonte
Regione Emilia-Romagna. Ogni file dice da quale servizio viene e quando è
stato scaricato.

**Laser nazionale.** Le altezze di più di mezzo centro (54,8% delle celle di
`data/regione/altezze.json.gz`; quali, lo dice il file) vengono dal laser del
Ministero dell'Ambiente. Dicitura da usare:

> Ministero dell'Ambiente e della Sicurezza Energetica, Geoportale nazionale —
> Piano Straordinario di Telerilevamento Ambientale (PST-A), «LiDAR con
> risoluzione a terra 1 metro – Regione Emilia Romagna» (DSM First, DSM Last,
> DTM), voli 13 febbraio – 10 giugno 2008, contratto 140. Licenza
> [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Scaricato il 30
> dicembre 2026 da <https://sim.mase.gov.it/pst/>. Modificato: altezze sul suolo
> dello stesso volo, ritagliate sulla mappa e rimesse sul suo disegno, senza
> gru né fili.

Autore del rilievo, secondo la scheda: BLOM CGR S.p.A. La licenza è quella
delle schede nazionali di DSM First e DTM (indirizzi in `docs/FONTI.md`).

Dagli stessi rilievi vengono gli **alberi** che la mappa non ha, e l'altezza e
la chioma di quelli che ha (`data/osm/alberi.json`, scritto da
`scripts/alberi_regione.py`): altezze dal modello delle superfici del 2008 e
dal laser della costa del 2019, sempreverdi e spoglianti dall'ortofoto
2023-24 (i dettagli a 20 cm `verde-cavour`, `verde-arco`, `verde-tiberio`,
`verde-stazione`). Dove arriva il laser nazionale (vedi qui sopra), altezze e
chiome sono sue (`scripts/alberi_dal_laser.py`): albero per albero lo dice il
file.

Le **specie** di alcuni luoghi vengono da testi, non da immagini (sono in
`data/osm/alberi-visti.json`, fonte per fonte): le schede dei parchi e dei
giardini del catalogo del patrimonio culturale della Regione Emilia-Romagna
(censimento IBC, compilazione di Maria Elena Tosi, 2014:
<https://bbcc.regione.emilia-romagna.it/samira/api/print/card/197032> per i
parchi lungo l'Ausa, tra cui il parco Cervi;
<https://bbcc.regione.emilia-romagna.it/samira/api/print/card/197029> per
piazza Ferrari, piazza Malatesta e piazzale Battisti) e le pagine del
turismo del Comune di Rimini (<https://riviera.rimini.it>, parco Marecchia e
«Bosco dei nomi»). Ne sono presi solo i fatti (quale albero sta dove).

Per il verde si sono guardate anche: la ripresa 4 di anthony12 su KartaView
(CC BY-SA 4.0: il pino di via dei Cavalieri); `File:Rimini - Ponte di Tiberio e
centro storico - 2024-09-28 20-34-19 001.jpg` (Terragio67, CC BY-SA 4.0) per la
testa del ponte; `File:Stazione FS di Rimini (maggio 2011).jpg` (Cicciotto,
pubblico dominio) e `File:Rimini, přednádražní prostor.jpg` (Aktron, CC BY-SA
4.0) per i platani e le aiuole della stazione; `File:ARCO DI AUGUSTO
(RIMINI).jpg` (Gabry1612, CC BY-SA 4.0) per i prati dell'Arco. Nel gioco
entrano solo posti e misure.

Ciò che sta sui tetti in `data/osm/sui-tetti.json` (comignoli, canne,
lucernari, torrini) è stato **letto a occhio** sulla stessa ortofoto a 20 cm
(voli RER 2023-24, `data/regione/dettagli/`): nel gioco entrano posizione,
misure e colore, non l'immagine. Fuori dalle zone guardate i comignoli sono
**stimati** (ADR 0017), non presi da una fonte.

**Viale San Gottardo** (case, strada, recinzioni, giardini, alberi, cose sui
tetti) viene tutto dalla Regione Emilia-Romagna, CC BY 4.0: ortofoto RER
2023-24 a 20 cm (`data/regione/dettagli/viale-san-gottardo.jpg`), database
topografico, infrarosso. Il laser nazionale del Ministero dell'Ambiente
(PST-A, 2008, CC BY 4.0) è servito a capire quali corpi hanno i palazzi e
quanto sono alti alcuni divisori. Nessuna fotografia da terra.

La forma dei tetti in `data/regione/tetti.json.gz` è **ricavata** da quelle
altezze (`scripts/tetti_dal_laser.py`): rilievo laser della costa del 2019
(celle di 1 m) verso mare, modello delle superfici del 2008 (celle di 2 m) in
centro. Stessa fonte e stessa licenza (CC BY 4.0, Regione Emilia-Romagna); un
tetto rifatto dopo l'anno del suo rilievo non è quello di oggi.

Dagli stessi servizi, dal 30 dicembre 2026, tre dati in più (condizioni lette
scheda per scheda: `docs/FONTI.md`), tutti **CC BY 4.0, Regione
Emilia-Romagna**:

| Dato | File | Che cosa è stato cambiato |
| --- | --- | --- |
| Database Topografico Regionale (DBTR) | `data/regione/dbtr-*.json.gz` | ritagliato sulla mappa, riportato in latitudine e longitudine, senza attributi |
| Ortofoto RER 2023-24 NIR | `data/regione/infrarosso*`, `vegetazione.json.gz` | ritagliata, ridotta; da essa l'indice di vegetazione |
| DTM 0,5 x 0,5 m RER 2023-24 | `data/regione/rive.json.gz` | ritagliato attorno all'acqua |

Il gioco non li legge ancora: servono a chi lavora alla mappa.

**Dati aperti del Comune di Rimini.** Edifici, monumenti e chiese, parchi
denominati in `data/comune/` vengono dai dati aperti cartografici del **Comune
di Rimini, ufficio SIT** (<https://dati.comune.rimini.it>), licenza **CC BY
4.0**, scaricati il 30 dicembre 2026: ritagliati sulla mappa, senza i campi
di servizio. Ogni file porta scheda, licenza e data.

## Materiali fotografici

I set in `assets/materials/` vengono da **Poly Haven** (<https://polyhaven.com>)
e sono di pubblico dominio (CC0 1.0). Ogni cartella ha un file `fonte.json`
con nome del materiale, autori e pagina d'origine. Il CC0 non chiede di citare
nessuno: lo facciamo lo stesso.

Le texture dipinte in codice (`crates/materials`) sono parte di questo
progetto.

## Caratteri

- **Lato** — © Łukasz Dziedzic, SIL Open Font License 1.1
  (`assets/fonts/Lato-LICENZA.txt`).
- **Cardo** — © David J. Perry, SIL Open Font License 1.1
  (`assets/fonts/Cardo-LICENZA.txt`).

Con questi tre file sono scritte anche le insegne dei negozi, le targhe delle vie
e i numeri civici della mappa (ADR 0031): le lettere sono dipinte dai contorni del
carattere, senza cambiarlo.

## Nomi e insegne dei negozi

I nomi sono quelli che si leggono sulle fotografie **rimini3dproject2027** (uso
libero per questo progetto; non sono nella repo) e su quelle dell'autore, dei suoi
familiari e amici, e dicono solo che lì c'è quel negozio. Nomi e marchi restano dei
loro proprietari, che con questa mappa non hanno a che fare. Dove più sotto è
scritto che le insegne restano fuori, vale per com'era prima del 31 dicembre 2026.
I marchi disegnati, i caratteri propri di un'azienda, i nomi di persone, i telefoni
e gli indirizzi web restano fuori.

## Programmi

Il gioco è scritto in Rust con il motore **Bevy** (MIT o Apache 2.0) e con le
librerie elencate in `Cargo.lock`, ognuna con la sua licenza libera.

L'anteprima nel browser usa **three.js** (MIT, © three.js authors): la sua
licenza è in `web/lib/LICENSE-three.txt`.

## Fotografie di riferimento

Per le proporzioni di alcuni monumenti si sono guardate fotografie di
licenza libera su Wikimedia Commons, senza copiarne nulla nel gioco: per la
torre dell'Orologio la categoria «Torre dell'Orologio (Rimini)»
(<https://commons.wikimedia.org/wiki/Category:Torre_dell'Orologio_(Rimini)>),
in particolare `File:Torre dell'orologio Rimini.jpg`.

Per palazzo Garampi (piazza Cavour) le misure della facciata sono state prese
su `File:Rimini, palazzo garampi (comune) 01.JPG` (Sailko, CC BY-SA 3.0),
raddrizzata sul piano del muro e messa in scala con la lunghezza della mappa;
per i dettagli e i rilievi (volte e catene del portico, parete di fondo,
colonne d'angolo, nicchia, ringhiere, pluviali) si sono guardate
`File:Palazzo Garampi a Rimini.jpg` (Thomass1995, CC BY-SA 4.0),
`File:Palazzo Garampi - Rimini.jpg` (Diego Baglieri, CC BY-SA 4.0),
`File:Palazzo Garampi, RImini Italy.JPG` (Il Malatestiano, CC BY-SA 4.0) e
`File:IT-RN-Rimini069.jpg` (Szeder László, CC BY-SA 4.0). I gradini fra i
pilastri sono contati sulla stessa fotografia di Sailko; la terrazza, i
gradoni, le semicolonne e la scala d'angolo dell'Arengo vengono da
`File:IT-RN-Rimini073.jpg` e `File:IT-RN-Rimini074.jpg` (Szeder László,
CC BY-SA 4.0), `File:Palazzo dell'Arengo - Rimini 9.jpg` (Diego Baglieri,
CC BY-SA 4.0), dal modello del terreno e dall'ortofoto della Regione. Gli
altri lati di palazzo Garampi: `File:Corso d'Augusto - panoramio.jpg` (Mister
No, CC BY 3.0) misurata per il fianco sul Corso, `File:SG109334.JPG` (Flying
Russian, CC BY-SA 3.0) per la settima campata, `File:Rimini, Province of
Rimini, Italy - panoramio (36).jpg` (karel291, CC BY 3.0) per il portico visto
dal Corso, `File:IT-RN-Rimini073.jpg` per la testata verso l'Arengo. Nel
gioco entrano solo i numeri e le forme ricavati, non le immagini. La lunghezza del tetto
viene dall'ortofoto regionale a 20 cm
(`data/regione/dettagli/piazza-cavour.jpg`).

Per il tratto nord del corso d'Augusto (da piazza Tre Martiri al ponte di
Tiberio) si sono guardate, per capire materiali, piani e colori:

- chiesa di Santa Maria dei Servi: `File:Chiesa di Santa Maria dei Servi,
  Rimini.jpg`, `(2).jpg` e `(3).jpg` (Goletta, CC BY-SA 4.0),
  `File:IT-RN-Rimini091.jpg` (Szeder László, CC BY-SA 4.0), `File:Police car
  Italy 04.JPG`, `05.JPG` e `06.JPG` (Dickelbers, CC BY-SA 4.0: il basamento
  e il fianco dietro le auto);
- palazzo ex Aquila d'Oro: `File:Corso d'Augusto - panoramio.jpg` (Mister No,
  CC BY 3.0), dove si contano i suoi tre piani oltre palazzo Garampi; la data
  della facciata viene dalla pagina del Comune di Rimini sul palazzo;
- le case davanti al ponte di Tiberio: `File:Rimini - Ponte di Tiberio e
  centro storico - 2024-09-28 20-34-19 001.jpg` (Terragio67, CC BY-SA 4.0),
  di cui si è ricostruito il punto di ripresa dal ponte e dalla chiesa dei
  Servi per sapere quale casa è quale, e per stimare le altezze della
  facciata e del campanile dei Servi; `File:Rimini, Province of Rimini, Italy
  - panoramio (19).jpg`, `(28).jpg` e `(33).jpg` (karel291, CC BY 3.0);
- ex chiesa di Santa Maria ad Nives: `File:Chiesa di Santa Maria ad Nives,
  Rimini.jpg` e `(2).jpg` (Goletta, CC BY-SA 4.0), `File:IT-RN-Rimini090.jpg`
  (Szeder László, CC BY-SA 4.0); piazza Cavour verso il Corso:
  `File:IT-RN-Rimini089.jpg` (Szeder László, CC BY-SA 4.0).

Per la testa del ponte di Tiberio dal lato del Corso, via Bastioni
Settentrionali (la strada lungo il fiume) e l'imbocco di via dei Cavalieri:
riprese stradali di anthony12 su KartaView, CC BY-SA 4.0 (link della ripresa
da aggiungere), quattro immagini raddrizzate con la mappa, il catasto e
l'ortofoto regionale a 20 cm (`data/regione/dettagli/verde-tiberio.jpg`) per
misurare case, muretto e ringhiera. Le immagini non sono nella repo né nel
gioco.

Anche qui nel gioco entrano solo parole e numeri (`data/osm/correzioni.json`,
con la fonte accanto a ogni voce). I tetti e i fronti del tratto si sono letti
sulle ortofoto regionali a 20 cm `data/regione/dettagli/corso-medio.jpg` e
`corso-servi-tiberio.jpg`.
Per il corso d'Augusto fra piazza Tre Martiri e l'Arco si sono guardate, su
Wikimedia Commons: `File:IT-RN-Rimini034.jpg`, `File:IT-RN-Rimini027.jpg` e
`File:IT-RN-Rimini049.jpg` (Szeder László, CC BY-SA 4.0); `File:Rimini,
Province of Rimini, Italy - panoramio (17).jpg` e `File:Sant'Antonio di
Padova, Rimini, Province of Rimini, Italy.jpg` (karel291, CC BY 3.0);
`File:Rimini Corso d'Augusto 1.jpg` e `File:Rimini Corso d'Augusto 2.jpg`
(Zairon, CC BY 4.0); `File:Rimini, piazza tre martiri, 01.JPG` e `02.JPG`
(Sailko, CC BY-SA 3.0); `File:Rimini Piazza 3 Martiri 3.jpg` e `4.jpg`
(Paperoastro, CC BY-SA 4.0). Sulla prima, raddrizzata e messa in scala con la
lunghezza della mappa, è misurata la facciata del palazzo ai civici 12-16; dalle
altre vengono piani, materiali e colori del santuario di Sant'Antonio, del
Palazzo delle Poste e dell'edicola della piazza. I tetti e i confini fra le
case sono letti sull'ortofoto regionale a 20 cm
(`data/regione/dettagli/corso-sud.jpg`, `tre-martiri.jpg`).
Per il ponte di Tiberio le misure (luci, pile, altezze degli archi, cornice,
parapetto, edicole) sono state prese su `File:Rimini Ponte di Tiberio Lato
Est 1.jpg` (Zairon, CC BY 4.0), prospetto a valle, messa in scala con le
misure pubblicate e con l'ortofoto regionale a 20 cm
(`data/regione/dettagli/ponte-di-tiberio.jpg`). Per i dettagli si sono
guardate `File:PONTE di TIBERIO vista aerea.JPG` (Claudio Casadei, CC BY-SA
4.0), `File:Vista frontale ponte di Tiberio.JPG` (Irene Giovannini, CC BY-SA
4.0), `File:Rimini Ponte di Tiberio Lato Est 3.jpg` e `File:Rimini Ponte di
Tiberio Lato Ovest 01.jpg` e `09.jpg` (Zairon, CC BY 4.0), `File:Ponte di
tiberio, rimini, 06 spalletta.JPG` e `07 carreggiata.JPG` (Sailko, CC BY-SA
3.0). Nel gioco entrano solo i numeri ricavati, non le immagini, e delle
iscrizioni solo la lastra, senza il testo.

I colori del ponte di Tiberio e il mattone delle sponde accanto sono tarati
sui pixel di: `File:Rimini - ponte di Tiberio - 2026-09-30 18-40-27 001.jpg` e
`18-31-00 001.jpg` (Clarkfor, CC BY-SA 4.0: la stessa pietra al sole e in
ombra, marzo 2026), `File:Ponte di tiberio, rimini, 07 carreggiata.JPG`
(Sailko, CC BY-SA 3.0: granito, cordoli, parapetto da dentro) e le
fotografie dell'autore, dei suoi familiari e amici, una sotto un cielo velato
(da lì anche le croste del parapetto, le lastre rotte e i giunti chiari del
piano). Guardate per controllo:
`File:Il ponte di Tiberio innevato.jpg` (GianlucaMoretti, CC BY-SA 4.0, cielo
coperto ma colori ritoccati), `File:P71226-155652.jpg` (Cifo Buscemi, CC BY-SA
4.0), `File:Rimini Ponte di Tiberio Lato Est 1.jpg` e `Lato Ovest 01.jpg`
(Zairon, CC BY 4.0). Nessuna di queste immagini è nel gioco.

Per il palazzo dell'Arengo le misure della facciata sono state prese su
`File:Wikilovesmonuments2016 - palazzo dell'arengo.jpg` (Emilio Salvatori,
CC BY-SA 4.0), raddrizzata sul piano del muro; la scala orizzontale viene dal
passo dei merli letto sull'ortofoto regionale a 20 cm, quella verticale da
`File:Palazzo dell'Arengo - Rimini 1.jpg` (Diego Baglieri, CC BY-SA 4.0). Per
i dettagli si sono guardate fotografie di Thomass1995, Clarkfor, RatMan1234,
Szeder László (CC BY-SA 4.0), Fortepan/Kristek Pál, Flying Russian
(CC BY-SA 3.0), Acediscovery (CC BY 4.0), karel291 (CC BY 3.0), Aschroet
(CC0). Nel gioco entrano solo i numeri ricavati, non le immagini.
Per gli altri lati dell'Arengo e per la sua torre: `File:Rimini - Palazzo
dell'Arengo - 2026-09-30 19-00-31 001.jpg` (Clarkfor, CC BY-SA 4.0), su cui
sono misurate la quadrifora del fianco e le proporzioni della torre;
`File:Palazzo dell'Arengo - Rimini 5.jpg` e `File:Palazzo dell'Arengo -
Rimini 9.jpg` (Diego Baglieri, CC BY-SA 4.0) per il retro e per il fianco con
la scala; `File:IT-RN-Rimini073.jpg` e `File:IT-RN-Rimini074.jpg` (Szeder
László, CC BY-SA 4.0) per il piede della scala e l'interno della loggia. La scala (quote, leone,
lapidi, arco) è rimisurata su `File:IT-RN-Rimini073.jpg`, `File:Palazzo
dell'Arengo - Rimini 9.jpg` e `File:Rimini, Province of Rimini, Italy -
panoramio (40).jpg` (karel291, CC BY 3.0); guardate anche `File:SG109348.JPG`
(Flying Russian, CC BY-SA 3.0) e `File:Particolare del Palazzo.jpg`
(Marmarygra, CC BY-SA 4.0). La posizione e la pianta della torre vengono dalla mappa e dall'ortofoto
regionale a 20 cm.

Per il Palazzo del Podestà e il corpo di raccordo con l'Arengo le misure sono
prese su `File:13 palazzo del podesta.jpg` (Emilio Salvatori, 2007, CC BY-SA
4.0) e `File:Rimini 2.jpg` (Aschroet, 2015, CC0), messe una sull'altra sul
piano del fronte e in scala con la lunghezza della mappa; il retro su
`File:Palazzo dell'Arengo - Rimini 5.jpg` (Diego Baglieri, 2015, CC BY-SA 4.0).
Guardate per controllo: `File:Rimini, Province of Rimini, Italy - panoramio
(43).jpg` (karel291, CC BY 3.0) e quelle dell'elenco nella scheda di chi ci ha
lavorato prima: `File:Palazzo del Podestà di Rimini.jpg` (Thomass1995),
`File:Palazzo del Podestà, Rimini.jpg` (Fringio), `File:Palazzo del Podestà -
Rimini 1.jpg` e `2.jpg` (Diego Baglieri), `File:Teatro Amintore Galli e Palazzo
del Podestà.jpg` (Congolandia.g), tutte CC BY-SA 4.0. Terrazza, passo dei merli
dei fianchi e altezze: ortofoto a 20 cm, modello del terreno e delle superfici
della Regione Emilia-Romagna (CC BY 4.0).

Per la fontana della Pigna e il monumento a Paolo V: raggio della vasca
dall'ortofoto regionale a 20 cm e dal contorno di OpenStreetMap; altezze e
proporzioni da `File:Wikilovesmonuments2016 - fontana della pigna.jpg` (Emilio
Salvatori, CC BY-SA 4.0) e `File:Rimini, teatro galli (p. cavour) 01.JPG`
(Sailko, CC BY-SA 3.0); guardate anche `File:Fontana della Pigna (Rimini), da
sud.jpg` (Congolandia.g, CC BY-SA 4.0) e `File:Rimini 6.jpg` (Aschroet, CC0).
La statua nel gioco è una figura generica, non un ritratto.

Per il teatro Amintore Galli in piazza Cavour le misure del fronte sono state
prese su `File:Rimini, teatro galli (p. cavour) 01.JPG` (Sailko, CC BY-SA
3.0), raddrizzata; quelle del fianco verso piazza Malatesta su `File:Piazza
Malatesta, Rimini, luglio 2022.jpg` (Gheeeeeet, CC0), di cui si è ricavato il
punto di ripresa; colonne, portico, porte e lunette su `File:Rimini
Piazza Cavour Teatro Amintore Galli Esterno 5.jpg` (Zairon, CC BY 4.0).
Guardate anche `File:Rimini Piazza Malatesta.jpg` (Zairon, CC BY 4.0) per le
aperture della sala, `File:Rimini, Province of Rimini, Italy - panoramio
(53).jpg` (karel291, CC BY 3.0) per i muri antichi rimasti prima della
ricostruzione e `File:Rimini 6.jpg` (Aschroet, CC0). Posizione, corpi e tetti
dall'ortofoto regionale a 20 cm (`data/regione/dettagli/verde-cavour.jpg`);
lunghezza e larghezze confrontate con la descrizione di Genesio Morandi
riportata nella tesi di Livio Petriccione (Università di Udine,
<https://air.uniud.it/retrieve/e27ce0c5-65ae-055e-e053-6605fe0a7873/10990_839_Tesi_Petriccione%20Livio.pdf>).
Nel gioco entrano solo i numeri ricavati, non le immagini, e dell'iscrizione
solo la tabella, senza il testo.

Per le case in testa al corso d'Augusto davanti al ponte di Tiberio (la casa
gialla d'angolo, il palazzo accanto, il corpo basso sul fiume, l'ex chiesa di
Santa Maria ad Nives): finestre, piani, persiane e proporzioni letti su
`File:Rimini - Ponte di Tiberio e centro storico - 2024-09-28 20-34-19 001.jpg`
(Terragio67, CC BY-SA 4.0) e `File:Rimini, Province of Rimini, Italy -
panoramio (19).jpg` (karel291, CC BY 3.0); guardate anche, da chi ha scritto
la prima scheda, `panoramio (28).jpg` (karel291, CC BY 3.0), `File:Chiesa di
Santa Maria ad Nives, Rimini.jpg` e `(2).jpg` (Goletta, CC BY-SA 4.0),
`File:IT-RN-Rimini090.jpg` (Szeder László, CC BY-SA 4.0). Fronti e profondità
dalla mappa, altezze dal rilievo della Regione. Nel gioco entrano solo i
numeri ricavati, non le immagini.

**Catasto.** I confini fra le case dentro alcuni isolati vengono dalla
cartografia catastale dell'**Agenzia delle Entrate** (servizio WFS INSPIRE
delle particelle, `wfs.cartografia.agenziaentrate.gov.it`), dati aperti con
licenza **CC BY 4.0**: «Agenzia delle Entrate — cartografia catastale». Nella
repo: `data/catasto/` (ogni file porta fonte, licenza e data); nel gioco
entrano solo i fronti e le profondità ricavati (`docs/DATI.md`, «Le case dal
catasto»).
Per le pavimentazioni: che piazza Cavour è di cubetti di porfido posati ad
archi, col cordolo grigio davanti a palazzo Garampi e l'anello di lastre
attorno alla fontana, si vede in `File:Rimini, palazzo garampi (comune)
01.JPG` (Sailko, CC BY-SA 3.0), `File:Piazza Cavour, Rimini.jpg` (Xstg,
CC BY-SA 3.0), `File:Rimini Piazza Cavour 3.jpg` (Zairon, CC BY 4.0) e
`File:IT-RN-Rimini089.jpg` (Szeder László, CC BY-SA 4.0); la carreggiata di
granito del ponte di Tiberio in `File:Ponte di tiberio, rimini, 07
carreggiata.JPG` (Sailko, CC BY-SA 3.0); i listelli a spina del Corso verso
l'Arco in `File:L'eterno ARCO IMPERIALE da SECOLI osserva passanti e
viandanti.JPG` (Claudio Casadei, CC BY-SA 4.0) e `File:IT-RN-Rimini034.jpg`
(Szeder László, CC BY-SA 4.0). Posizioni e colori vengono dall'ortofoto
regionale a 20 cm. Le texture sono dipinte in codice: delle fotografie non
entra niente.

La sezione del Corso (lastre a spina, corsi di lastre, bande di cubetti,
marciapiedi) è misurata su `File:L'eterno ARCO IMPERIALE da SECOLI osserva
passanti e viandanti.JPG` (Claudio Casadei, CC BY-SA 4.0, 2015), raddrizzata
sul piano del suolo, e sull'ortofoto regionale a 20 cm; il tratto pedonale fra
piazza Cavour e piazza Tre Martiri si vede in `File:Rimini Corso d'Augusto.JPG`
(RiminiCity, CC BY-SA 3.0, 2011), quello verso l'Arco in
`File:IT-RN-Rimini034.jpg` (Szeder László, CC BY-SA 4.0, 2016). Aperta e
inutile per il suolo, coperto dal mercato: `File:Rimini Corso d'Augusto 2.jpg`
(Zairon, CC BY 4.0). La testa del ponte di Tiberio lato Corso, via Bastioni
Settentrionali, l'assito, lo slargo di via dei Cavalieri e la sponda di
mattoni sono misurati e visti nelle riprese stradali di anthony12 su
KartaView, CC BY-SA 4.0 (link della ripresa da aggiungere).

Come sono posati i cubetti di piazza Cavour (da che parte guardano gli archi,
quanto sono larghi, quanto distano i filari) è misurato su `File:Rimini -
Fontana della Pigna - 2026-09-30 19-04-04 001.jpg` (Clarkfor, CC BY-SA 4.0),
`File:Rimini Cavour Square.jpg` (Paperoastro, CC BY-SA 4.0) e `File:Teatro
Amintore Galli e Palazzo del Podestà.jpg` (Congolandia.g, CC BY-SA 4.0), messe
in scala con le misure dei palazzi e con le quote del terreno della Regione, e
sull'ortofoto regionale a 20 cm. I ventagli attorno alla fontana e i giunti di
malta si vedono in `File:IT-RN-Rimini089.jpg` (Szeder László, CC BY-SA 4.0) e
nella prima delle tre; guardata anche `File:Rimini Piazza Cavour Fontana della
Pigna 2.jpg` (Zairon, CC BY 4.0).

Per l'Arco d'Augusto le misure sono state prese su `File:Arco di Augusto -
Rimini - facciata SE.jpg` (Paperoastro, CC BY-SA 4.0: mostra la faccia verso
la città) messa in scala con la luce del fornice pubblicata dal Comune di
Rimini, e su `File:Arco di Augusto - Rimini - facciata NW.jpg` (Paperoastro,
CC BY-SA 4.0: la faccia verso Roma); per i dettagli si sono guardate
`File:Arco di Augusto - laterale.jpg` e `File:In cima all'Arco di Augusto.jpg`
(Opi1010, CC BY-SA 4.0). Posizione, verso, monconi delle mura e resti delle
torri vengono dall'ortofoto regionale a 20 cm
(`data/regione/dettagli/corso-sud.jpg`). Letti, non copiati: la pagina del
Comune (riminiturismo.it) e A. Fiorini, «An Urban Archeological Project in
Rimini», GROMA 2018. Nel gioco entrano solo i numeri ricavati; clipei e testa
di toro sono rilievi generici e le lastre dell'iscrizione non portano testo.

Per i palazzi in fondo al corso d'Augusto (Poste, isolato di fronte, civici
27-13, palazzo ai civici 12-16): misure di pilastri, aperture, fasce e gronde
prese ricostruendo le macchine di `File:IT-RN-Rimini027.jpg` e
`File:IT-RN-Rimini034.jpg` (Szeder László, CC BY-SA 4.0), `File:Rimini,
Province of Rimini, Italy - panoramio (17).jpg` (karel291, CC BY 3.0),
`File:Rimini Corso d'Augusto 1.jpg` e `File:Rimini Corso d'Augusto 2.jpg`
(Zairon, CC BY 4.0), tutte su Wikimedia Commons; contorni dalla mappa e dal
catasto (Agenzia delle Entrate, CC BY 4.0), suolo dal terreno della Regione.
Nel gioco entrano solo i numeri ricavati e i colori; insegne e scritte no.

Per la stazione (fabbricato viaggiatori e ferrovia): misure del fronte sul
piazzale prese su `File:Stazione FS di Rimini (maggio 2011).jpg` (Cicciotto,
pubblico dominio), messa in scala con l'ortofoto regionale a 20 cm
(`data/regione/dettagli/stazione.jpg`); guardate per composizione, colori,
lato binari, marciapiedi e pensiline: `File:Rimini FS gennaio2011.jpg`
(Michele1978rimini, pubblico dominio), `File:Rimini, přednádražní
prostor.jpg` (Aktron, CC BY-SA 4.0), `File:Rimini - Piazza della
stazione.jpg` (cartolina d'epoca, autore ignoto, pubblico dominio),
`File:Stacione Rimini - panoramio.jpg` (Mister No, CC BY 3.0), `File:Rimini
FS.JPG` (Valentino1, pubblico dominio), `File:Rimini, Province of Rimini,
Italy - panoramio (5).jpg` (Luca Vanz, CC BY-SA 3.0), `File:Rimini,
nástupiště.jpg` (Aktron, 2024, CC BY-SA 4.0: marciapiedi 1 e 2-3, pilastri
della pensilina). Il passo dei pilastri è misurato sulla foto di Valentino1,
la loro fila e l'altezza della pensilina 1 su quella di Mister No; le quote
di marciapiedi e binari sono del rilievo laser 2023-24 della Regione, le
fasce dei marciapiedi della sua ortofoto a 20 cm. Date e progettista da
Wikipedia in italiano («Stazione di Rimini»). Nel gioco entrano solo i numeri
ricavati; il nome della stazione e ogni marchio restano fuori.

Il **piazzale** e gli **edifici attorno** (licenza letta file per file sulla
pagina di Wikimedia Commons, dicembre 2026):

| File | Autore, anno | Licenza | Che cosa se ne è preso |
| --- | --- | --- | --- |
| `File:Rimini, přednádražní prostor.jpg` | Aktron, 2024 | CC BY-SA 4.0 | materiali del piazzale: lastre chiare, mattoni sotto i platani, guida scura, aiuole ad arbusti |
| `File:Rimini Station terminal (Metromare) 01.jpg` | Comune di Rimini, 2019 | CC BY 4.0 | pensilina e banchina del Metromare: passo dei pali, bracci, altezza in proporzione |
| `File:Via Dante Alighieri a Piazzale Cesare Battisti felől nézve. Fortepan 75582.jpg` | Fortepan / Kristek Pál, 1970 | CC BY-SA 3.0 | palazzo d'angolo del piazzale e palazzo di mattoni di via Dante: aperture, balconi, colori di allora |
| `File:Rimini palazzone.JPG` | Valentino1 | pubblico dominio | grattacielo: campate dei due lati verso la stazione |
| `File:Rimini, Grattacielo, 5.jpeg` | Aisano | CC0 | grattacielo: riscontro delle campate, conto dei piani |
| `File:Rimini - stazione ferroviaria - magazzino merci.jpg` | karel291, 2009 | CC BY 3.0 | ex magazzino merci: muri, sporti, porta |

Contorni, righe e quote del piazzale vengono dall'ortofoto a 20 cm e dal
rilievo laser della Regione. Insegne, marchi, scritte e persone di queste foto
restano fuori.

La **vecchia Pescheria** di piazza Cavour (licenza letta file per file con
l'API di Wikimedia Commons, 30 dicembre 2026):

| File | Autore | Licenza | Che cosa se ne è preso |
| --- | --- | --- | --- |
| `File:Antica Pescheria di Rimini.jpg` | Thomass1995, 2018 | CC BY-SA 4.0 | tutte le misure del fronte; colore delle due case accanto |
| `File:Rimini, antica pescheria, retro 01.JPG` | Sailko, 2013 | CC BY-SA 3.0 | retro, passo dei pilastri, verso delle lastre, paracarri |
| `File:Rimini - Vecchia Pescheria.jpg` | Santilasca, 2008 | CC BY-SA 3.0 | arcone del retro, banchi, capriate |
| `File:Corridoio d'archi.jpg`, `File:Sei archi.jpg` | Marmarygra, 2015 | CC BY-SA 4.0 | interno: banchi, tetto, lesene; fronte di scorcio |
| `File:Antica pescheria, Rimini Italy.JPG` | Il Malatestiano, 2012 | CC BY-SA 4.0 | riscontro del fronte |
| `File:Vecchia pescheria - Rimini - fontana.jpg` | Paperoastro, 2015 | CC BY-SA 4.0 | una fontanella |

Riscontro del fronte, pluviali, ciottoli del vicolo, piani e colori delle due
case accanto; misure del retro, banchi, pavimento, fontanella, sporco:
**fotografie dell'autore, dei suoi familiari e amici** (30 dicembre 2026; non
sono nella repo).

Anno (1747), architetto (Giovan Francesco Buonamici) e descrizione da
italia.it, riminiturismo.it e ilcapochiave.it: solo i fatti. Larghezza,
tetto e colmo da OpenStreetMap, ortofoto e modello delle superfici della
Regione. La scritta della lapide, l'affresco e le insegne restano fuori.

**Superfici vissute**: dove stanno colature, crosta, umido, scaglie e mattoni di
altro tono sulla Pescheria e sulla casa crema alla sua sinistra, e le loro
tinte, sono letti su fotografie dell'autore, dei suoi familiari e amici (30
dicembre 2026; non sono nella repo). Le misure della casa (marcapiani, finestre,
gronda, rivestimento) da `File:Antica Pescheria di Rimini.jpg` (Thomass1995,
CC BY-SA 4.0) e, per gli assi più lontani, da una di quelle fotografie. Il
foglio della patina è dipinto in codice: non contiene pezzi di fotografia.

## Castel Sismondo e piazza Malatesta

Da queste immagini di Wikimedia Commons (licenza letta file per file) sono state
ricavate solo misure, forme e colori; nessuna è nel gioco. Quelle di Zairon sono
la serie «Rimini Castel Sismondo Esterno …» nella categoria «Castel Sismondo»: qui
c'è la fine del nome.

| File | Autore | Licenza | A che cosa è servito |
| --- | --- | --- | --- |
| `File:Castel Sismondo Rimini plan.jpg` | RiminiCity | CC BY-SA 3.0 | pianta delle opere, adattata all'ortofoto |
| «… Lato Ovest 1», «2», «3» | Zairon, 30 aprile 2022 | CC BY 4.0 | mura e fossato verso ovest, palazzo, torre nord |
| «… Lato Sud-Ovest» | Zairon, 30 aprile 2022 | CC BY 4.0 | corpo sud-ovest, torre mozza |
| «… Cortile Interno 1», «2» | Zairon, 30 aprile 2022 | CC BY 4.0 | corte, muro coi merli, biglietteria, selciato |
| «… Lato Est 01» | Zairon, 30 aprile 2022 | CC BY 4.0 | riscontro del fronte e del giardino |

Fronte verso la vasca, piazza, vasca, muretti, vasi e colori: **fotografie
dell'autore, dei suoi familiari e amici** (30 dicembre 2026; non sono nella
repo). Quote dal laser nazionale; prati, vialetti e passerella
dall'ortofoto a 20 cm della Regione Emilia-Romagna (vedi «Rilievi aerei»).
Rilievi e lapidi del portale sono lastre lisce: né figure né scritte.

## Arco d'Augusto: i colori

I colori dell'Arco, dei tratti di mura, del prato e del selciato sono letti su
due fotografie di giorno indicate dall'autore come prese dal sito del Comune di
Rimini (30/12/2026; autore non indicato). Sono servite solo a leggere dei
colori: le immagini non sono nella repo né nel gioco. Dalla fotografia notturna
mandata con quelle due vengono posto e colore dei fari dell'Arco e di quattro
lampade sulle case intorno. Dalle **fotografie dell'autore** (30/12/2026, le due
facce dell'Arco al sole): altre due letture del selciato e il palo coi proiettori
accanto alle mura.

Per le luci della notte sono state **guardate e misurate** (posto degli
apparecchi, che cosa illuminano, colore della luce) queste fotografie serali di
Wikimedia Commons, licenza letta file per file con l'API il 31 dicembre 2026.
Le immagini non sono nella repo né nel gioco, e insegne, targhe e scritte non sono
riprodotte:

- di Simo.Albo80, 9 ottobre 2025, CC BY-SA 4.0: `File:Piazza Cavour a Rimini e il
  Palazzo dell'Arengo illuminato di notte.jpg`, `File:Antica Pescheria di Rimini
  illuminata nella notte.jpg`, `File:La facciata illuminata nella notte del
  Teatro.jpg`, `File:Torre dell’Orologio di Rimini illuminata nella notte.jpg`,
  `File:Il Tempietto di Sant’Antonio nella notte di Rimini.jpg`, `File:Tempio
  Malatestiano di Rimini nella luce della notte.jpg`, `File:Ponte di Tiberio a
  Rimini riflesso nell’acqua nella notte.jpg`, `File:Arco d’Augusto a Rimini
  illuminato nella notte.jpg`;
- `File:Castel Sismondo di sera.jpg`, Perpaulo40, 2018, CC BY-SA 4.0;
- `File:Piazza Cavour Rimini notte.jpg`, Alessandrovaldes89, 2020, CC BY-SA 4.0;
- `File:3 martiri in blu.JPG`, Alice.grussu, 2012, CC BY-SA 3.0.

Le misure degli impianti stimati (altezza e passo dei pali, colore della luce)
vengono dai progetti pubblicati dal Comune di Rimini, elencati in `DATI.md`:
numeri, nessun testo né disegno.

## I prati attorno al ponte di Tiberio

Il parapetto coi pilastrini, la testa del ponte e l'erba consumata sono letti su
tre **fotografie dell'autore, dei suoi familiari e amici** (31/12/2026; non sono
nella repo). Alzate e scale di corten, lamiere, panche, piattaforme di ghiaietto,
piazzale di mattoni coi gradoni, pini, siepe, pali d'ormeggio, ringhiera del
belvedere: forme e colori guardati su **immagini indicate dall'autore come prese dal
sito del Comune di Rimini** (31/12/2026; autore non indicato), né nella repo né
nel gioco. Mattoni, scala, cordolo, gradoni verdi e assito di piazza sull'Acqua
anche su altre fotografie mandate dall'autore lo stesso giorno (solo forme e
colori). Il dipinto sul muro vero è l'opera di un artista e **non è riprodotto
né imitato**: sul muro va un quadro nostro, di altro soggetto, fatto con un
generatore di immagini su una nostra descrizione (`scripts/murale.py`). Posto e misure in pianta:
ortofoto RER 2023-24 a 20 cm; quote: DTM 0,5 m RER 2023-24. Regione
Emilia-Romagna, CC BY 4.0.

## Che cosa NON è stato usato

Niente di Google Maps o Street View: i loro termini non permettono di copiarne
i contenuti né di ricavarne modelli. Vedi `docs/adr/0002-dati-aperti.md`.

**Ponti, banchine e rive del porto canale** (30 dicembre 2026): quote dal DTM
0,5 x 0,5 m RER 2023-24, contorni dei ponti dal Database Topografico Regionale,
posto del ponte di Tiberio dall'ortofoto a 20 cm, quota dei piani dal modello
delle superfici del 2008: Regione Emilia-Romagna, CC BY 4.0, rielaborati
(`scripts/banchine_regione.py`). Percorsi delle scale e della passerella:
© OpenStreetMap contributors, ODbL. Luci delle arcate e altezza dei marciapiedi
del ponte di Tiberio: scheda [Art Bonus](https://artbonus.gov.it/ponte-di-tiberio.html)
(solo i numeri). Il numero delle pile del ponte dei Mille e i materiali della
sponda di fronte: riprese stradali di anthony12 su KartaView, CC BY-SA 4.0 (link
della ripresa da aggiungere), guardate, non copiate.

## Piazza Tre Martiri: palazzi, portici, torre, tempietto, chiesa

Da queste fotografie di Wikimedia Commons (licenza letta file per file) sono
state ricavate solo misure e colori; nessuna immagine e' nel gioco.

| File | Autore | Licenza | A che cosa e' servito |
| --- | --- | --- | --- |
| `File:Rimini Piazza 3 Martiri 1.jpg`, `2.jpg`, `3.jpg` | Paperoastro | CC BY-SA 4.0 | palazzo bianco, case del lato sud e sud-ovest, palazzo di mattoni |
| `File:Rimini, piazza tre martiri, 01.JPG`, `03.JPG` | Sailko | CC BY-SA 3.0 | casa gialla, canonica, civico 49, casa degli archi, torre |
| `File:Piazza Tre Martiri - Rimini 1.JPG` | Diego Baglieri | CC BY-SA 4.0 | palazzo bianco, loggia della torre |
| `File:Rimini, Piazza Tre Martiri al tramonto.jpg` | Supermabi | CC BY-SA 4.0 | palazzo bianco, palazzo di mattoni, statua |
| `File:Rimini Torre dell'Orologio 1.jpg` | Zairon | CC BY 4.0 | torre, casa d'angolo, via IV Novembre |
| `File:Rimini Tempietto di Sant'Antonio 1.jpg` | Zairon | CC BY 4.0 | chiesa dei Paolotti |
| `File:Rimini - tempietto di Sant'Antonio - 2026-09-30 18-50-47 001.jpg` | Clarkfor | CC BY-SA 4.0 | tempietto, ali della chiesa |

Punti a terra: il lastricato misurato sull'ortofoto 2023-24 della Regione
Emilia-Romagna (CC BY 4.0). Pianta: OpenStreetMap (ODbL).

Secondo giro (31 dicembre 2026): forme e quote di torre, tempietto e chiesa,
rientri ai lati della torre, fianchi delle due case d'angolo con via IV
Novembre, lampioni, lastricato e colori vengono da **fotografie dell'autore,
dei suoi familiari e amici** (30 dicembre 2026; non sono nella repo). La scala
delle parti alte viene dal laser nazionale (Ministero dell'Ambiente, voli 2008,
CC BY 4.0). Scritte, nomi, stemmi, insegne e figure non sono riprodotti.

Come poggiano a terra le colonne del Teatro Galli (dadi di pietra fino alla
piazza, i gradini fra l'uno e l'altro) e la scala a due rampe del Podestà (il
fianco chiuso di blocchi di pietra) è letto su fotografie dell'autore, che non
sono nella repo.

## Il Tempio Malatestiano e il suo sagrato

Guardati e misurati, mai copiati nel gioco. Facciata: **fotografie
dell'autore, dei suoi familiari e amici** (30 dicembre 2026; non sono nella
repo), quattro risolte insieme. Fianco destro, fine del rivestimento, porta
laterale, sagrato, paracarri e palazzi attorno: diciassette fotografie di
**rimini3dproject2027** (uso libero per questo progetto, 31 dicembre 2026; non
sono nella repo). Fianchi, coro, fregio dello zoccolo e interno: Wikimedia
Commons, serie «Rimini Tempio Malatestiano» di **Zairon**, 30 aprile 2022,
CC BY 4.0 (Esterno Coro; Esterno Lato Ovest 1, 2, 3, 5; Interno Navata Sud-Est
1; Interno Navata Nord-Ovest 1, 3). Ortofoto a 20 cm, terreno e database
topografico: **Regione Emilia-Romagna**, CC BY 4.0. Quote di tetti e campanile:
laser nazionale, Ministero dell'Ambiente, 2008, CC BY 4.0. Il fregio dello
zoccolo, i tondi, i festoni e i marmi della lunetta sono ridisegnati in codice
(`crates/materials/src/carving.rs`) senza stemmi, iniziali né volti;
l'iscrizione e le lapidi sono segni che non dicono niente.

## Porta Montanara

Guardate e misurate, mai copiate nel gioco: due fotografie dell'autore, dei
suoi familiari e amici (le due facce, di fronte). Da Wikimedia Commons:
`File:Rimini, porta montanara, est. 02.JPG`, `…, est. 04.JPG` e
`…, int. 01.JPG` (Sailko, CC BY-SA 3.0); `File:Porta Montanara di Rimini.jpg`
(Thomass1995, CC BY-SA 4.0); `File:IT-RN-Rimini064.jpg` (Szeder László, CC
BY-SA 4.0); `File:Porta Montanara - Rimini 2.JPG` (Diego Baglieri, CC BY-SA
4.0: il fronte di San Gaudenzo); `File:Mura Malatestiane.jpg` (Matteo Mammato,
CC BY-SA 4.0: solo per l'aspetto delle mura). Per la ex stazione: `File:Stazione Porta Montanara.jpg` (Skyfall,
CC BY-SA 4.0). Posto: ortofoto a 20 cm e database topografico della Regione
Emilia-Romagna (CC BY 4.0). Confini delle case: Agenzia delle Entrate,
cartografia catastale (CC BY 4.0). Misure e storia del rimontaggio del
2003-04: relazione pubblicata dal Comune di Rimini (solo i fatti).

## Arco d'Augusto, pietra per pietra

Il secondo giro (ADR 0027) legge tutto su **fotografie dell'autore, dei suoi
familiari e amici** (30 dicembre 2026; non sono nella repo): due della faccia
verso Roma (una di fronte al sole, una all'alba da lontano), due di quella verso
la città (una al sole basso, una in ombra, la più recente) e una dal Corso. Ne
vengono i contorni di trecento pietre, i toni di pietra e mattoni, le sagome delle
mura, i ciuffi. Per la forma del rudere di sud-ovest e dei massi ai suoi piedi è
stata guardata anche un'immagine che l'autore dice presa dal **sito del Comune di
Rimini**: solo le forme, dichiarate stima; niente colori né misure. Il selciato
(cubetti a due toni in file a 45°) è misurato sulle stesse fotografie stese sul
piano del suolo, e dalle stesse vengono i colori dei palazzi davanti all'Arco (le
Poste, l'isolato sui pilastri, la casa coi lunghi balconi); per la luce della
notte è stata guardata un'altra immagine del Comune. Il posto di
paracarri e panche viene dall'ortofoto 2023-24 della Regione Emilia-Romagna
(CC BY 4.0). Nessuna immagine, nemmeno un ritaglio, entra nella repo o nel gioco;
le lastre dell'iscrizione restano lisce.

## Il Borgo San Giuliano

Guardate e misurate, mai copiate nel gioco: due fotografie di via Marecchia e
quelle del ponte prese dall'acqua, **fotografie dell'autore, dei suoi familiari
e amici** (30 dicembre 2026; non sono nella repo). Ne vengono le misure e i
colori di ventiquattro case, il selciato, i vasi, i cavi e tre lanterne. I muri
dipinti del Borgo sono opere d'arte recenti: non sono copiati, al loro posto ci
sono campiture lisce di colori qualunque; le targhe delle vie non ci sono.

Viale Tiberio: 66 fotografie, fonte **rimini3dproject2027** (uso libero per questo
progetto, dichiarato dall'autore il 31 dicembre 2026; non sono nella repo). Ne
vengono misure, colori e posizioni; nessuna immagine, nemmeno un ritaglio, entra
nel gioco, e i dipinti sui muri non sono copiati. Dalla stessa fonte vengono le
fotografie di San Gaudenzo e di piazza Mazzini.

Confini delle case e muri delle vie: **cartografia catastale dell'Agenzia delle
Entrate**, CC BY 4.0 (`data/catasto/borgo-san-giuliano.json.gz`, foglio 74 e
vicini, 447 particelle, 31 dicembre 2026; `viale-tiberio.json.gz`, 223
particelle, stesso giorno). Ortofoto a 20 cm: **Regione
Emilia-Romagna**, CC BY 4.0 (`data/regione/dettagli/borgo-san-giuliano.jpg`).
