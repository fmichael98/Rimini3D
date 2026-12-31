# Tetti dal rilievo della Regione: studio

Agente `tetti`, 29/12/2026. Fonte: Regione Emilia-Romagna, servizi cartografici (CC BY 4.0), già nella repo:
`data/regione/altezze.json.gz` (altezza sul suolo, griglia di 1 m), `ortofoto.jpg` (1 m), `dettagli/*.jpg` (20 cm).
Nessuna fotografia nuova, nessuno scarico da questa sessione.

## A. Che dato c'è davvero

| Rilievo | Celle | Dove | Parte dell'area |
|---|---|---|---|
| laser della costa 2019 (`DSMCosta_Lidar2019`) | 1 m | oltre la ferrovia, verso mare | 6,0% |
| modello delle superfici AGEA 2008 (`DsmAgea2008`), fotogrammetrico | 2 m, portato a 1 m per interpolazione | tutto il centro storico | 93,8% |

Il modello del 2008 è la città vista attraverso un vetro smerigliato. Misurato su tutti i muri della mappa
(altezza mediana contro distanza dal contorno): col laser il muro sale in 1 m; col 2008 sale da 2,3 m (5 m fuori)
a 12,6 m (6 m dentro), cioè ogni quota è sparsa attorno su una campana larga circa 2 m.

**Il laser fine non è scaricabile.** Il rilievo RER 2023-24 ha il DSM primo impulso a 0,5 m e la nuvola LAS
(scheda del geoportale «Quadro di unione RER2023-24 - Prodotti LiDAR», CC BY 4.0, fogli di 1×1 km, voli dal
23/3/2023 al 15/4/2024), ma in rete la Regione pubblica solo ortofoto e terreno (DTM). Verificato chiedendo al
servizio l'elenco dei suoi servizi d'immagine col flusso `Dettagli Regione` (una richiesta): 120 servizi, di
superfici solo `DsmAgea2008` e `DSMCosta_Lidar2019` (vuoto su piazza Cavour). La scheda dice «Download: No
download»: li dà l'Archivio cartografico su richiesta. Fogli da chiedere
(RDN2008/UTM 32N, spigolo sud-ovest in km): E785 N4884, E786 N4884, E785 N4885, E786 N4885, più E784 N4884 e
E784 N4885 (che il taglio cada sui chilometri interi è un'ipotesi: l'Archivio lo sa dalle coordinate).

## B. Metodo (`scripts/tetti_dal_laser.py`)

