# Le fonti: che cosa si può usare per la mappa, e che cosa no

Censimento del 30 dicembre 2026. Una fonte entra solo dopo che le sue
condizioni sono state **lette sulla pagina ufficiale** (regola 9 di
`CLAUDE.md`, ADR 0002). Qui c'è il giudizio, voce per voce; come si usano i
dati già presi è in `docs/DATI.md`, il credito in `docs/CREDITI.md`.

I tre giudizi: **USARE ORA** (condizioni lette, dato preso o pronto),
**PIÙ AVANTI** (si può, ma serve altro prima, o rende poco adesso),
**NON USARE** (le condizioni non lo permettono, o non serve a niente qui).

## In breve

| Fonte | Che cosa dà su Rimini | Condizioni | Giudizio |
| --- | --- | --- | --- |
| Regione, **database topografico** (DBTR) | 4.682 case una per una, 6.030 pezzi d'altezza, 229 cortili, 47 km di muri, carreggiate, marciapiedi, 233 aree verdi, 1.346 alberi, 5 ponti | CC BY 4.0 | **USARE ORA**, nella repo |
| Regione, **infrarosso 2023-24** (20 cm) | che cosa è pianta viva e che cosa no | CC BY 4.0 | **USARE ORA**, nella repo |
| Regione, **terreno laser 2023-24 a 0,5 m**, lungo l'acqua | banchine, argini, gradinate | CC BY 4.0 | **USARE ORA**, nella repo |
| Comune di Rimini, **dati aperti del SIT** | 5.557 edifici col numero di mappale, 72 monumenti e chiese col secolo, le mura in pianta, 30 parchi e rotonde col nome | CC BY 4.0 | **USARE ORA**, nella repo |
| Ministero dell'Ambiente, **laser nazionale (PST) a 1 m** | tetti, chiome e suolo di più di mezzo centro, voli febbraio-giugno 2008 | CC BY 4.0 | **USARE ORA**, nella repo (scaricato a mano) |
| Regione, laser 2023-24, superfici e punti | tetti e alberi di oggi a 0,5 m | CC BY 4.0, ma solo su richiesta | PIÙ AVANTI (richiesta scritta) |
| Regione, terreno e fondali della costa 2012 (5 m) | il fondo davanti al porto | CC BY 3.0 | PIÙ AVANTI |
| Regione, uso del suolo 2020 | macchie da 1.600 m² in su | CC BY 4.0 | PIÙ AVANTI (solo fuori dal centro) |
| Copernicus: alberi stradali, copertura arborea | macchie da 500 m², celle da 10 m | libero con attribuzione | PIÙ AVANTI (solo fuori dal centro) |
| IGM, database di sintesi nazionale (DBSN) | una sintesi del DBTR | ODbL | NON SERVE: abbiamo l'originale |
| GBIF / iNaturalist | 3 osservazioni di piante con licenza libera in tutta la mappa | CC0 o CC BY, voce per voce | NON SERVE |
| Alberi monumentali, elenchi nazionale e regionale | nessun albero nel comune di Rimini | elenchi pubblici | NON SERVE |
| Regione, ortofoto AGEA e CGR (con le foglie) | gli alberi in estate | uso ristretto | **NON USARE** |
| Regione, copia del terreno PST (`Dtm1x1PST`) | lo stesso laser del Ministero | solo fini istituzionali | **NON USARE** quella copia |
| Webcam (SkylineWebcams, Windy, Baltic Live Cam) | l'Arco e il porto, oggi | vietano la copia e ogni uso non personale, o non dicono niente | **NON USARE** |
| Censimento del verde del Comune | la specie di ogni albero | chiede credenziali | **NON USARE** |
| Google, Apple, Bing, Mapillary | | vedi ADR 0002 | **NON USARE** |

## Usare ora

### Database topografico regionale (DBTR)

- **Che cos'è**: la carta tecnica della Regione fatta di oggetti, ognuno col
  suo contorno, in scala 1:5.000. È la carta da cui vengono quasi tutti gli
  edifici di OpenStreetMap a Rimini, ma nella versione intera e aggiornata:
  sul centro ci sono oggetti rivisti a settembre 2025 e a luglio 2026.
