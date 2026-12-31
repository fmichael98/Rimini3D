# Camminabilità: i dati che la mappa esporta

Questa repo costruisce la mappa; chi la percorre (a piedi, in auto, con un
colpo) è un altro programma, che legge ciò che è scritto qui. Questo
documento è il **contratto** di quei dati: che cosa c'è, in che unità, che
cosa garantiamo e che cosa no. La decisione che c'è dietro è nell'ADR 0011
(«ferma solo ciò che è disegnato»).

> **Stato:** i dati sono quelli che oggi scrive `rimini-tools web` in
> `citta.json` e nel blocco binario (ADR 0005). Il formato del pacchetto per
> il gioco è in via di definizione: i **contenuti** e le **garanzie** qui
> sotto sono quelli che conteranno, i nomi dei campi possono cambiare.

## Unità e assi

- Lunghezze in **metri**. Numeri in virgola mobile a 32 bit, little-endian.
- **Pianta**: (est, nord) dall'origine della mappa (`origine`: latitudine e
  longitudine, WGS84). Vicino all'origine un grado di latitudine vale
  110 950 m e uno di longitudine 111 320 · cos(latitudine) m.
- **Mondo** (le mesh): (est, su, **sud**), cioè `(x, quota, −nord)`.
- **Quote**: metri **sul livello del mare**. Dove è scritto «dal suolo» la
  quota si somma a quella del terreno in quel punto.
- I contorni girano in senso **antiorario**; un punto è dentro col criterio
  pari/dispari.

## Che cosa c'è

### 1. Il suolo (`terreno`)

Un reticolo di celle quadrate di lato `lato`, con `colonne` × `righe` quote
ai nodi, riga per riga da sud-ovest (`x`, `y` = angolo sud-ovest; nel blocco
a partire da `da`). Ogni cella è tagliata in due triangoli lungo la diagonale
**da sud-est a nord-ovest**; dentro un triangolo il suolo è un piano. Fuori
dal reticolo il suolo continua com'è al bordo. È la funzione
`Terrain::height_at` del nucleo: chi la rifà uguale ottiene le stesse quote
al millimetro.

Il suolo è una superficie sola e continua anche sull'acqua, alla quota delle
sponde: è il piano dei **ponti**. Dove non c'è ponte, l'acqua è chiusa da
ostacoli (le sponde, vedi sotto).

**Le carreggiate d'asfalto** sono disegnate un cordolo più in basso del
suolo (`KERB`, 12 cm; materia `asphalt`, segnaletica compresa): lì chi usa
questo reticolo ha i piedi 12 cm sopra il disegno. Chi li vuole
sull'asfalto prende la quota dalla mesh, o toglie il cordolo dove la mesh
sotto i piedi è `asphalt`.

**Le rotaie** (materia `iron`) sporgono di 16 cm dal pietrisco e sono larghe
7: non sono né pavimento né ostacolo, si scavalcano. Chi le urta dalle mesh ha
un gradino sotto l'`alzata`. Sono queste due le sole differenze volute fra
suolo e disegno.

**Le banchine** (`terreno.banchine`) sono suolo più basso del reticolo: ognuna è
una fila di triangoli, nove numeri l'uno (`est, nord, quota` di ogni vertice, in
senso antiorario). Dentro un triangolo **il suolo è il suo piano, non il
reticolo**; fra due banchine che si sovrappongono conta la prima. Chi non le
legge cammina a mezz'aria tre metri sopra il canale. Il muro dietro è un
ostacolo che ferma solo da sotto: **dall'alto si cade**. Le passerelle che
galleggiano sono banchine anche loro. È `Terrain::height_at` del nucleo.

### 2. I pavimenti (`pavimenti`)

Tutto ciò su cui si sta che **non** è il suolo: gradini, pianerottoli,
pavimenti dei portici, podi, banchine. Per ognuno:

| Campo | Che cos'è |
|---|---|
| `contorno` | i vertici in pianta, `[est, nord, est, nord, …]`, antiorari, arrotondati al centimetro |
| `quota` | la quota della superficie, sul mare; la superficie è **piana** |
| `sotto` | `null`: pietra piena fino a terra (un gradino, un podio). Un numero: la quota del suo intradosso, sul mare; sotto c'è aria e si passa (un ballatoio, una passerella) |
| `materia` | di che cosa è fatto (vedi «Materie») |

