# Corso d'Augusto, tratto sud: i fronti uno per uno

Fronte per fronte, ciò che le fotografie libere dicono del corso d'Augusto fra piazza Tre Martiri e l'Arco. Stazioni in metri lungo l'asse del corso, da 0 (centro di piazza Tre Martiri, est 74 / nord -172) a 331 (Arco d'Augusto); mare = nord-est (a sinistra andando verso l'Arco), monte = sud-ovest. I colori sono letti sulle fotografie: stime. Le stazioni dei confini fra le case vengono dai tetti dell'ortofoto regionale e sono giuste a 2-3 m.

correzioni.json parla di un elemento intero della mappa, e qui un elemento è un isolato: questi dati aspettano che il lettore sappia leggere un fronte (da-a lungo una via). Gli stessi dati, per un programma, sono in `corso-sud-fronti.json`.

Piante con le stazioni sopra l'ortofoto: `(file di lavoro)` e `pianta-stazioni-sud.jpg` (in alto il lato mare).

## Lato mare

| Stazione | Elemento | Civici | Che cosa si vede | Dati per il fronte | Fonte | Certezza |
|---|---|---|---|---|---|---|
| 9–27 | `relation/2970652` | piazza 48 | casa gialla neoclassica: piano terreno aperto su colonne bianche (architravato), due piani sopra con lesene e cornici bianche, cornicione | `building:levels=3`, `building:colour=#e6cf6a`, `building:material=plaster` | Sailko, «Rimini, piazza tre martiri, 01.JPG», CC BY-SA 3.0 | sicura |
| 27–44 | `way/999871239` | — | santuario di Sant'Antonio: vedi scheda corso-sud-santuario-paolotti | — | vedi scheda | scritto in correzioni.json |
| 32–36 | `way/223827883` | — | tempietto di Sant'Antonio | — | voce già presente | già presente |
| 44–59 | `relation/2970652 o relation/2970649` | — | dietro il tempietto, arretrato: corpo di mattoni bruni a tre piani con cantonali intonacati, una finestra a lunetta, tetto di coppi | `building:levels=3`, `building:material=brick` | karel291, «Sant'Antonio di Padova, Rimini…», CC BY 3.0; Szeder László, «IT-RN-Rimini049.jpg», CC BY-SA 4.0 | elemento incerto: non usata |
| 59–75 | `relation/2970649` | piazza 53, corso 89-87 | casa del dopoguerra a cinque piani più attico arretrato: riquadri di mattoni bruni fra fasce e lesene d'intonaco beige, balconi con ringhiera, botteghe e tende a terra | `building:levels=6`, `building:material=brick`, `building:colour=#b98f6e` | Sailko, «Rimini, piazza tre martiri, 01.JPG», CC BY-SA 3.0 | sicura (fronte sulla piazza) |
| 75–99 | `relation/2970649` | corso 85-79 | case a balconi viste di scorcio; portico sulla mappa (way/1463667749) | — | Sailko 01 | insufficiente |
| 99–147 | `relation/2970597` | corso 71-59 | grande magazzino col portico (way/1463669271); dall'alto: grande tetto piano grigio e, lungo il corso, una fila di tetti di coppi | — | ortofoto della Regione (dettagli/tre-martiri.jpg, dettagli/corso-sud.jpg) | nessuna fotografia libera del fronte |
| 148–195 | `way/223837145` | corso 57-35 | schiera di case; portico sulla mappa nel primo tratto (way/1463686971) | — | — | nessuna fotografia libera |
| 195–203 | `way/223837145` | corso 33-31 | casa intonacata gialla con persiane scure, tre piani almeno | `building:colour=#e3cf7a`, `building:material=plaster` | Zairon, «Rimini Corso d'Augusto 1.jpg», CC BY 4.0 | media (civico dedotto dalla posizione) |
| 203–210 | `way/223837145` | corso 29 | casa rossa: a sinistra intonaco rosso, a destra mattoni rossi a vista, quattro piani; a terra pilastri rivestiti di pietra chiara | `building:levels=4`, `building:colour=#a8323a`, `building:material=brick` | Zairon, «Rimini Corso d'Augusto 1.jpg», CC BY 4.0 (la tabaccheria è il nodo della mappa al civico 29) | sicura |
| 210–247 | `way/223832819` | corso 27-13 | casa del dopoguerra a balconi sporgenti con ringhiera, intonaco avorio, quattro o cinque piani; a terra pilastri alti rivestiti di travertino; tetti piani dall'alto | `building:levels=5`, `building:colour=#e6dfcc`, `building:material=plaster`, `roof:shape=flat` | Zairon, «Rimini Corso d'Augusto 1.jpg» e «2.jpg», CC BY 4.0; ortofoto della Regione | sicura (piani: stima) |
| 251–298 | `relation/2970624` | corso 7-3 | edificio a portico architravato: vedi scheda corso-sud-poste-e-portici-dell-arco | `building:levels=4`, `building:colour=#cdb9a5`, `building:material=plaster` | vedi scheda | sicura |

## Lato monte

| Stazione | Elemento | Civici | Che cosa si vede | Dati per il fronte | Fonte | Certezza |
|---|---|---|---|---|---|---|
| 5–24 | `relation/2970669` | piazza 11-8 | all'angolo di via Garibaldi; dall'alto un grande tetto di coppi a padiglione | — | Sailko 02, Paperoastro 4 | attribuzione incerta: non usata |
| 24–44 | `relation/2970669` | piazza 5-4 | casa a tre piani, intonaco chiaro, persiane grigioverdi, balconcini; a terra portico ad archi su colonne (due archi visti); davanti l'edicola verde | `building:levels=3`, `building:colour=#d9d4c4`, `building:material=plaster` | Sailko, «Rimini, piazza tre martiri, 01.JPG», CC BY-SA 3.0; Paperoastro, «Rimini Piazza 3 Martiri 4.jpg», CC BY-SA 4.0 | media |
| 33.5–37.4 | `way/1597654330` | piazza 3a | edicola di metallo verde scuro col tetto a padiglione | — | Sailko 01, Paperoastro 4 | scritto in correzioni.json |
| 44–58 | `relation/2970669` | piazza 3-2 | casa a tre piani più bassa, intonaco crema | `building:levels=3`, `building:colour=#ddd2b6`, `building:material=plaster` | Sailko, «Rimini, piazza tre martiri, 01.JPG», CC BY-SA 3.0 | media |
| 58–93 | `relation/2970669` | corso 78a-70 | — | — | — | nessuna fotografia utile |
| 94–153 | `relation/2970656` | corso 68-44 | al 62 palazzo Buonadrata (sede di una fondazione): la facciata fu rifatta dopo il terremoto del 1786 (riminiturismo.it); nessuna descrizione né fotografia libera della facciata | — | riminiturismo.it; nodo della mappa «Palazzo Buonadrata» al civico 62 | nessuna fotografia libera |
| 153–195 | `way/223826985` | corso 42-24 | schiera di case | — | — | nessuna fotografia libera |
| 195–209 | `way/223826985` | corso 22-20 | due case a tre piani, intonaco bianco e grigio chiaro, persiane alte grigioverdi, davanzali di pietra su mensole | `building:levels=3`, `building:colour=#e3e0d8`, `building:material=plaster` | Zairon, «Rimini Corso d'Augusto 1.jpg», CC BY 4.0 | media (civici dedotti dalla posizione) |
| 209–212 | `way/223826985` | corso 18 | casa bassa a due piani, intonaco ocra chiaro con zoccolo bianco, tetto di coppi | `building:levels=2`, `building:colour=#d8c08a`, `building:material=plaster` | Szeder László, «IT-RN-Rimini034.jpg», CC BY-SA 4.0 (a destra del palazzo) | media |
| 215–240 | `relation/2970607` | corso 16-12 | palazzo di mattoni: vedi scheda corso-sud-palazzo-civico-12 | — | vedi scheda | scritto in correzioni.json |
| 251–298 | `way/223827931` | corso 8 | Palazzo delle Poste: vedi scheda | — | vedi scheda | scritto in correzioni.json |

## Che cosa serve al lettore

1. **Dati per fronte**: un file accanto a `correzioni.json` (per esempio `data/osm/fronti.json`) con, per ogni via, tratti `da`–`a` (due punti in latitudine e longitudine sul filo delle case) e le stesse parole di OpenStreetMap (`building:levels`, `building:colour`, `building:material`). Chi costruisce le facciate divide il muro lungo quei confini invece che a caso e dà a ogni casa i suoi piani e il suo colore.
2. **Portico architravato** su un fronte (vedi scheda `corso-sud-poste-e-portici-dell-arco`).
3. **Un edificio solo senza nome**: oggi un fronte lungo più di 15 m di un edificio senza nome e senza uso pubblico diventa una schiera di case colorate a caso, anche se gli si scrive un colore.
