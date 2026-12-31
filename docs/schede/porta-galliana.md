# Porta Galliana e il suo incavo — scheda di misure

Agente `galliana`, 31/12/2026. Piano del gioco in metri (est, nord) dall'origine 44,0607998 / 12,5676146. Quote «p» = sopra la
piattaforma di ghiaietto; sul mare = p + 0,75. Strumenti e pose: `(file di lavoro)`.

## A. Fonti
| Sigla | Che cosa | Uso |
| --- | --- | --- |
| M | foto dell'autore `galleria-30dic-2/08` (2200 × 1466) | MISURATA (posa ricavata) |
| O | ortofoto 2023-24 a 20 cm, Regione Emilia-Romagna, CC BY 4.0 (`data/regione/dettagli/porta-galliana`) | MISURATA, scala e posto di tutto |
| L | laser del suolo 2023-24 a 0,5 m, Regione, CC BY 4.0 (`rive.json.gz`): **è di dopo lo scavo** | MISURATO, quote sul mare |
| C1-C9 | nove immagini del sito del Comune | guardate per forme, colori, materiali; dove danno una misura è detto STIMA |
| OSM | way/1105722017 (il muro), node/6698596207 | il nodo è ~28 m fuori posto (sta sul moletto) |

## B. Pose
Compensazione unica (`py/tutto.py`): M, C1, C2, C3, C5, C6, C7, C9 e l'ortofoto. Scarti 1-4 punti immagine. M: macchina in
(-32,2 / 447,7), 0,6 m sopra la piattaforma, guarda 239,7°, focale 34 mm eq. **Controllo**: il fronte raddrizzato da M e quello da C2,
con pose diverse, coincidono entro 1-2 cm.

## C. Il muro con l'arco
| Misura | Valore | Fonte, errore |
| --- | --- | --- |
| verso | il muro corre in azimut 310,2°; la faccia della vasca guarda 40,2° (nord-est) | O + M, ± 1° (OSM: 308,4) |
| centro del fornice, filo nord-est | (-45,1 / 437,6) circa | O, ± 0,15 m |
| lunghezza | 11,0 m | M + O, ± 0,25 |
| luce del fornice | 3,05 m | M, ± 0,05 |
| chiave sotto / sopra la ghiera | 3,80 / 4,18 p (4,0 / 4,4 dai ciottoli) | M, ± 0,05 |
| cima | 5,55-5,80 p ai capi, 5,1 p nella sella (sopra l'arco) | M, ± 0,08 |
| ghiera di arenaria | larga 0,36-0,40, spessa 0,37 | larga M; spessa STIMA (C3, C5, C7) |
| muro alto | spesso circa 0,9 m, poi a SO due corpi bassi | O, ± 0,2 |
| corpi bassi verso SO | profondi 3,4-3,8 m dal filo nord-est, cima ~2,1 p | O + C5, C7: STIMA ± 0,2 |
| buche pontaie | file a 0,92 · 2,22 · 3,55 · 4,94 p, più due a 3,87 ai lati della ghiera; 13-20 cm di lato; la sesta della fila alta è passante | M, ± 0,03 |
| mattoni | corsi di circa 7 cm | M |
| zoccolo a sinistra | intonacato fino al cordolo a 1,70 p | M |
| faccia SO | ciottoli a vista ai due lati (2,6 p -> cima), mattoni solo sopra l'arco fra due lesene con mensole a 3,6 p | C3, C5, C7: STIMA |

## D. L'incavo
| Che cosa | Quota sul mare | Fonte |
| --- | --- | --- |
| via Bastioni | 3,6-3,9 | L ± 0,1 |
| piattaforma di ghiaietto, pedane chiare a SO | 0,75 | L |
| ciottoli | 0,55 | L |
| pelo dell'acqua | circa 0,45 | M (0,3 p sotto): ± 0,05 |
| ponticello, tavole | 0,75 -> 0,85, poi scende ai ciottoli | L, M |
| scala di gradoni | 0,75 -> 3,65: sei rampe da tre alzate di ~16 cm, un pianerottolo ogni ~2,45 m, uno chiaro a 2,2 | quote L; numero delle alzate STIMA (C9) |
| prato a due balze | 1,23 -> 2,3; salto; 2,75 -> 3,6 | L |
| viale del giardino | 0,75 -> 2,35 in 25 m, poi il salto fino a 3,7 | L |

- Piattaforma larga 4,0 m, spigoli (-38,1/442,7) e (-41,2/445,2), bordi in azimut 41-42; fascia di cotto larga 0,75 (O, M, C6).
- Passerella 7,5 × 1,75 m fuori travi, asse in azimut 43; corrimano 0,88 sopra la piattaforma (O, M).
- Vasca di destra: 7,5 m lungo il muro sul porto × 2,9-3,2; cordolo di cemento largo 0,4, cima 0,2 sotto la piattaforma (O, M, C6).
- Rudere destro: filo a v = 4,95 dal muro, largo 3,2 m, cima 1,5-2,3 p, spesso 1,35. Rudere sinistro: largo 1,9 + coda bassa, cima 0,9-1,0 p.
- Muro sul porto, dal basso: ciottoli fino a 0,2 p, fascia di mattoni a spina 0,2-0,45, pietre, mattoni a 0,75, ciottoli fino a 1,95,
  **mensola di conglomerato 2,1-2,6 p**, sopra mattoni e intonaco rosato fino a 3,55 p (M, C6: ± 0,1).

## E. Che cosa non si sa
Fondo della vasca; faccia del muro sul porto verso l'acqua; retro dei ruderi; quanti gradini esatti; specie degli alberi (dalle foto: pino
domestico coi tutori, due cipressi); come finisce in alto il viale (il laser dice un salto di 1,3 m in 1,5 m: scalini).