Un **marciapiede dei binari** è una fila di pavimenti uno accanto all'altro,
da bordo a bordo, lunghi fino a 12 m dove è in piano e meno di mezzo metro
dove è in rampa: fra due di fila ci sono al più 3 cm (6 sulle rampe
più ripide). Dalla parte dei binari è alto 0,45-0,8 m: si scende con un salto,
si sale saltando o dalle rampe e dagli attraversamenti a raso, che sono
pavimenti anche loro (15 cm sul pietrisco).

Una **scala** è una fila di pavimenti uno sull'altro: ogni gradino è un
rettangolo che va dalla sua alzata fino in fondo alla rampa, più alto di
un'alzata di quello sotto. In un punto possono sovrapporsi più pavimenti: la
superficie è quella **più alta**.

### 3. Gli ostacoli (`ostacoli`)

`quanti` segmenti verticali, ognuno `numeri` (oggi 10) numeri di fila nel
blocco, a partire da `da`:

| N. | Che cos'è |
|---|---|
| 0–3 | i due capi in pianta: `ax, ay, bx, by` |
| 4–5 | la normale unitaria in pianta, verso il lato da cui ci si può stare |
| 6 | il **piede**: da che quota comincia. `−∞` = da terra (e da sotto terra) |
| 7 | la **cima**: a che quota finisce. `+∞` = non si scavalca a nessuna quota (le sponde dell'acqua) |
| 8 | tre bit: **1** = si può stare da tutti e due i lati (un muro libero, un parapetto); senza, solo dal lato della normale (il contorno di un edificio). **2** = è il fianco di un pavimento: ferma i piedi, non il corpo. **4** = piede e cima sono quote **sul mare**; senza, sono **dal suolo** nel punto in cui ci si trova (ciò che segue il terreno: recinzioni, tronchi) |
| 9 | la materia: il posto nell'elenco `materie` |

Un ostacolo **occupa** le quote tra piede e cima: sotto il piede si passa (un
arco, un architrave, un balcone), sopra la cima anche. Gli ostacoli di un
vano aperto sono quindi tre: i due stipiti da terra e l'architrave col piede
all'altezza del vano.

Un ostacolo a **un lato solo** (senza il bit 1) tiene fuori chi ci arriva
dal lato della normale; chi lo supera di meno di `soccorso` metri (0,3) viene
riportato davanti, oltre non lo riguarda. `soccorso` deve restare più piccolo
del raggio del corpo: più grande, chi passa accanto a un lampione verrebbe
«salvato» dall'altra parte.

Che cosa ferma, e con che forma: di un edificio i muri come sono disegnati
(contorno e cortili; dove c'è un portico, i pilastri, i plinti, le colonne e
le pareti dentro); di una **tettoia** solo i pali, e il tetto dal suo piede in
su; dei muri spessi più di 40 cm le due facce e le testate, degli altri e
delle ringhiere la linea di mezzo; dei ponti i parapetti alla loro faccia; di
fontane e statue ogni vasca, tamburo, zoccolo e fusto alla sua altezza; di un
albero il tronco. **Le foglie basse non fermano nessuno**:
siepi, cespugli e aiuole fino a 1,15 m si attraversano, e negli ostacoli non ci
sono; i più alti cedono 22 cm e poi fermano (l'ostacolo sta dentro le foglie,
materia `foliage`: sopra non ci si sale, non c'è niente che regga). Ciò che scende o sale lungo il percorso (un muro, il
parapetto di una scala) è tagliato in pezzi corti, ognuno con la sua cima. La
cima di un edificio è la sua **gronda**: sopra non c'è più muro, e sul tetto si
cammina. I tetti non stanno fra i pavimenti (non sono piani): ciò che regge
lassù sono **i triangoli disegnati**, quelli rivolti in su, più di due metri
sopra il suolo. **Lo stesso vale per tutto ciò su cui si può salire**: muri,
muretti, panchine, paletti, a qualunque altezza sopra un gradino (31 cm). Non
reggono foglie, acqua, vetri e segni per terra. Chi usa il pacchetto prende le mesh della città come cose che
reggono i piedi; l'anteprima fa lo stesso (`web/app.js`: `tetti`).

### 4. Le materie (`materie`, e `materia` di ogni mesh)

L'elenco dei nomi (`plaster`, `brick`, `stone`, `marble`, `terracotta`,
`glass`, `wood`, `iron`, `bronze`, `paving`, `asphalt`, `gravel`, `earth`,
`water`, `foliage`): come cede ognuna e se ferma un corpo è in
`docs/MATERIALI.md`. Ogni ostacolo, ogni pavimento e ogni mesh dice la sua.
Le chiome degli alberi sono a parte, nella voce `alberi` (modelli ripetuti:
ADR 0014): materia `foliage`, non fermano niente. Dell'albero ferma il tronco.
Un ostacolo di `water` è una sponda: ferma chi cammina, non un colpo.

