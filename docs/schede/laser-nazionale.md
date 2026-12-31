# Laser nazionale a 1 m (PST-A, Ministero dell'Ambiente): che cosa dice di Rimini

Agente `laser`, 30/12/2026. Dato scaricato dall'autore lo stesso giorno (tavolette D44051255-57 e D44061255-57, voli
13/2 - 10/6/2008, contratto 140), CC BY 4.0. Nella repo: `scripts/laser_nazionale.py`, ADR 0019, `docs/DATI.md`
«Il laser nazionale». Copertura: 59% del riquadro della mappa.

## 1. Quanto fidarsi

- Posizione: sta 25 cm a est e 1,0 m a nord del disegno di OpenStreetMap (il DBTR dice lo stesso della mappa).
- Suolo: contro il laser della Regione 2023-24, mediana 4 cm, metà delle celle entro 10 cm.
- Palazzi e torri misurati a mano: tabella in `docs/DATI.md`. Tornano entro 0,1-0,4 m la torre dell'Orologio, il
  parapetto e il colmo del Podestà, la gronda di Garampi, il ponte di Tiberio, la stazione.

## 2. Case con la gronda scritta a mano, contro il laser

Laser: quota mediana fra 0,4 e 1,6 m dentro il fronte, dal suolo che il gioco dà alla casa. Su un tetto a falde lì si
è già saliti di circa 0,4 m, quindi +0,4 vuol dire «torna»; su una terrazza col parapetto il laser vede il piano, non
il parapetto: −1 può voler dire «torna». 42 case su 56 sono coperte; scarto mediano +0,1 m.

| elemento | casa | a mano | laser | scarto | tetto |
|---|---|---|---|---|---|
| `way/223829843` | 1 | 16.92 | 13.19 | -3.73 | flat |
| `way/223829518` | 1 | 100.40 | 96.92 | -3.48 | flat |
| `relation/2970669` | 1 | 13.05 | 9.76 | -3.29 | hipped |
| `relation/2970620` | 4 | 14.10 | 16.94 | +2.84 | flat |
| `nuovo/tre-martiri-casa-a-destra-della-torre` | 2 | 14.30 | 12.10 | -2.20 | flat |
| `relation/2970620` | 1 | 15.40 | 13.42 | -1.98 | flat |
| `nuovo/casa-bianca-delle-inferriate` | 1 | 8.00 | 6.11 | -1.89 | gabled |
| `way/223830757` | 1 | 17.36 | 15.52 | -1.84 | flat |
| `way/223827942` | 6 | 5.60 | 7.22 | +1.62 | gabled |
| `relation/2970669` | 5 | 11.40 | 12.99 | +1.59 | hipped |
| `way/223827942` | 4 | 4.05 | 5.42 | +1.37 | gabled |
| `way/223828420` | 2 | 2.60 | 3.91 | +1.31 | gabled |
| `way/223827942` | 5 | 4.00 | 5.26 | +1.26 | gabled |
| `nuovo/paolotti-ottagono` | 1 | 20.00 | 21.21 | +1.21 | pyramidal |
| `way/223827942` | 3 | 5.70 | 6.90 | +1.20 | gabled |
| `relation/2970649` | 1 | 18.40 | 17.20 | -1.20 | flat |
| `way/223835864` | 1 | 26.30 | 25.32 | -0.98 | flat |
| `way/223829083` | 1 | 7.30 | 8.18 | +0.88 | gabled |
| `way/223828228` | 1 | 8.30 | 9.14 | +0.84 | gabled |
| `way/223827942` | 2 | 8.60 | 9.43 | +0.83 | hipped |
| `relation/2970663` | 1 | 17.00 | 17.75 | +0.75 | hipped |
| `relation/2970670` | 3 | 11.20 | 11.90 | +0.70 | hipped |
| `way/223828624` | 1 | 5.30 | 4.67 | -0.63 | hipped |
| `relation/2970670` | 6 | 15.00 | 15.62 | +0.62 | hipped |
| `relation/2970670` | 1 | 13.20 | 13.81 | +0.61 | hipped |
| `relation/2970670` | 4 | 12.00 | 12.57 | +0.57 | hipped |
| `relation/2970620` | 2 | 14.35 | 13.82 | -0.53 | flat |
| `relation/2970670` | 5 | 10.60 | 10.10 | -0.50 | hipped |
| `way/223828420` | 4 | 2.60 | 3.04 | +0.44 | gabled |
| `relation/2970669` | 4 | 13.20 | 12.80 | -0.40 | flat |
| `way/223828420` | 3 | 2.60 | 2.26 | -0.34 | gabled |
| `way/223827942` | 1 | 11.30 | 11.05 | -0.25 | hipped |
| `way/223828420` | 1 | 6.50 | 6.71 | +0.21 | hipped |
| `relation/2970669` | 3 | 13.20 | 13.01 | -0.19 | flat |
| `relation/2970670` | 2 | 13.90 | 14.07 | +0.17 | hipped |
| `relation/2970652` | 2 | 16.60 | 16.50 | -0.10 | hipped |
| `relation/2970661` | 25 | 7.90 | 7.96 | +0.06 | gabled |
| `nuovo/paolotti-avancorpo` | 1 | 6.30 | 6.35 | +0.05 | flat |
| `relation/2970669` | 2 | 14.50 | 14.53 | +0.03 | flat |
| `relation/2970652` | 1 | 13.70 | 13.68 | -0.02 | hipped |

