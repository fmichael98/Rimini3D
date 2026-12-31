# Viale San Gottardo, dal parco 25 Aprile a viale 23 Settembre 1845

Rilievo dall'alto, 30 dicembre 2026 (agente `sangottardo`). Nessuna fotografia da terra: di queste case non ne ho cercate
su Commons (incarico: niente Commons salvo necessità) e le fonti vietate (Google, Apple, Bing, Mapillary) non sono state aperte.

## A. Fonti

| Fonte | Che cosa ne ho preso | Scarto |
| --- | --- | --- |
| Ortofoto RER 2023-24 a 20 cm, riquadro nuovo `data/regione/dettagli/viale-san-gottardo.jpg` (CC BY 4.0) | tetti e cose sui tetti, muretti, cancelli, aiuole, siepi, alberi, lampioni, segnaletica | a terra ±0,3 m; in alto le cime sono spostate di 0,145 m verso sud-ovest per metro d'altezza (misurato sul 32) e le ho rimesse a piombo: ±0,5 m |
| DBTR regionale (CC BY 4.0) | contorni delle case, linee fra i lotti, filo della carreggiata | ±0,3 m |
| Infrarosso 2023-24, `vegetazione.json.gz` (CC BY 4.0) | che cosa è vivo | 0,5 m; in ombra non dice niente |
| Laser nazionale 2008 a 1 m (CC BY 4.0), **solo letto**: le altezze le porta nel gioco l'agente `laser` | corpi, piani, altezza dei divisori nudi | ±0,3 m; è del 2008 |
| OpenStreetMap (ODbL) | civici, nomi, base del disegno | vedi B |

## B. Che cosa era sbagliato nella mappa

1. **Tutto spostato dello stesso tanto**: gli edifici stanno 0,85 m a est e 0,70 m a sud del DBTR (292 spigoli, scarto 0,2 m).
   Le forme sono giuste, tranne quelle del punto 3. Per non spezzare la città ho portato io i dati nuovi sul disegno della mappa.
2. **La strada correva sul muro di destra.** L'asse di OpenStreetMap sta sul filo delle recinzioni del lato est: la carreggiata
   vera è 4 m più a ovest (3,9 m al parco, 0,6 m in cima al viale, dove i lati cambiano). Larghezza da muro a muro: **8,0-8,2 m**
   dal parco a viale Tredici Aviatori, **7,6-8,3 m** fino a viale Cenci, **7,0-7,5 m** fino a viale 23 Settembre (±0,2).
3. **Contorni oltre mezzo metro** (tolto lo spostamento): 32 (1,5 m a nord), 20 (1,2 m), 1 (1,3 m): corretti col DBTR.
   13 (1,5 m), 11 (0,8), 14-12 (0,8), 7 (0,7), 5 (1,0): qui il tetto sull'ortofoto dà ragione alla mappa, lasciati.
   **10-8-6-4: un contorno solo di 1.137 m²** per cinque edifici, con dentro un passo aperto di 4,7 m: divisi.
4. **Marciapiedi: non ci sono.** Asfalto da recinzione a recinzione, auto parcheggiate contro i muretti. C'erano nel gioco perché
   li metteva da solo. Fanno eccezione il lato di viale Cenci (2,7 m), la palazzina d'angolo del 10 e il fronte del 32.

## C. La strada

