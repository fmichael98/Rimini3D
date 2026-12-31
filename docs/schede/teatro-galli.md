## Teatro Galli

AGGIORNATA il 29/12/2026 (prova-opus): la scheda di prima guardava solo il fronte. Qui sotto ci sono i quattro lati, le correzioni a ciò che era scritto e il modello che ora sta nel gioco (`way/223836609`, chiavi `playhouse:*`). La versione vecchia dei numeri del fronte resta valida dove non è corretta.

Il teatro è un edificio solo lungo 84,3 m: davanti il portico con la loggia (32 m, sei colonne su due ordini), poi il corpo del foyer, la sala più larga (35,4 m), il palcoscenico (32 m). Dai tetti bassi esce una navata col colmo a 31,4 m dalla piazza. Sala e palcoscenico sono stati ricostruiti (2014-2018) in un mattone più rosso, sopra i muri antichi del pian terreno.

Quote in metri dal pavimento del portico, 0,9 m sopra la piazza. Profondità dal filo del fronte. «Destra» e «sinistra» di chi guarda il fronte: a destra piazza Malatesta, a sinistra via Poletti.

### Che cosa era sbagliato nella scheda di prima

| Era scritto | È | Come si sa |
| --- | --- | --- |
| Il modello delle superfici della Regione dà la «sala» col colmo a 31,4 m | È il corpo del **foyer** (primi 37 m). Il modello è del **2008**, prima della ricostruzione: dietro vede le rovine, 11-14 m. Per sala e palcoscenico non vale | Griglia `altezze.json.gz`; foto del 2009 (karel291); ortofoto 2023-24 |
| Frontone largo 17,9 m (muro) e 20,2 m (cornice) | 17,1 e 18,1 m | Riletto sulla stessa foto e misurato sull'ortofoto (18,05 m da gronda a gronda) |
| Arcate del portico: luce 3,5 m, chiave 7,3 m | Luce 3,95 m, chiave 7,4 m: le colonne libere davanti ne nascondevano un pezzo | Foto da vicino (Zairon); la descrizione storica dice 4 m |
| Le colonne stanno contro il muro delle arcate | Sono **libere**, circa 1,4 m davanti al muro, sotto e sopra | Foto da vicino |
| Terreno a 5,9 m sul mare | È la media: 4,85 m davanti al portico, 6,6 m sul retro | `terreno.json.gz` |
| Edificio di 87 m, contorno della mappa | 84,3 m; il contorno della mappa è girato di 2,3° e lungo 2 m di troppo dietro | Ortofoto; 85,50 m nella descrizione storica, coi gradini |

### A. Fonti consultate

| Fonte | Autore, anno | Licenza | Uso |
| --- | --- | --- | --- |
| File:Rimini, teatro galli (p. cavour) 01.JPG | Sailko, 2013 | CC BY-SA 3.0 | Fronte, attico, timpano: raddrizzata (scheda precedente) e riletta |
| File:Piazza Malatesta, Rimini, luglio 2022.jpg | Gheeeeeet, 2022 | CC0 | Fianco destro: raddrizzata sul piano del muro; focale dai dati della fotocamera (dieci rette orizzontali e nove verticali ci tornano entro 1,2 px su 1264), punto di ripresa ricavato |
| File:Rimini Piazza Cavour Teatro Amintore Galli Esterno 5.jpg | Zairon, 2022 | CC BY 4.0 | Colonne, portico, porte, lunette, finestroni |
| File:Rimini Piazza Malatesta.jpg | Zairon, 2022 | CC BY 4.0 | Aperture della sala, campate 3-5, di scorcio |
| File:Rimini, Province of Rimini, Italy - panoramio (53).jpg | karel291, 2009 | CC BY 3.0 | Muri antichi rimasti prima della ricostruzione |
| File:Rimini 6.jpg | Aschroet, 2015 | CC0 | Ordini (scheda precedente) |
| Ortofoto 20 cm `verde-cavour`, 2023-24 | Regione Emilia-Romagna | CC BY 4.0 | Posizione, verso, corpi, navata, campate dei due fianchi |
| Descrizione di G. Morandi in L. Petriccione, tesi, Università di Udine | - | testo citato | Lunghezza 85,50; larghezze 32 / 35 / 32; portico 6; colonne 1 x 8,40 e 0,84 x 8,50 |

La descrizione storica dà anche altezze (35,2 m in tutto, attico 2,20, timpano 4,70): non tornano col costruito, sono del progetto. Letta attraverso un riassunto automatico della tesi, non pagina per pagina.

### B. Lato per lato