### 5. Le misure di chi cammina (`passo`)

Sono le misure con cui i dati sono stati **pensati e controllati**; un altro
programma può usarne di sue, ma le garanzie valgono per queste:

| Campo | Valore | Che cos'è |
|---|---|---|
| `raggio` | 0,32 m | raggio del corpo |
| `corpo` | 1,80 m | altezza del corpo: ciò che comincia più in alto si passa sotto |
| `alzata` | 0,30 m | il gradino più alto che si sale senza saltare |
| `punta` | 0,15 m | quanto il centro del corpo si avvicina al fianco di un pavimento troppo alto |
| `occhi` | 1,68 m | altezza degli occhi sui piedi |

Le regole, in due righe (per esteso nell'ADR 0011 e in
`crates/domain/src/floor.rs`): si sta sulla superficie **più alta** sotto i
piedi non più alta di un'`alzata` sopra di essi (suolo o pavimento); un
ostacolo ferma un corpo coi piedi a quota *p* se
`p + alzata < cima` e `piede < p + corpo`.

### 6. Dove si può stare (`liberi`)

Una mappa a celle di 2 m, un bit per cella (riga per riga da sud-ovest): se
al centro della cella un corpo può stare in piedi. Serve a posare qualcuno in
un punto qualunque; non sostituisce ostacoli e pavimenti.

## Che cosa garantiamo

Sul mondo generato gira un controllo automatico
(`rimini_worldgen::audit`, comando `rimini-tools cammino`, test sui borghi di
prova e sui dati veri) che confronta questi dati coi triangoli disegnati:

1. **Niente barriere invisibili**: lungo ogni ostacolo che un corpo può
   raggiungere c'è geometria disegnata, all'altezza del petto e della testa
   (o per tutta l'altezza, se l'ostacolo è basso), entro 45 cm in pianta.
2. **Niente muri attraversabili**: dove c'è una superficie verticale
   disegnata all'altezza di una persona (almeno 3 dm²), un corpo non può
   starci dentro.
3. **Ogni pavimento è disegnato**: alla sua quota (± 3 cm) c'è una
   superficie rivolta in su.
4. **I piedi sono sul disegno**: dove si può stare, la superficie disegnata
   più alta sotto i piedi è alla quota dei piedi (± 3 cm), salvo il cordolo
   delle carreggiate e le rotaie (vedi «Il suolo»), contati a parte.
5. **Determinismo**: la stessa mappa dà gli stessi dati, bit per bit.

Il controllo **campiona**: con `--close` un punto ogni metro lungo gli
ostacoli, ogni triangolo di muro (in mezzo e ogni metro verso i suoi
spigoli), un punto ogni metro e mezzo per il suolo; senza, un punto ogni 4 m,
un triangolo su 7, un punto ogni 6 m. Dice dove dati e disegno non coincidono,
non dimostra che coincidano ovunque. Non guarda se un gradino è troppo alto:
quello lo provano i test che camminano nei portici, sulle scale e sul ponte
(`crates/osm/tests/rimini.rs`). Le discordanze note sulla città vera sono in
fondo.

## Che cosa non garantiamo (ancora)