Le due mezze logge della torre dell'Orologio sono escluse (il laser lì vede la torre). La torre e la casa alla sua
destra stanno su un suolo che cambia di mezzo metro: leggere con prudenza.

## 3. Che cosa il laser smentisce (NON corretto)

| | a mano | laser | da dove veniva la misura a mano |
|---|---|---|---|
| Torre dell'Arengo, cima | 30,0 (± 2, stima) | 35,6 | scala presa dai merli vicini |
| Paolotti, cima della lanterna | 30,8 (± 0,5) | 33,5; croce 34,1 | due foto raddrizzate |
| Garampi, colmo | 24,3 (stima) | 22,7 | modello a 2 m, che stava 1,3 m troppo alto |
| Arengo, colmo | 23,75 (stima) | 22,6 | modello a 2 m |
| Arengo, cima dei merli dalla piazza | 23,4 (± 0,4) | 22,4-22,5 | foto, controllata sul modello a 2 m |
| Teatro Galli, attico dalla piazza | 24,3 (± 0,35) | 23,1 (il piano dietro 22-22,9) | foto, controllata sul modello a 2 m |
| Teatro Galli, colmo dell'avancorpo | 31,4 | 29,6 (la lira 31,8) | modello a 2 m |
| Grattacielo, tetto | 100,4 | 98,2 (volumi in cima 101) | foto |
| Lanterna, ottagono: gronda | 20,0 | 21,2-22 | foto |

La piazza davanti al teatro nel laser è a 4,8 m sul mare; il gioco appoggia il teatro a 5,8 (la media dei suoi lati):
la facciata finisce così più di due metri sopra il vero.

## 4. Campanili (nuovi)

Sant'Agostino 46,2 m (cuspide da 36,5), Servi 43,3 (cornicione a 38), Tempio Malatestiano 39,6 (cuspide da 35,5; la
mappa lo disegna 7,5 m fuori posto e il gioco lo faceva di 21). Lato 5,4-6,3 m. Di nessuno si legge la cella, né il
materiale: da fotografare. San Nicolò (26,4) tornava già.

## 5. Alberi

Vedi `docs/DATI.md`, «Gli alberi». 1.613 misurati nel 2008 (1.331 nuovi), 16 sotto una chioma comune, 112 a mano
lasciati stare, 154 più giovani del rilievo, 120 tolti. Non si leggono: specie, tronco, imposta dei rami, alberelli.