| Voce | Che cosa si vede | Quanto è sicuro |
| --- | --- | --- |
| Fondo | asfalto, con rappezzi | misurato (visto) |
| Verso di marcia | doppio senso dal parco a viale Tredici Aviatori (senza uscita verso il parco); poi due sensi unici che si incontrano a viale Cenci | dalla mappa, confermato dagli STOP dipinti |
| STOP | a viale Tredici Aviatori (85 m dal parco, mezza carreggiata) e ai due lati di viale Cenci (173 e 178 m) | misurato ±0,3 m, scritta compresa |
| Strisce | zebra a viale 23 Settembre, 7 fasce, da 281,6 a 284,6 m | misurato |
| Fascia riservata davanti al 27 | zebratura ai due capi e tratteggio, da 49,3 a 62,4 m, larga 1,2 m | misurato; a che cosa serva non si legge |
| Sosta | in linea sui due lati, senza stalli dipinti | visto |
| Lampioni | sul lato est a 34,6 - 62,7 - 125 - 218,5 - 275,4 m; uno su viale Cenci | posto ±0,5 m; altezza e modello non si leggono |
| Lampione a 93 m | non visto: in ombra. L'ho messo perché gli altri stanno ogni 28-31 m | **stima** |
| Quota | da 3,6 m sul mare al parco a 4,3 m a viale Cenci | misurato (terreno 2008) |

## D. Le case, da sud a nord

Altezze del laser 2008 dal suolo: decimo percentile / mediana / novantesimo. **Solo per orientarsi, non scritte nei dati.**

| Civico | Lato | Elemento | Ingombro | Laser | Tetto visto dall'alto | Fronte sul viale |
| --- | --- | --- | --- | --- | --- | --- |
| **32** | est | way/223788413 | 466 m² (la mappa 427) | 15,7 / 16,5 / 19,4; torrino 22,3 | piano, terrazza con parapetto, attico arretrato di 2-3 m con pannelli solari, torrino 3,9 x 5,0 m | marciapiede rialzato di circa 10-20 cm, senza recinzione; balcone verde-vetro all'ultimo piano, largo 9 m |
| palazzo a L | ovest | way/223787575 | mappa (il DBTR è tagliato dal bordo) | 8,8 / 9,1 / 9,4 | piano, lamiera grigia, due file di pannelli su cavalletti | tre pini, muretto |
| 31-29 | ovest | way/223788044 | 158 m² | 7,0 / 7,8 / 8,9 | due falde, colmo lungo il viale, un corpo più alto sul davanti | muretto, due aiuole, passo a nord e a sud |
| 30 | est | way/223788346 | 171 m² | 6,7 / 7,6 / 8,5 | due corpi: una falda a sud, due falde a nord | ringhiera, giardino in ombra |
| 27 | ovest | way/223787857 | 154 m² | 10,0 / 10,1 / 12,4 | piano, bianco, pannelli 3,5 x 5 m | muretto con tre ingressi, siepi sui fianchi |
| 28-26 | est | way/223787452 | 147 m² | 4,1 / 8,1 / 9,1 | padiglione; terrazza a scacchi su un corpo basso | pergola bianca sul passo, ringhiera |
| 23 | ovest | way/223787800 | 212 m² | 12,1 / 13,4 / 14,8 | padiglione, terrazza dentro il tetto, tre abbaini a nord | muretto e siepe bassa |
| 24-22 | est | way/223787902 | 196 m² | 14,8 / 16,0 / 17,4 | padiglione, terrazza dentro il tetto 4,8 x 7,6 m | cortile rosso, ringhiera |
| 19 | ovest | way/223788454 | 166 m² | 7,9 / 9,1 / 10,2 | due falde con un timpano sul viale | giardino fitto, due conifere azzurre |
| 20 | est | way/223787534 | 155 m² + garage | 9,8 / 12,2 / 13,2 | più falde | siepe rossa all'angolo, rampa del garage |
| 13 | ovest | way/223787921 | 172 m² (mappa) | 7,0 / 7,7 / 8,9 | padiglione spezzato, pannelli | aiuola lunga, passo a nord |
| 18 | est | way/223787815 | 213 m² | 8,9 / 9,7 / 10,7 | padiglione | aiuole, passo a nord |
| 11 | ovest | way/223788536 | 142 m² (mappa) | 7,7 / 9,1 / 9,8 | grigio, quasi piano, sei sfiati; terrazza dietro | arbusti fitti |
| 16 | est | way/223787926 | 243 m² | 8,7 / 9,3 / 9,9 | due falde lunghe, colmo di traverso al viale, pannelli | ringhiera, tettoia d'ingresso |
| 9 | ovest | way/223788325 | 204 m² | 10,3 / 12,5 / 13,8 | padiglione | pavimento chiaro, albero spoglio all'angolo |
| 14-12 | est | way/223787834 | 252 m² (mappa) | 14,8 / 15,4 / 17,8 | piano con attico coperto di lamiera 5 x 11,5 m | spiazzo asfaltato aperto all'angolo |
| 7 | ovest | way/223787935 | 289 m² | 6,4 / 7,8 / 8,8 | piano, guaina scura | siepe e alberi che sporgono sul viale |
| 10 | est | way/223787574 | 202 m² | 14,8 / 18,6 / 19,7 | piano, rosso, lucernario 2,9 x 2,6 m | marciapiede ad angolo tondo |
| 8, 8a | est | nuovi | 157 + 124 m² | 4,7 / 6,8 (insieme al 6-4) | lamiera chiara; due falde di coppi | piazzale aperto |
| 6-4 | est | nuovo | 175 m² | fino a 13,5 | padiglione, terrazza sul retro | piazzale aperto |
| 5 | ovest | way/223788249 | 147 m² (mappa) | 8,9 / 9,8 / 10,7 | padiglione, due abbaini | muretto bianco, due cespugli |
| 3a, 1l, 1m | ovest | way/223788521 | 144 m² + corpo basso | 7,7 / 9,2 | piano, cinque file di pannelli | siepe rossa |
| 2 | est | way/223788349 | 127 m² | 4,9 / 5,5 / 6,5 | padiglione | giardino, grande sempreverde che sporge sul viale |
| 1 | ovest | way/223787849 | 170 m² | 10,8 / 12,0 / 13,3 | padiglione | muretto, spiazzo aperto su viale 23 Settembre |
| 46-50 di viale 23 Settembre | est | way/223787880 | 350 m² | 7,2 / 8,8 / 9,9 | più falde e terrazze | non toccato |

