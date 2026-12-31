# Chiesa di Santa Maria dei Servi (corso d'Augusto, piazzetta dei Servi) — scheda per il modello

Elemento della mappa: `way/223828303` (`building=church`). Nel gioco oggi: un volume solo, tetto a due
falde, ora in mattoni (`correzioni.json`). Facciata a due ordini, frontone e campanile **non modellati**.

## Che cos'è e come è messa

- Navata unica **parallela al Corso** (lato monte), lunga circa 47 m: l'abside poligonale è a sud-est
  (metri 366–379 dell'asse del Corso da piazza Tre Martiri), la **facciata guarda a nord-ovest**, sulla
  piazzetta dei Servi (metro 410): camminando verso il ponte si costeggia il fianco, la facciata si vede
  voltandosi dalla piazzetta o arrivando dal ponte.
- Storia (Wikipedia it, «Chiesa di Santa Maria dei Servi (Rimini)»): chiesa del 1317, rifatta nel
  1774–77 da Gaetano Stegani; **facciata del 1894** di Giuseppe Urbani.

## Misurato

| Che cosa | Valore | Da dove |
| --- | --- | --- |
| Larghezza della facciata (contorno) | **14,2 m** | mappa: lato (-241,4; 189,1)–(-230,5; 198,2) del piano |
| Direzione in cui guarda la facciata | **310°** da nord | mappa |
| Lunghezza del corpo (facciata–abside) | circa 47 m | mappa + ortofoto 20 cm (`dettagli/corso-servi-tiberio.jpg`) |
| Distanza del fianco dall'asse del Corso | 6–7 m | mappa |
| Colmo della navata | **24–25 m** sul suolo | rilievo della Regione (celle di 2 m, modello 2008) |
| Zona del presbiterio (tiburio con lanternino) | 27–29 m | rilievo della Regione |
| Percentili sull'impronta | p50 23,7 · p90 26,5 · p97 28,2 m | `edifici.json.gz` |
| Campanile: posizione | lat 44.062156, lon 12.564956 (piano -212,7; 150,5), a sud dell'abside | ortofoto 20 cm; sta sulla retta di mira della panoramica |

## Stimato sulla panoramica di Terragio67 (CC BY-SA 4.0)

`File:Rimini - Ponte di Tiberio e centro storico - 2024-09-28 20-34-19 001.jpg`, ripresa dalla riva del
borgo. Punto di ripresa ricostruito da estremi e arcate del ponte, facciata e campanile (proiezione
cilindrica, scarto medio 7 punti su 1527 di larghezza): circa (-390; 354) del piano, a 223 m dalla
facciata e 270 m dal campanile. Orizzonte dalla linea d'acqua e dai riflessi. **Incertezza: ±1,5 m sulle
quote assolute, ±10% sulle larghezze.** La foto non è raddrizzata sul piano della facciata: si vede solo
la parte alta, sopra i tetti.

| Che cosa | Stima |
| --- | --- |
| Vertice del frontone | **22–23 m** sulla strada (il rilievo della Regione dà 24–26 m in testa alla navata: tra i due restano 2–3 m non spiegati) |
| Ordine superiore: larghezza tra i fili esterni delle lesene | **10,8 m** (più stretto del piano terra, che è 14,2 m: sui due risalti laterali dell'ordine inferiore stanno due obelischi bianchi) |
| Frontone triangolare: freccia | 2,5 m |
| Trabeazione dell'ordine superiore (fasce bianche) | 1,2 m; capitelli sotto, 1,0 m |
| Pinnacoli ai lati del frontone (dado in mattoni + vaso bianco) | 2,7 m sopra la cornice |
| Croce in ferro sul vertice (con il vaso che la regge) | cima a +4,8 m dal vertice |
| Serliana dell'ordine superiore: arco centrale | luce circa 2,4 m |
| Campanile: lato del fusto | **4,3 m** |
| Campanile: cella campanaria (un arco per lato, luce 1,8 m) | da 26 a 32 m sulla strada |
| Campanile: tamburo con tre finestrelle ad arco per lato | da 32 a 35 m, largo 3,7 m |
| Campanile: cupolino di piombo | da 35 a **39 m**; banderuola fino a 44 m |

## Visto, non misurato (fotografie di Goletta, Szeder László, Dickelbers: vedi crediti)

- **Facciata**: mattone rosso vivo a vista, giunti sottili. Zoccolo di pietra bianca modanato (arriva
  poco sopra il tetto di un'utilitaria: circa 1,8–2 m, stima). **Ordine inferiore**: lesene di mattoni
  su due piani di risalto (binate al centro, singole ai capi), capitelli corinzi bianchi, trabeazione
  bianca aggettante che gira sui risalti. **Portale** al centro: due colonne libere di pietra chiara su
  plinti, capitelli corinzi, frontone **curvo** (ad arco ribassato) con dentelli e lapide nel timpano;
  battenti di legno scuro a formelle. **Ordine superiore**: lesene corinzie, serliana bianca al centro
  con timpanetto curvo, trabeazione e **frontone triangolare** con cornici bianche.
- **Fianco sul Corso**: mattone più antico e chiaro (giallo-rosato), lesene piatte, una fascia
  decorativa di mattoni a dentelli a circa 2 m da terra; in alto il cleristorio con finestre termali.
- **Abside**: poligonale, tetto a spicchi con lanternino bianco (ortofoto).

## Che cosa serve per modellarla

1. Una fotografia frontale della facciata da raddrizzare (quelle libere sono tutte dal basso, a pochi
   metri: buone per i dettagli, non per le quote). Meglio se scattata dall'autore dalla piazzetta.
2. Nel lettore: una chiesa con facciata propria (due ordini, frontone, portale) e un campanile a pianta
   quadrata staccato dall'impronta: oggi la mappa non lo disegna.
