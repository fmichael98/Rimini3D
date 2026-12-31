## Castel Sismondo (Rocca Malatestiana) e piazza Malatesta

La rocca di Sigismondo Pandolfo Malatesta com'è oggi: tre torri con la scarpa e la loggia sotto un tetto basso, la torretta del portale coi beccatelli, l'avancorpo strappato, il palazzo, la corte, la corte grande con le sue mura, il fossato. Sulla mappa (OpenStreetMap `way/223826361`) era un blocco solo. Ora sono ventisette opere, ognuna con le sue misure (`castle:*` in `data/osm/correzioni.json`, spiegate in `docs/DATI.md`, «Castelli misurati»).

Tutte le quote sono **metri sul mare**. Davanti alla porta il suolo sta a 7,6.

### A. Fonti

| Fonte | Licenza | Uso |
| --- | --- | --- |
| Pianta «Castel Sismondo Rimini plan.jpg», RiminiCity, Wikimedia Commons | CC BY-SA 3.0 | pianta delle opere, con le scarpe disegnate |
| Sette fotografie di Zairon, 30/4/2022, Wikimedia Commons («Rimini Castel Sismondo Esterno …»: Lato Ovest 1-3, Lato Sud-Ovest, Cortile Interno 1-2, Lato Est 01) | CC BY 4.0 | mura e fossato, palazzo, corpo sud-ovest, corte |
| Fotografie dell'autore, dei suoi familiari e amici: galleria del 30/12, n. 18 e n. 8; seconda galleria, n. 13 e n. 15 | non nella repo | fronte, porta, vasca, muretti, vasi, colori; retro del teatro Galli |
| Due immagini mandate dall'autore il 31/12 («dal sito del comune»): castello di lato, retro del teatro di sera | solo guardate | passerella, vasca percorribile, luci nel gradone, metà destra del palazzo di mattoni: ciò che viene da qui è STIMA |
| Laser nazionale (Ministero dell'Ambiente) | CC BY 4.0 | tetti, terrazza, mura: copre il castello intero |
| Laser della Regione a 0,5 m (`rive.json.gz`) | CC BY 4.0 | gradino fra giardino e piazza, fondo della vasca, rampa della passerella |
| Ortofoto della Regione a 20 cm (`data/regione/dettagli/castel-sismondo.jpg`) | CC BY 4.0 | prati, vialetti, vasca, passerella, vasi, alberi, tetti |
| OpenStreetMap | ODbL | contorni di partenza |

### B. Come sono state prese le misure

- **Pianta**: quella pubblicata, appoggiata sull'ortofoto con sette spigoli a terra (scarto medio 0,8 m); poi corretta fino a 0,4 m insieme alle macchine di tre fotografie della piazza, risolte tutte insieme. Scarto finale 1,5 pixel.
- **Quote del fronte**: dalle stesse tre fotografie, contro il laser. Fra le due fonti 10-20 cm.
- **Lato ovest e sud-ovest**: una fotografia per volta, col laser per i tetti: ± 0,3-0,5 m.
- **Retro del teatro**: una fotografia presa quasi in asse. Scala dai 32 m del corpo: 26,1 pixel al metro.

### C. Misurato

| Elemento | Misura | Scarto |
| --- | --- | --- |
| Cordone, su tutte le opere del fronte | 14,0 | ± 0,1 |
| Torre sud-est: cima del muro, gronda, colmo; scarpa | 19,5; 21,0; 22,75; 0,29 m per metro | ± 0,15; ± 0,02 |
| Torre di mezzo: cima, dado nuovo, gronda, colmo; scarpa | 24,0; 25,25; 26,95; 28,75; 0,38 | ± 0,2 |
| Torre nord: cima, gronda, colmo; scarpa | 21,3; 22,8; 24,1; 0,24 | ± 0,2 |
| Torretta della porta: larghezza; cima; punta dei merli | 6,37 m; 19,45; 20,42 | ± 0,1 |
| Portale: luce, chiave dell'arco | 2,15 m; 10,72 | ± 0,1 |
| Beccatelli della porta | sette archetti, passo 0,97 m | contati |
| Terrazza dell'avancorpo: pavimento; parapetto | 17,6; 18,35-18,8 | ± 0,2 |
| Galleria a vetri sulla terrazza: pilastri, gronda | ogni 3,0 m; 20,25 | ± 0,2 |
| Mastio: gronda, colmo | 26,6; 28,75-29 | ± 0,3 |
| Palazzo: gronda, colmo | 21,1-22,0; 25,1-25,3 | ± 0,3 |
| Mura della corte grande: cima; fondo del fossato | 12,85-13,4; 3-4 | ± 0,3 |
| Corpo sud-ovest: gronda, colmo; torre mozza | 17,4; 19,2; 17,2-17,55 | ± 0,5 |
| Gradino di pietra rosa fra giardino e piazza | 45-50 cm (7,42-7,45 sopra, 6,90-7,00 sotto) | ± 0,05 |
| Passerella | rampa da 7,40 a 7,00, lunga 12 m e larga 5 | ± 0,3 in pianta |
| Palazzo lungo di mattoni a sud della piazza | gronda a 17,75 m da terra, cinque piani, assi di finestre ogni 4,55 m | ± 0,2 fino a 33 m dallo spigolo est |
| Teatro, retro: tre lunette; portone; finestrelle | raggio 1,47 m a 15,98 dal pavimento del portico; 2,95 m di luce; 24 vere e 16 intonacate | ± 0,2 |

Colori: letti sulle fotografie 8 e 18 **in rapporto alla lapide bianca** nella stessa ombra, e controllati allo stesso modo nelle catture. Suolo: rapporto fra le superfici nell'ortofoto, appoggiato al vialetto della foto 15.

### D. Stimato

- profondità di finestre, porte, nicchie e cornici; sporto dei rilievi e dei beccatelli (0,42 m);
- finestre del palazzo e del corpo sud-ovest: contate, posto ± 0,5 m;
- merli del muro della corte, altezza della biglietteria (tetto dal laser, muri a occhio);
- punti dove il castello è attaccato alle case verso via Circonvallazione;
- acqua della vasca profonda 5 cm; bordo sotto l'acqua largo 55 cm;
- altezza dei muretti di mattoni (1,1 m e 0,75), dei vasi e del secondo gradone (0,4);
- quanta erba c'è nei giunti: la quantità è contata a occhio, il posto di ogni ciuffo è sorteggiato;
- il selciato della corte è a file di pezzetti color mattone: la posa vera è a spina di pesce.

### Decisioni prese qui, e perché

- **Nella vasca si cammina.** Le due immagini del 31/12 mostrano gente con l'acqua alla caviglia. Fondo a 6,92, acqua a 6,97. Dalla piazza si entra in piano; verso il giardino c'è il gradino di 45-50 cm, che si sale saltando, o dalla passerella.
- **La passerella è di doghe**, messe di traverso. Nella foto 18 i «mattoni» sul bordo sono le teste delle doghe bagnate: sulla foto 8 (asciutta) e sull'immagine di lato si vedono i giunti lunghi da un bordo all'altro. Di mattoni sono solo i due muretti ai suoi lati.
- **Luci**: quattro fessure nel gradone di pietra rosa, dalla parte del giardino, una ogni 2,1-2,4 m; altre quattro stimate sugli altri due gradoni. Colore bianco caldo. I dodici fari al piede delle mura sono del lavoro sulle luci: due stavano dentro le scarpe vere e li ho portati fuori di un metro e mezzo.
- **Alberi**: tolti 21 che venivano dal rilievo del 2008 e sull'ortofoto 2023-24 non ci sono (fossato, corte, prati); aggiunto quello alto accanto alla vasca.
- **Melograno in vaso e prato davanti alla vasca** (immagine del Comune, di lato): NON messi. L'ortofoto 2023-24 e le fotografie dell'autore lì mostrano lastre.

### E. Non si sa, o manca

- **Interni**: non fatti (museo). Si passa dal portale alla corte e alla corte grande, e si esce sul ponticello verso il viale, come dal vero.
- Lato sud-est, fra la torre e le case: nessuna fotografia; lì i muri sono lisci.
- Il cavallo e lo scudo del rilievo sopra la porta, e le scritte: lastre lisce con una gobba appena accennata.
- Striscioni, cartelli, cestini, pali neri a tre gambe, rastrelliere: visti, non messi.
- Pluviali della corte; statua sull'altalena.
- **Gronda del corpo di scena del teatro**: dal retro viene un metro più bassa (20,7) di quella presa dal fronte (21,65). L'edificio ne ha una sola: è rimasta quella del fronte.
- Il riflesso del castello nell'acqua: la pagina riflette solo il cielo.

### F. Da correggere su OpenStreetMap

- `way/1190007302`: un prato solo al posto di tredici; mancano i due riquadri di ciottoli.
- I vialetti `way/1190007300`-`1190007313` hanno `surface=asphalt`: è un conglomerato di ghiaino.
- La vasca sud (`way/1104962084`) finisce contro la passerella, e quella nord (`way/1104962085`) lascia fuori una striscia.
- `way/712284355` (piazza dei Sogni) comprende le due vasche.
- Castello: un blocco solo; qui sopra c'è la pianta per disegnarne le parti.

### Quanto pesa

Misurato sul ritaglio attorno alla piazza, coi miei dati e senza: +31.000 triangoli, +0,6 MB di geometria in viaggio. Più 1,4 MB di tre texture nuove (due di mattoni, una d'acqua): in tutto 2 MB, mezzo più del previsto.