## E. Stime (dichiarate anche accanto ai dati)

- Altezza e fattura di quasi tutti i muretti (0,8-1,0 m) e delle ringhiere (1,2 m). Misurata solo quella del 28-26 (1,2 m, dall'ombra).
  Dal laser: muro 31-27 1,2 m, muro 27-23 1,1 m, divisorio 19-13 e 7-5 1,3 m, divisorio 18-16 circa 2 m (nei dati 1,6).
- Che cosa siano i divisori fra i lotti: il DBTR distingue solo quelli in muratura; gli altri sono disegnati come rete su paletti.
- I cancelli: dove c'è un varco nel muretto o un passo che non può avere altro ingresso, nel gioco il passaggio è **aperto**.
  Il battente non si vede dall'alto e non è disegnato.
- Specie degli alberi: dedotte da colore e sagoma. Quanti alberi abbia il boschetto a ovest del capo del viale.
- La posa delle lastre nei cortili; tutto ciò che sta in ombra (cortili a nord del 32, del 30, del 24, del 18, del 16).

## F. Che cosa non si legge, e resta generico

Tutte le **facciate**: finestre, porte, balconi, colori degli intonaci. Le quote dei piani. La forma dei cancelli. La pergola del 28,
la tenda verde del 28, i pannelli su cavalletti del palazzo a L, i cassonetti: visti e **non modellati**.

## G. Il bordo della mappa

La mappa finisce a circa 889 m a ovest dell'origine. **Le case del lato ovest del viale ci sono tutte**, nessuna è tagliata: OpenStreetMap
dà intere quelle che toccano il bordo. Mancano quelle **dietro**: la casa alle spalle del 31 (il laser la vede, a 39 m dall'asse) e,
più a nord, la fila di case oltre la strada parallela: fra una casa e l'altra si vede il vuoto lastricato. Anche il DBTR nella repo si ferma a quella
linea (il palazzo a L vi è tagliato).