- **Fronte (piazza Cavour)**: misurato, ±1,5 %. Cinque campate, sei colonne ioniche e sei corinzie di mattoni con basi e capitelli di pietra, cunei di pietra nella trabeazione, portico a crociera aperto anche ai due capi, cinque porte in fondo con lunetta, finestroni, attico, timpano con tre lunette, orologio, lira e due animali alati.
- **Fianco destro (piazza Malatesta)**: misurato ±0,3 m nell'avancorpo e nelle prime due campate della sala. Archi ciechi da 3,8 m su due piani, assi a 5,4 (aperto: capo del portico), 10,95, 16,55, 22,15, 28,95 m; sala a 36,8 e poi ogni 5,55 m. Controllo: `teatro-galli-fianco-controllo.jpg`. Palcoscenico: aperture mai viste, archi ciechi.
- **Fianco sinistro (via Poletti)**: **nessuna foto libera**. Dall'ortofoto si contano le stesse campate, le finestre in alto di avancorpo e sala, quattro finestre in basso (sala, campate 3-5; palcoscenico, campata 1). Misure delle aperture prese dal fianco opposto. Dove non si vede niente: arco cieco.
- **Retro**: **nessuna foto libera**. Muro di mattoni cieco sotto la sua cornice; dall'ortofoto il tetto basso che gira e il timpano della navata. A terra, a 1,3 m dal muro, tre griglie (3,3 · 3,2 · 6,8 m x 1,5), non modellate.

### C. Stime