## 6. Cortili e corpi bassi

31 cortili di almeno 20 m² che la mappa non disegna: aperti nel gioco 4 prima, 16 adesso. 22 corpi bassi fra case alte
il doppio: giusti 2 prima, 15 adesso. I mancanti sono quasi tutti in isolati descritti casa per casa.

## 7. Suolo

Il terreno della Regione 2023-24 (0,5 m, salvato a 2) è più nuovo e più fine del DTM del 2008: il laser nazionale serve
da riscontro, non da fonte. Il reticolo del gioco (10 m) sbaglia di più di 30 cm sul 15% della terra lontana
dall'acqua, di più di 50 sul 7%. Lo stesso passo senza ammorbidire e senza riempire le buche: 6,6% e 2,9%. A 6 m: 3,4%
e 1,4%. A 5 m: 2,7% e 1,0%, con quattro volte i nodi. Proposta: togliere la passata che ammorbidisce, tenere piene
solo le buche di garage e sottopassi, poi vedere se serve il passo di 5 m. Posti peggiori in `docs/DATI.md`.

Suolo cambiato dal 2008 (Regione 2023-24 meno laser 2008): piazza Francesca da Rimini −0,95 m (1.650 m²), attorno a
Castel Sismondo −1,3 (630 m²), parcheggio P2 della stazione −1,1 (1.075 m²), parco Maria Callas +1,4 (1.000 m²),
via Giordano Bruno +1,4 (630 m²), parco Marecchia +0,7 in tre macchie (4.000 m²).

## 8. Per `acque` (nessuna quota lungo l'acqua è stata toccata)

- Entro 35 m dall'acqua il suolo del gioco sta sopra il laser del 2008 di 0,18 m (mediana); sul 20% delle celle di più
  di 1 m, fino a 3-4 m: è la banchina bassa.
- Muro `way/1105722017` (via Bastioni Settentrionali, sul porto canale): ciglio a 4,3 m sul mare (± 0,3), piede fuori a
  0,4, terra dentro a 3,6: muro di 3,9 m, parapetto di 0,7. Nel gioco è ancora un muro di cinta da 7,5 m coi merli.
- Ponte di Tiberio: piano a 6,0 m sul mare in mezzo (gioco 6,1), parapetti a 6,3-6,6.

## 9. Mura

| tratto | ciglio sul mare | visto da fuori | nel gioco |
|---|---|---|---|
| `way/32574063` piazzetta Sferisterio - via D'Azeglio | 5,2 → 9,1 | 1 → 4,7 m | 2,1 m sul suolo del gioco |
| `way/32574064` piazza Francesca da Rimini | 8,6 | 4,0 m | 2,7 |
| `way/1104951395` anfiteatro | 6,4 | 3,4 m | 2,3 |
| `way/1104951404` via Settimia | 5,4 | 2,3 m | 2,1 |
| `way/1104951402` via Bastioni Settentrionali (solo i capi) | 5,0 | 1,6 m | 1,3 |

Prima erano tutti a 7,5 m coi merli. Senza misura restano: `way/1104951401` (case e chiome addossate),
`way/372560971` (mura attorno al castello), `way/1104951396`, `way/1575289274`, e le quattro a sud-est.

## 10. Che cosa a 1 m non si legge

Camini e antenne; parapetti e merli sottili; cornicioni, portici, tutto ciò che sta sotto; case più strette di 4 m;
abbaini. E niente che sia stato costruito dopo giugno 2008.

## 11. Viale San Gottardo 32 e la cabina

Il 32: terrazza 15,8 m, attico 19,1, torrino 22,3 (prima 19,7 / 19,7 / 25,6: l'attico non si staccava). La cabina
all'angolo con viale Cenci: il laser vede solo chiome (5-7 m, anche nell'ultimo ritorno); 2,8 m è una STIMA.