- **Le porte sono chiuse**: porte e portoni disegnati sono muri, e ci si
  ferma al battente (nello sguancio di quelle rientrate si entra). Negli
  edifici non si entra, tranne nella vecchia Pescheria (aperta su tutti i
  lati, `floor/loggia.rs`) e sotto i portici misurati (gli archi di
  Garampi e dell'Arengo, le colonne del Teatro) e nei passaggi che la mappa
  disegna (`tunnel=building_passage`). Gli archi del Podestà hanno grate di
  ferro: fermano.
- **Niente interni** e niente secondo livello nel suolo (sottopassi,
  sovrappassi). L'unico pavimento con l'aria sotto è la rampa dell'Arengo
  sopra il suo arco. I balconi e la loggia del Teatro non hanno pavimento.
- **Le scale della mappa** (`highway=steps`) hanno i loro gradini, disegnati e
  saliti dagli stessi pavimenti, dove il terreno sale o contro il muro di una banchina (23
  su 47); le altre (i sottopassi della stazione) si percorrono in piano, sul
  terreno. Una, di metallo, è scritta a mano coi suoi venti gradini.
- **Gli ostacoli sono in pianta**: segmenti dritti con un piede e una cima
  uguali per tutta la lunghezza. Un arco è aperto fino all'imposta (da lì in
  su è muro), non lungo la sua curva.
- **Cose piccole**: tronchi e lampioni sono prismi di 6-8 lati, le panchine e
  i pilastri sciolti il loro rettangolo; le chiome non fermano.

## Come si dichiara ciò che manca

In `docs/DATI.md`, paragrafo «Camminare: scale, pavimenti, aperture»: scale
e pavimenti si scrivono in `data/osm/correzioni.json` (`scale`, `pavimenti`)
e vengono disegnati ed esportati da soli; un nuovo modo di entrare in un
edificio si dichiara nel nucleo (`floor::access_of`).

## Discordanze note

Misurate il 30 dicembre 2026 su Rimini intera, con `rimini-tools cammino
--file data/osm/centro-storico.osm.json.gz --close --every`. «Punti» sono
sguardi del controllo, non oggetti: un muro lungo ne vale tanti.

| Che cosa | All'inizio (ostacoli dal contorno) | Ora |
|---|---|---|
| barriere invisibili | 3.273 punti su 183.360 | **0** su 196.499 |
| muri attraversabili | 4.525 su 1.254.606 | **0** su 1.333.365 |
| pavimenti senza superficie | (nessun pavimento) | **0** su 1.255 |
| piedi fuori dal disegno, cordolo a parte | 303 su 1.232.167 | **116** su 1.232.437 |

Chiuse il 30 dicembre, senza toccare le soglie del controllo:

- **Porte rientrate** (erano 6 punti invisibili: cinque nel fianco del
  Teatro Galli verso piazza Malatesta, uno alla porta della torre
  dell'Arengo in cima alla scala). Ci si fermava al filo del muro e il
  battente era mezzo metro più dentro. Ora lo sguancio è spazio vero: negli
  archi ciechi del teatro si entra per 36 cm e alle porte per altri 12, fino
  al battente; nel vano della torre si sta sulla soglia e ci si ferma al
  buio, 80 cm dentro. Vale per ogni vano `door@` di un palazzo e per ogni
  teatro misurato.
- **Gronda all'altezza della testa** (erano 10 punti attraversabili, tutti di
  `way/223788459`, un edificio alto due metri): era un difetto del disegno.
  Un tetto così basso non sporge di mezzo metro davanti alla faccia di chi
  passa: sotto i 2,4 m la gronda sporge di 15 cm. Riguarda tre edifici di
  Rimini.

**Sera del 30 dicembre: 0 / 0 / 0 / 0.** Gli ultimi 116 punti, sull'ultimo
metro della mappa, non erano nella città ma nel controllo. A ogni triangolo si
concede lo 0,01% del suo lato, per non perdere un punto sulla giuntura fra
due; il prato attorno alla città è un triangolo di 6 km, e lo 0,01% faceva
60 cm dentro la mappa: il controllo contava un prato che lì non c'è. Guardati i
triangoli in sette di quei punti: il terreno disegnato è alla quota dei piedi
entro un centesimo di millimetro. Ora un triangolo che prende un punto solo
grazie a quella tolleranza vale come orlo (sull'orlo di un gradino si è sul
gradino e accanto), e non copre ciò che sta sicuramente sotto il punto. Le
soglie sono le stesse; la prova è in `worldgen/src/audit.rs`.