Per ogni contorno (edificio della mappa, e ogni corpo in cui il gioco lo divide: 5.902 contorni), sulle celle
lontane dai muri (1 m col laser; 4 m col 2008) si adattano ai minimi quadrati robusti quattro forme: `piano`,
`falda`, `due_falde` (colmo parallelo a uno dei due assi del contorno, in 21 posizioni attraverso il tetto),
`padiglione` (quota = gronda + pendenza × distanza dal muro). Si tiene la più semplice entro il 10% dalla
migliore. Lo scarto è lo scarto quadratico medio dell'85% migliore delle celle (camini, abbaini e altane fuori).
`misurato` solo se: la forma spiega le quote (scarto ≤ 0,35 m), le spiega meglio di una terrazza (di 1,35 volte
almeno), il tetto è abbastanza largo, non ci sono chiome sopra (verde nell'ortofoto su più del 30%).

## C. Precisione, misurata

Prova: i 56 edifici tutti dentro il laser a 1 m, sfocati come sfoca il 2008 (campana di 2 m, una quota ogni 2 m)
a scale diverse, e riletti. «Larghezza» è il doppio della distanza massima dai muri.

| Larghezza del tetto (m) | Forma giusta | Pendenza letta / vera (quartili) | Cima letta − vera (m) |
|---|---|---|---|
| sotto 11 | non si legge (troppe poche celle) | | |
| 11–14 | 3 su 5 | 1,16–1,19 | −0,5 … −0,1 |
| 14–17 | 4 su 12 | 0,62–1,33 | −0,3 … +0,1 |
| 17–20 | 9 su 11 | 0,85–1,16 | −0,1 … 0,0 |
| 20–26 | 11 su 13 | 0,94–1,33 | −0,1 … +0,3 |
| 26–36 | 15 su 16 | 1,00–1,21 | 0,0 … +0,2 |
| oltre 36 | 12 su 13 | 1,02–1,15 | 0,0 … +0,1 |

L'asse del colmo, quando la forma è a due falde in entrambe le letture, è giusto sempre (29 su 29). Da qui la
soglia: col 2008 si crede solo a tetti larghi almeno 17 m. Col laser a 1 m (stima dalla dispersione degli
scarti, non da un confronto con un rilievo migliore): pendenza ± 10%, cima ± 0,2 m.

Un limite che la prova non vede: il 2008 è fotogrammetrico e ha errori suoi (isolati spostati di 1 m,
ombre) oltre alla sfocatura. Per questo ogni tetto «misurato» in centro è stato guardato in fotografia (sotto).

## D. Risultato

41 tetti misurati su 5.902 contorni: 30 col laser (verso mare e stazione), 11 col 2008 (due di questi sono
vasche a livello del suolo, che l'importazione scarta e conta). Per forma: 18 a due falde, 10 a padiglione, 10
piani, 3 a falda unica. Gli altri: 5.579 troppo stretti per il loro rilievo; 128 in cui una pendenza non si
distingue da un tetto piano; 119 in cui nessuna forma spiega le quote (tetti di più pezzi sotto un contorno
solo: è il limite del metodo, non del dato, e col laser fine si supera adattando più piani); 19 dalle quote
sparse; 12 dalla pendenza troppo lieve per crederci col 2008; 3 sotto gli alberi; 1 falda unica col 2008.

## E. Verifica a occhio

Sull'ortofoto a 20 cm (`data/regione/dettagli/`), edifici noti:

| Edificio | Che cosa mostra la foto | Che cosa dice lo script | Esito |
|---|---|---|---|
| Palazzo Valloni (`way/223836900`) | un colmo lungo l'asse del palazzo, lucernari sulle due falde | due falde, colmo a 56°, pendenza 0,26, cima 15,9 m, scarto 0,22 | **misurato, giusto** |
| Palazzo Garampi (`way/321725452`) | padiglione | «non si distingue da un tetto piano» (largo 18 m, scarto 0,65) | non misurato; resta il padiglione della correzione |
| Palazzo dell'Arengo (`way/223827843`) | due falde dietro i merli, colmo lungo il palazzo | troppo stretto (16,8 m). A soglie larghe dava due falde a 53°, pendenza 0,35: coerente, ma sotto la soglia di affidabilità | non misurato; resta la correzione |
| Palazzo del Podestà (`way/1540035100`) | due falde, colmo lungo il palazzo | troppo stretto (16,8 m); a soglie larghe due falde a 53°, 0,44 | non misurato |
| Teatro Galli (`way/223836609`) | più corpi: torre scenica, sala, foyer, ognuno col suo tetto | nessuna forma (scarto piano 7,5 m: non è un corpo solo) | non misurato: va diviso in corpi a mano |
| Antica Pescheria (`way/223830514`) | un tetto lungo e stretto | troppo stretta (7,6 m) | non misurato |
| Santa Croce nuova (`way/1548348907`), `way/223827815`, `way/223827942` | isolati di più case con tetti diversi | con le prime soglie uscivano «due falde»: **sbagliato**; scartati stringendo i criteri (scarto ≤ 0,35, pendenza ≥ 0,18) | non misurati |

Sull'ortofoto a 1 m, i 12 tetti misurati col 2008 (`tetti-dal-laser-controllo.jpg`, prima dell'ultima
correzione): giusti il Tempio Malatestiano (colmo lungo la navata, 143°), la grande copertura di
`relation/2970617`, Valloni, quattro terrazze grigie (`way/223827371`, complesso Alberti `way/223827633`);
plausibili ma non verificabili a 1 m il capannone chiaro `way/223832571` (due falde lievi, 0,20) e l'edificio
dal tetto grigio scuro `way/223828415`; **sbagliati due**, e tolti: un corpo di `relation/2970669` letto come
falda unica (era un isolato: ora col 2008 una falda unica non si crede mai, perché un salto fra due corpi
sfocato è una rampa) e `way/223827661` letto piano mentre la foto mostra coppi a strisce (uno shed: ora un
tetto letto piano dove la foto vede coppi non si posa).

I 29 col laser a 1 m non li ho guardati uno per uno in fotografia a 20 cm (lì non ci sono riquadri di
dettaglio): ho guardato il rilievo ombreggiato di 30 di quella zona e le catture prima/dopo.

## F. Che cosa non si può ricostruire con questi dati

- I tetti delle case del centro (larghe 5–12 m): servono celle di 0,5 m.
- Più falde sotto un contorno solo, abbaini, altane, torrette: il metodo adatta una forma per contorno.
- Sporti di gronda, cornicioni, portici: un modello delle superfici vede solo la cima; servirebbe la nuvola.
- Ciò che è cambiato dopo il volo (2008 in centro, 2019 verso mare).