- **Condizioni**: CC BY 4.0, scritto su ogni scheda del geoportale; il
  servizio dichiara «nessun costo, nessun vincolo d'accesso». Schede lette:
  [ponti](https://geoportale.regione.emilia-romagna.it/catalogo/dati-cartografici/cartografia-di-base/database-topografico-regionale/immobili-e-antropizzazioni/opere-delle-infrastrutture-di-trasporto/layer-1),
  [alberi isolati](https://geoportale.regione.emilia-romagna.it/catalogo/dati-cartografici/cartografia-di-base/database-topografico-regionale/vegetazione/verde-urbano/layer),
  [filari](https://geoportale.regione.emilia-romagna.it/catalogo/dati-cartografici/cartografia-di-base/database-topografico-regionale/vegetazione/verde-urbano/layer-2),
  [servizio](https://geoportale.regione.emilia-romagna.it/servizi/servizi-ogc/elenco-capabilities-dei-servizi-wms/cartografia-di-base/service).
- **Come si prende**: non c'è un servizio di vettori (WFS); il sito ha un
  modulo per prenotare un'estrazione. Il servizio di mappe, però, sa disegnare
  in linee (SVG), coi contorni veri: `scripts/dbtr_regione.py`, flusso
  `DBTR Regione`, una richiesta per strato.
- **Che cosa ha in più di OpenStreetMap**: gli isolati **divisi in case**
  (507 isolati su 1.926 ne contengono da 2 a 67, in tutto 2.984 case), i
  cortili, i muri dei giardini (47 km contro 6), la strada e il marciapiede
  come superfici, le aiuole.
- **Che cosa non ha**, su Rimini: siepi, filari, argini, muri di sostegno,
  scarpate, falde dei tetti, acque del porto canale (strati vuoti).
- **Quanto fidarsi**: sull'ortofoto case, cordoli e aiuole cadono entro un
  metro. Gli **alberi** sono un'altra cosa: quello interrogato viene dalla
  carta del 1977-98, e in piazza Malatesta, rifatta da poco, i punti seguono i
  filari di prima e non le vasche di oggi. Sono un indizio, da incrociare (vedi
  `docs/DATI.md`). Gli
  attributi dei ponti sono sbagliati (quello di Tiberio risulta «su travi»).

### Infrarosso del volo 2023-24

- **Che cos'è**: la quarta banda dello stesso volo dell'ortofoto che usiamo,
  20 cm. Una foglia viva riflette l'infrarosso, un tetto no: l'indice di
  vegetazione li separa senza dubbi (sopra la soglia sta il 71% dei punti
  delle aree verdi e l'1,2% dei tetti).
- **Condizioni**: CC BY 4.0
  ([scheda](https://geoportale.regione.emilia-romagna.it/catalogo/dati-cartografici/cartografia-di-base/immagini/layer-13)).
- **Come si prende**: `scripts/infrarosso_regione.py`, flusso `Infrarosso
  Regione`: cinque immagini, 13 MB.
- **Limite**: è un volo con poche foglie. Verdi sono i sempreverdi e i prati;
  di un platano spoglio si vede appena l'ombra.
- I voli 2022 e 2025-26 della Regione non coprono Rimini (il secondo non
  ancora: da ricontrollare in primavera con `scripts/servizi_regione.py`).

### Terreno a mezzo metro lungo l'acqua

- **Che cos'è**: lo stesso laser 2023-24 di `terreno.json.gz`, che però è
  salvato ogni 2 m e usato su un reticolo di 10. Qui è intero, in una striscia
  di 35 m attorno all'acqua.
- **Condizioni**: CC BY 4.0
  ([scheda](https://geoportale.regione.emilia-romagna.it/catalogo/dati-cartografici/altimetria/layer-60)).
- **Come si prende**: `scripts/rive_regione.py`, flusso `Rive Regione`.
- **Che cosa mostra**: lungo il porto canale corre una **banchina bassa**, a
  circa mezzo metro sul mare, larga da 3 a 12 m, con dietro il muro o la
  scarpata che sale a 3-4,5 m. Ora è nel gioco, fino al ponte dei Mille.
- Il DTM 2022 citato in partenza (`dtmrer2022`) e il laser dei fiumi 2024
  della Protezione civile **non coprono Rimini**.

### Dati aperti del Comune di Rimini

- **Che cosa sono**: gli strati dell'ufficio SIT. Presi tre:
  [Edifici](https://dati.comune.rimini.it/dataset/edifici1),
  [Monumenti e chiese](https://dati.comune.rimini.it/dataset/monumenti-e-chiese),
  [Parchi denominati](https://dati.comune.rimini.it/dataset/parchi1).
- **Condizioni**: Creative Commons Attribuzione su ogni scheda; la versione,
  4.0, la dichiara la piattaforma da cui arrivano i dati, insieme per insieme.
  Nessuna registrazione.
- **Come si prendono**: `scripts/comune_rimini.py`, flusso `Comune Rimini`, un
  insieme per lavoro, solo ciò che sta nell'area della mappa.
- **Che cosa aggiungono**: a ogni edificio il **numero di mappale**, su tutta la
  mappa e non solo nei quattro riquadri del catasto; le **mura della
  città in pianta**, con lo spessore e le torri (circa 1,6 km: sulla mappa sono
  linee), e i muri lungo il canale (0,9 km); per 72 monumenti
  il **secolo**, l'uso e lo stato, e il nome di una trentina che la mappa non
  chiama (palazzo Soleri, palazzo Spina, palazzo Diotallevi…).
- **Che cosa non aggiungono**: altezze e piani (il campo non c'è); alberi (il
  catalogo non ne ha); parchi nuovi (quelli del Comune la mappa li ha tutti).
- **Quanto fidarsi**: gli edifici sono disegnati sul catasto e **pubblicati due
  metri fuori posto**, verso nord-est, tutti dello stesso tanto: si rimettono a
  posto con una somma (`docs/DATI.md`). Anche così la forma torna meno del DBTR
  (71% in comune, contro l'80% fra DBTR e mappa): per i contorni vale il DBTR.
- **Lasciati fuori**: civici e strade (la mappa ne ha già 8.000 e tutte le vie),
  botteghe, alberghi, scuole, incidenti: non servono alla forma della città.

### Laser nazionale a 1 m (PST, Ministero dell'Ambiente)

È la scoperta più grossa: i **tetti che mancavano**. In centro c'era solo il
modello del 2008 a 2 m, sfocato, da cui una falda non si legge
(`docs/DATI.md`, «I tetti misurati dall'alto»).

- **Che cosa dà**: per ogni metro la quota del primo ritorno (tetti e
  chiome), dell'ultimo e del suolo. Le tavolette di Rimini sono del contratto
  140, volate **dal 13 febbraio al 10 giugno 2008** (lo dice il quadro
  d'unione che arriva coi file; la scheda regionale va dal 2008 al 2010).
  Scarto dichiarato 30 cm in pianta; sui palazzi misurati a mano le quote
  tornano entro 20-30 cm (`docs/DATI.md`).
- **Condizioni**: **CC BY 4.0**, nessun limite d'accesso. È scritto sulle
  schede nazionali del Ministero, due dell'Emilia-Romagna e una di tutta Italia:
  [DSM First](https://geodati.gov.it/resource/id/m_amte:299FN3:d3c0c99b-c6a5-4750-f1cb-bbe8b4698f57),
  [DTM](https://geodati.gov.it/resource/id/m_amte:299FN3:eb634e29-bfb0-46ef-cd46-95cbe7be1c76),
  [quadro d'unione](https://geodati.gov.it/resource/id/m_amte:299FN3:f9f310e3-2a7d-4b04-f3f1-f827e8c67339)
  (rilette il 30 dicembre 2026). Quella del DSM Last non si è lasciata
  aprire: è lo stesso rilievo. Le schede non danno una formula per citare; il
  portale da cui si scarica **non scrive nessuna condizione**, e i metadati
  dentro gli zip sono vuoti («non disponibili»): la licenza è quella delle
  schede.
- **Copre il centro? Più di metà.** Le tavolette ci sono tutte, ma il volo
  seguiva il Marecchia: ha dati sul **59% del riquadro della mappa** (55%
  della griglia delle altezze, che ha 200 m di margine). Coperti: fiume e
  parco Marecchia, ponte di Tiberio, piazza Cavour, stazione, quasi tutta
  piazza Tre Martiri. **Non coperti**: l'Arco d'Augusto e tutto ciò che sta a
  sud-est di una linea che passa poco sotto piazza Tre Martiri. (La prima
  stima, 88%, veniva dal terreno ripubblicato dalla Regione: era sbagliata.)
- **Come si è preso**: dal portale <https://sim.mase.gov.it/pst/>, senza
  registrazione, a mano con un browser vero (dalle sessioni cloud la mappa non
  si carica). Scaricato a mano il **30 dicembre 2026**: tavolette
  D44051255-57 e D44061255-57, 72 MB. Nella repo entra solo il prodotto ridotto,
  dentro `data/regione/altezze.json.gz`; per rifarlo:
  `scripts/laser_nazionale.py`.
- **Quanto fidarsi di oggi**: è del 2008, come il modello che sostituisce. Ciò
  che è stato costruito o rifatto dopo (teatro Galli, piazza Malatesta, piazza
  sull'Acqua) non c'è: lì valgono le fonti più recenti.
- **Attenzione**: la Regione ne ripubblica il terreno (`Dtm1x1PST`) con
  scritto che è per i fini istituzionali dell'ente. Quella copia non si usa.

## Più avanti

- **Laser 2023-24, superfici e nuvola di punti** (0,5 m, CC BY 4.0): i tetti e
  gli alberi **di oggi**. La Regione li ha ma non li mette in rete: si
  chiedono all'Archivio cartografico. Resta la richiesta migliore da fare.
- **Terreno e fondali della costa 2012** (celle di 5 m, CC BY 3.0,
  [scheda](https://dati.emilia-romagna.it/dataset/r_emiro_2017-09-01t144819)):
  copre Rimini, ma in un canale largo 35-40 m sono otto celle, e sotto l'acqua
  non si vede niente. Utile solo se la mappa arriva al mare.
- **Uso del suolo 2020** (CC BY 4.0,
  [scheda](https://geoportale.regione.emilia-romagna.it/catalogo/dati-cartografici/pianificazione-e-catasto/uso-del-suolo/layer-14)):
  la macchia più piccola è 0,16 ettari. In centro il DBTR ha 149 aiuole sotto i
  200 m². Serve solo per la campagna attorno.
- **Copernicus**: gli alberi stradali di Urban Atlas partono da macchie di
  500 m² larghe almeno 10 m
  ([guida](https://library.land.copernicus.eu/products/products_Urban_Atlas_Mapping_Guide_V6.3.html));
  copertura arborea e tipo di foglia hanno celle da 10 m
  ([scheda](https://land.copernicus.eu/api/en/products/high-resolution-layer-tree-cover-density)).
  La chioma tipica dei nostri alberi è larga 9 m: un albero è meno di una
  cella. L'uso è libero dicendo la fonte e se si è modificato
  ([condizioni](https://land.copernicus.eu/en/data-policy)).

## Non usare

- **Ortofoto AGEA e CGR 2018** della Regione. Quella AGEA del 2020 è di
  primavera-estate, con le foglie: sarebbe perfetta per gli alberi spogli. Ma
  le schede dicono uso ristretto, dati riservati alla pubblica amministrazione
  (lette 2008 e 2020; le altre AGEA, 2011 e 2023, non le ho aperte e valgono
  come queste finché qualcuno non le legge)
  ([AGEA 2020](https://geoportale.regione.emilia-romagna.it/catalogo/dati-cartografici/cartografia-di-base/immagini/layer-5),
  [CGR 2018](https://geoportale.regione.emilia-romagna.it/catalogo/dati-cartografici/cartografia-di-base/immagini/layer)).
  Anche il volo 1976-78 è a uso ristretto.
- **Il censimento del verde** su app.antheasit.it: chiede credenziali.
- **Le pubblicazioni sul ponte di Tiberio** coi rilievi laser (Università di
  Ferrara, atti UID 2024): il testo non dà misure, e il volume è CC BY-NC-ND,
  che vieta le opere derivate. Le misure da testo si possono citare; i disegni
  no.

### Le webcam

Cercate tutte quelle che inquadrano la zona della mappa. Sono tre servizi, e
nessuno è del Comune.

| Telecamera | Che cosa inquadra | Che cosa dicono le condizioni | Giudizio |
| --- | --- | --- | --- |
| [SkylineWebcams, «Arco di Augusto»](https://www.skylinewebcams.com/webcam/italia/emilia-romagna/rimini/arco-di-augusto.html) (la stessa compare su Windfinder e WorldCam) | l'Arco, dal vivo | [condizioni](https://www.skylinewebcams.com/terms-of-use.html): si guarda per uso strettamente personale; vietato registrare, copiare, fare schermate, estrarre dati | NON USARE |
| Windy (ripubblica webcam d'altri) | non verificato: le sue pagine non si sono lasciate leggere | [condizioni](https://account.windy.com/agreements/webcams-terms-of-use): solo per scopi propri interni, niente redistribuzione, l'immagine è di chi gestisce la telecamera | NON USARE |
| [Baltic Live Cam, «Port of Rimini»](https://balticlivecam.com/cameras/italy/rimini/port-of-rimini) | l'imbocco del porto, fuori dalla mappa | la pagina non pubblica condizioni d'uso: nel dubbio è no | NON USARE |

Le altre (circa trenta nella riviera) sono spiagge. In piazza Cavour, piazza
Tre Martiri, al ponte di Tiberio e alla stazione non ne ho trovate.

**Che cosa darebbe una telecamera fissa**: un solo punto di vista, ma di oggi.
I colori con la luce di oggi, le tende e gli arredi, se un cantiere è finito.
**Che cosa non darebbe**: i lati nascosti, le misure (senza conoscere
l'obiettivo), le altre strade. Per l'Arco vale meno delle foto libere che
abbiamo già. Si è deciso di lasciarla fuori.

## Da chiarire: il modello del 2008 che usiamo già

Il 94% delle altezze del gioco veniva da `DsmAgea2008`; da quando c'è il laser
nazionale, che ha una licenza chiara, il **39%** (la parte a sud-est, Arco
d'Augusto compreso). Nella repo è segnato CC BY 4.0 come gli altri dati della
Regione, ma il servizio non dichiara diritti e **sul geoportale non ho trovato
la sua scheda**; le ortofoto AGEA dello stesso anno sono a uso ristretto. Non
ho prove che sia un problema, né che non lo sia: va chiesto all'Archivio
cartografico.

## I ponti dentro la mappa

Contorni dal DBTR; quota del piano dal modello delle superfici del 2008 più il
terreno (mediana sull'impalcato, tra parentesi dal 10° al 90° percentile);
acqua a −0,1/−0,3 m.

| Ponte | Lungo × largo | Piano sul mare | Che altro si sa |
| --- | --- | --- | --- |
| di Tiberio | 75 × 8,6 m con le spalle | 6,2 m (5,3-6,3) | vedi sotto |
| dei Mille (viale Matteotti) | 44,6 × 17,3 m | 4,5 m (4,3-4,6) | cemento armato, progetto del 1932: 50 m in tutto, finito a graniglia ([Rimini 2.0](https://www.riminiduepuntozero.it/la-nascita-del-ponte-dei-mille/), solo i fatti). Campate e parapetti: non trovati |
| ferroviario | 82,4 × 16,9 m | 6,7 m (6,4-7,0) | scavalca il canale (34 m) e le strade sulle due rive |
| della Resistenza | 44,7 × 14,6 m | 3,1 m (2,9-3,2) | è il più basso: un accordo fra gli enti prevede di rialzarlo ([relazione](https://www.comune.rimini.it/sites/default/files/2021-12/All.A-relazione.pdf.pdf)) |
| passerella ciclabile a est del centro | 109 × 4 m, curva | non leggibile | di legno, larga 3 m secondo OpenStreetMap |
| passerella galleggiante del Borgo | 42 m (OpenStreetMap) | a filo d'acqua | nel DBTR c'è solo l'approdo |

**Ponte di Tiberio, dove il gioco non tornava** (corretto il 30 dicembre, vedi
`docs/DATI.md`):

- **L'ultima arcata è troppo stretta**: nel gioco 7,9 m (misurata con ±0,5); la
  scheda [Art Bonus](https://artbonus.gov.it/ponte-di-tiberio.html) dà la
  minore a 8,30 e la maggiore a 10,70 m. Va portata a 8,3, stringendo le pile.
- **È 2,0 m troppo a monte**: lo diceva l'ortofoto (1,9), lo conferma il DBTR.
  La larghezza invece torna: 8,6 m.
- **I marciapiedi** sono alti 25 cm nel gioco, circa 30 secondo Art Bonus.
- La **lunghezza** di 74 m di Art Bonus è quella con le spalle: il DBTR dà 75.

**Lavori in arrivo**: il Comune ha approvato a dicembre 2026 il progetto delle
nuove banchine fra il ponte dei Mille e quello della Resistenza (a gradoni,
più alte), da finire nel 2027
([notizia](https://www.comune.rimini.it/novita/notizie/la-giunta-approva-il-progetto-esecutivo-del-boulevard-blu-urbano)).
Il tratto che si modella oggi cambierà.

## Le richieste che si fanno a mano

1. **Scaricare il laser nazionale**: fatto il 30 dicembre 2026.
2. **Scrivere all'Archivio cartografico** (archiviocart@regione.emilia-romagna.it):
   le superfici del laser 2023-24 (primo e ultimo impulso, 0,5 m) e se si può
   la nuvola di punti sui fogli del centro; e con che licenza è distribuito il
   modello `DsmAgea2008`.

Al 30 dicembre 2026: il laser è scaricato, la lettera parte, i dati aperti del
Comune si prendono, la webcam dell'Arco resta fuori.

## Come ci si comporta coi servizi

Poche richieste, una alla volta, con una pausa, e un dato per lavoro. Il
30/12 il servizio del DBTR ha chiuso la connessione dopo una trentina di
domande: i contorni erano già arrivati, le domande sulla legenda si sono
fermate lì. Il file `robots.txt` del server della Regione esclude i motori di
ricerca: i flussi non ne percorrono le pagine, interrogano i servizi
pubblicati per i programmi di cartografia.