Navata di sala e palcoscenico: gronda 25,9 e colmo 30,5 (stesso colmo e pendenza dell'avancorpo; lo spostamento del colmo sull'ortofoto torna entro 1 m). Campate del palcoscenico (passo 5,2 m). Spessore del muro degli archi 0,95. Porta centrale alta 4,2. Profondità del fondo del portico 7,85 (6,9 dalla sola foto, 7,85 con i 6 m della descrizione e l'arco di fianco in mezzo). Profili, mensole, sporti. Colori dalle foto. Il fronte è in squadra con l'asse; sull'ortofoto è girato di circa 2°.

### D. Da fotografare

1. Tutto il fianco verso via Poletti. 2. Il retro verso la Rocca. 3. Il fianco del palcoscenico da piazza Malatesta (dopo la quinta campata della sala). 4. Il portico da dentro. 5. Le figure sul timpano.

### E. Camminare

Gradinata lungo tutto il fronte: 5 alzate da 18 cm, pedata 35 cm. Portico: pavimento a +0,9 m dalla piazza, 32 x 6 m, libero tra il muro degli archi (profondità 1,85-2,8) e il fondo (7,85); cinque archi da 3,95 m davanti, uno da 3,8 m a ogni capo (soglia alla quota del pavimento: verso piazza Malatesta oggi c'è una rampa, non modellata; il terreno lì è circa mezzo metro più in basso). La loggia di sopra non è raggiungibile. Oggi nel gioco ferma ancora tutto il contorno: aspetta la capacità di `cammino`.

### F. Interno (per dopo, dalla stessa descrizione)

Primo atrio e sala da ballo 15 x 15 m, alti 9 e 12; sale ottagone 7,20; atrio delle scale 25 x 9, alto 21,35; platea 15,20 di diametro; bocca d'opera 14 x 16,76; palcoscenico 28 x 30, alto 25,50 alla graticcia. Sono misure del teatro dell'Ottocento.

---

## Scheda precedente (solo il fronte)


La facciata sulla piazza è larga 32,2 m e ha cinque campate di 6,16 m tra sei colonne, su due ordini: ionico sotto, corinzio sopra. La gronda sta a 21,65 m dal pavimento del portico, la cima dell'attico a 23,4 m (24,3 m dalla piazza); dietro, arretrato di circa 7 m, il frontone della sala arriva a 31,4 m dalla piazza.

Quote in metri dal pavimento del portico (z = 0), che sta circa 0,9 m sopra la piazza. Ascisse x lungo la facciata, dallo spigolo sud (a sinistra guardando) verso il Podestà.

### A. Fotografie consultate

| File su Wikimedia Commons | Autore, anno | Licenza | Uso |
| --- | --- | --- | --- |
| [Rimini, teatro galli (p. cavour) 01.JPG](https://commons.wikimedia.org/wiki/File:Rimini,_teatro_galli_(p._cavour)_01.JPG) | Sailko, 2013 | CC BY-SA 3.0 | Aperta a piena risoluzione sulla facciata; raddrizzata e misurata |
| [Rimini 6.jpg](https://commons.wikimedia.org/wiki/File:Rimini_6.jpg) | Aschroet, 2015 | CC0 | Aperta a 960 px: ordini, iscrizione, monumento a Paolo V |

Altre fonti: contorno da OpenStreetMap (way 223836609, ODbL); ortofoto a 20 cm e modello delle superfici della Regione Emilia-Romagna (CC BY 4.0); [voce di Wikipedia](https://it.wikipedia.org/wiki/Teatro_Amintore_Galli) per la storia. Nessuna immagine o dato di Google o Apple.

### Come sono state prese le misure

La foto di Sailko (35 mm, dati di ripresa intatti) guarda la facciata quasi di fronte, da 114 m. È stata raddrizzata sul piano del muro e messa in scala con la larghezza della mappa.

- **Focale.** Dagli spigoli della facciata risulta 5457 pixel; dai dati della fotocamera 5327. Differenza 2,4%.
- **Regolarità.** Le sei colonne stanno su un solo interasse entro 0,09 m (passi misurati 6,21 · 6,12 · 6,16 m, più due campate coperte dal monumento).
- **Altezza.** La cima dell'attico misurata sulla foto è a 24,3 m dalla piazza; il modello delle superfici della Regione dà 24,2 m sulla stessa fascia.
- **Frontone.** Il colmo del modello regionale (31,4 m) e la profondità della terrazza letta sull'ortofoto (circa 7 m) danno lo stesso arretramento del frontone: 7,3 ± 0,7 m.

Controllo fallito: la quota della camera ricavata dai punti di fuga (5 m sopra la piazza) non è credibile, mentre le persone e il piede del monumento nella foto la danno tra 0,6 e 1,7 m. La foto è stata probabilmente raddrizzata in parte dall'autore. Larghezze e altezze sul piano del muro non ne risentono; la correzione del frontone usa la quota ricavata dalle persone. La distorsione dell'obiettivo non è stata corretta: la facciata occupa il centro del fotogramma.

Precisione: ±1,5% sul piano del muro, cioè ±0,1 m sugli elementi e ±0,35 m sull'altezza totale. Il frontone arretrato: ±0,4 m.

### B. Dettagli architettonici osservabili

- Facciata neoclassica in mattoni a vista con capitelli, basi e cornici di pietra bianca: due ordini sovrapposti di sei colonne, cinque campate uguali.
- Ordine inferiore ionico: colonne di mattoni su basi di pietra e plinti che affiancano i gradini; tra le colonne, arcate a tutto sesto su piedritti con imposta; in fondo al portico, porte in cornice chiara con lunetta.
- Trabeazione di mattoni con cornice sporgente; sopra, una fascia piena con l'iscrizione AERE CIVIVM INGENIO ALOISII POLETTI ANNO MDCCCLVII in lettere a rilievo.
- Ordine superiore corinzio: colonne di mattoni su una soglia di pietra; tra le colonne, cinque finestroni ad arco a tutto sesto, vetrati a riquadri con lunetta a raggiera.
- Trabeazione superiore con cornice a mensole; gronda sporgente con una fila di coppi; sopra, attico pieno arretrato con copertina di pietra.
- Dietro l'attico una terrazza; poi il corpo della sala, più alto e più stretto, col frontone verso la piazza: tre lunette a raggiera, cornice a mensole, orologio nel timpano, una lira di pietra al vertice e due grifi agli estremi.
- Gradini di pietra per tutta la larghezza.

### C. Misure da rilievi ufficiali e dalla mappa

| Misura | Valore | Fonte |
| --- | --- | --- |
| Larghezza della facciata | 32,23 m | OpenStreetMap |
| Lunghezza dell'edificio | 87,0 m | OpenStreetMap |
| Cima dell'attico, dal suolo | 24,2 m | Modello delle superfici Regione |
| Colmo della sala, dal suolo | 31,4 m (97% delle celle: 30,9 m) | Modello delle superfici Regione |
| Gronde laterali della sala, dal suolo | circa 26,5 m | Modello delle superfici Regione |
| Quota del terreno | 5,9 m s.l.m. | Modello del terreno Regione |

La documentazione scritta consultata non riporta misure della facciata. Dà la storia: progetto di Luigi Poletti, incaricato nel 1840; prima pietra nel 1843, inaugurazione nel 1857; bombardato il 28 dicembre 1943, con facciata e foyer rimasti in piedi; ricostruzione dal 2014, riapertura il 28 ottobre 2018.

### Misure prese sulla foto raddrizzata (±1,5%)

| Elemento | Misura |
| --- | --- |
| Assi delle colonne, x | 0,74 · 6,90 · 13,05 · 19,21 · 25,36 · 31,52 m |
| Interasse | 6,16 m |
| Colonne ioniche | alte 8,05 m con base e capitello; diametro 0,85 m; base tra z 0 e 0,4 m; capitello tra z 7,5 e 8,05 m |
| Arcate del portico | tutto sesto, luce 3,5 m; imposta z 5,5 m, chiave z 7,3 m; piedritti di 0,6 m |
| Trabeazione inferiore | tra z 8,4 e 9,65 m; cornice fino a z 9,95 m |
| Fascia con l'iscrizione | tra z 9,95 e 11,7 m; lettere alte 0,55 m |
| Soglia della loggia | tra z 11,7 e 11,85 m |
| Colonne corinzie | alte 8,4 m con base e capitello; diametro 0,8 m; capitello tra z 19,05 e 20,25 m |
| Finestroni | tutto sesto, luce 3,95 m; soglia z 11,85 m, imposta z 16,7 m, chiave z 18,75 m |
| Trabeazione superiore | tra z 20,25 e 21,35 m; cornice fino a z 21,65 m |
| Gronda | z 21,65 m (22,55 m dalla piazza) |
| Attico | tra z 22,05 e 23,4 m |

### D. Stime

| Elemento | Stima | Su che cosa si regge |
| --- | --- | --- |
| Dislivello tra piazza e portico | 0,9 m, cinque alzate | Gradini davanti al piano del muro; conteggio incerto di un'alzata |
| Sporto della gronda | 0,7 m | Sporgenza letta ai due fianchi |
| Arretramento dell'attico | 0,65 m | Letto al fianco sud |
| Frontone: arretramento | 7,3 ± 0,7 m | Colmo del modello regionale e terrazza sull'ortofoto |
| Frontone: larghezza | muro 17,9 m, cornice 20,2 m | Larghezza apparente per 1,064 |
| Frontone: quote | cornice orizzontale tra z 27,0 e 27,3 m; vertice z 30,5 m; pendenza 17,5° | Quote apparenti corrette per la distanza |
| Lunette del frontone | tre, raggio 1,3 m, interasse 5,2 m, chiave z 25,9 m | Come sopra |
| Orologio | diametro 2,0 m, centro a z 28,5 m | Come sopra |
| Tetto della sala | due falde, colmo perpendicolare alla facciata | Modello regionale |
| Colori al sole | mattone delle colonne e della parete, pietra bianca | Vedi `teatro-galli.json` |

### E. Non ricostruibile con certezza

- La profondità del portico e la parete di fondo: porte, lunette interne, soffitto.
- Se i finestroni della loggia sono a filo del muro o arretrati, e di quanto.
- La campata centrale al piano terra, coperta nella foto dal monumento a Paolo V.
- I fianchi e il corpo della sala oltre la facciata: l'ortofoto di dettaglio copre solo i primi 25 m.
- I profili delle cornici e il disegno dei capitelli.
- La posizione esatta del frontone rispetto all'asse: sulla foto appare spostato di 0,4 m, entro l'incertezza.

### Confronto con il modello nel gioco

| Elemento | Nel gioco oggi | Rilevato |
| --- | --- | --- |
| Volume | Blocco unico per 87 m, con una sola altezza | Avancorpo alto 24,3 m dalla piazza, terrazza, poi la sala col colmo a 31,4 m |
| Facciata | Muro beige con sette file di finestre generiche | Due ordini di sei colonne in mattoni, cinque arcate e cinque finestroni |
| Piano terra | Muro pieno | Portico rialzato di 0,9 m su gradini |
| Coronamento | Gronda generica | Trabeazione, attico e frontone arretrato con orologio |
| Colore | Intonaco beige | Mattone rosso a vista con pietra bianca |

### Dati per il modello

File completo: `teatro-galli.json`.

```json
{"facciata": {"lunghezza": 32.23, "campate": 5, "interasse": 6.155, "primo_asse": 0.74},
 "quote": {"piazza": -0.9, "portico": 0.0, "capitello_ionico": [7.5, 8.05], "imposta_archi": 5.5, "chiave_archi": 7.3,
           "cornice_inferiore": [9.65, 9.95], "iscrizione": [9.95, 11.7], "soglia_loggia": 11.85,
           "capitello_corinzio": [19.05, 20.25], "imposta_finestroni": 16.7, "chiave_finestroni": 18.75,
           "cornice_superiore": [21.35, 21.65], "gronda": 21.65, "attico": [22.05, 23.4]},
 "colonne": {"ioniche": {"altezza": 8.05, "diametro": 0.85}, "corinzie": {"altezza": 8.4, "diametro": 0.8}},
 "arcate": {"luce": 3.5, "raggio": 1.75}, "finestroni": {"luce": 3.95, "raggio": 1.97},
 "stime": {"gradini": 5, "sporto_gronda": 0.7,
           "frontone": {"arretramento": 7.3, "larghezza_muro": 17.9, "larghezza_cornice": 20.2,
                        "cornice": [27.0, 27.3], "vertice": 30.5, "pendenza_gradi": 17.5,
                        "lunette": {"numero": 3, "raggio": 1.28, "interasse": 5.2},
                        "orologio": {"diametro": 2.0, "centro": 28.5}}}}
```
