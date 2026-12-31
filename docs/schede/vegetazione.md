# Vegetazione di Rimini — inventario (agente `verde`, 29 dicembre 2026)

## A. Che cosa sa la mappa (OpenStreetMap, istantanea del 28/12/2026)

| Che cosa | Quanti | Con quali tag |
|---|---|---|
| `natural=tree` (punti) | 159 | `leaf_type` 30 (25 latifoglie, 5 aghifoglie), `leaf_cycle` 7, **`species` 1** (il «Platano dei Malatesta»: *Platanus orientalis*, `height=20`, `circumference=400 cm`, monumento naturale), 1 «Olivo secolare» di nome; nessun `genus`, nessun `diameter_crown` |
| `natural=tree_row` (filari) | 76 (circa 6,5 km) | `leaf_type` su 10 (5 latifoglie, 4 aghifoglie, 1 misto); nient'altro |
| `leisure=park` | 20 (43 ettari: il parco XXV Aprile da solo 28) | nomi |
| `leisure=garden` | 6 (0,44 ha), tra cui il giardino dietro l'Arengo e il «Bosco dei nomi» | |
| `landuse=grass` 65, `forest` 5, `greenfield` 3, `meadow` 2, `natural=grassland` 3, `flowerbed` 5 | 12 ettari | |
| `barrier=hedge` | 21 (640 m; 4 disegnate come aree) | nessuna altezza |

Cioè: posizione di pochi alberi, quasi mai la specie, mai le misure.

## B. Che cosa si può misurare coi rilievi della Regione (già nella repo)

- **Altezza** (`data/regione/altezze.json.gz`, superfici meno terreno, griglia a 1 m). **Attenzione**: il 93,8% dell'area è il
  modello delle superfici del **2008** (celle vere di 2 m, da fotogrammetria, riallineato di 3 m dall'orchestratore);
  solo il 6% a nord-est (verso il mare; nessuno dei quattro centri) è il laser del 2019 a 1 m. Quindi: altezza di un
  albero ± 2 m, posizione ± 2-3 m, e **sono gli alberi del 2008**: uno piantato dopo non c'è, uno abbattuto c'è ancora.
  Tra le case il modello sbava i tetti nelle strade (in piazza Cavour, vuota, dà 2-5 m): accanto e sotto gli edifici
  l'altezza di un albero non si può misurare.
- **Chioma**: dalle celle sopra metà dell'altezza della cima (± 2 m); per i sempreverdi la posizione dalla foto a 20 cm.
- **Sempreverde / spogliante**: l'ortofoto 2023-24 (20 cm) è un volo con poche foglie: i sempreverdi sono chiome verde
  oliva, ruvide, con l'ombra piena; gli spoglianti sono rami e ombre a strisce. Si distinguono bene a 20 cm; a 1 m solo
  i sempreverdi più netti. Trappola trovata: un prato secco visto tra i rami ha lo stesso verde di una chioma (si
  distingue dalla grana).
- **Sulla foto ma non sulla mappa**: quasi tutti. Con le regole di `scripts/alberi_regione.py`: 3.294 cime, di cui
  1.013 tenute come alberi nuovi (460 sempreverdi, 90 spoglianti visti a 20 cm, 463 senza saperlo), più le misure
  per 35 dei 159 punti e 68 dei 76 filari della mappa.
- **Sulla mappa ma non nei rilievi**: 124 punti della mappa non hanno una cima entro 4 m (alberi giovani o piccoli,
  o tra le case): restano con misure stimate.
- **Non si può**: riconoscere la specie; contare i tronchi dei filari in automatico (si può a occhio a 20 cm, non
  ancora fatto); i cortili; gli alberi piantati dopo il 2008 se non sono sempreverdi visibili (aggiunti a mano dove
  li ho visti: 7 alberelli nel prato del parco Cervi).

## C. Fonti scritte sulle specie (testi, citati; nessuna immagine)

- Catalogo del patrimonio culturale della Regione Emilia-Romagna, censimento IBC dei parchi e giardini (comp. Maria
  Elena Tosi, 2014):
  - scheda 197032 «Parco Giovanni Paolo II e altre aree verdi lungo l'Ausa»: al **parco Cervi** un bagolaro di 67 cm
    presso le mura, pini domestici (il maggiore 60 cm), cipressi, tamerici, filari di tigli; al **parco Fabbri**
    carpini bianchi, frassini, robinie, aceri americani, grandi pioppi ibridi; al **parco Callas** bagolari,
    tamerici, robinie, aceri ricci, pini, lecci, betulle, alberi di Giuda
    (https://bbcc.regione.emilia-romagna.it/samira/api/print/card/197032);
  - scheda 197029 (parco Fellini, con le piazze vicine): **piazza Ferrari** lecci, giovani cedri, un filare di kaki,
    un platano, un grande cedro del Libano; **piazza Malatesta** diversi platani annosi (uno in fondo a via Poletti
    col tronco di 136 cm); **piazzale Battisti** (stazione) doppio filare di platani molto vecchi verso viale
    Principe Amedeo, che è alberato a ippocastani (https://bbcc.regione.emilia-romagna.it/samira/api/print/card/197029).
    Attenzione: è del 2014, la piazza della stazione è stata rifatta nel 2019-20.
- Comune di Rimini, turismo: il **parco Marecchia** (XXV Aprile) ha pioppi bianchi e neri e salici bianchi
  (https://riviera.rimini.it/en/nature-and-environment/parks-natural-riserve/marecchia-park); il **«Bosco dei nomi»**
  di piazza Malatesta è di aceri attorno a un platano storico
  (https://riviera.rimini.it/en/itineraries/itineraries-to-walk/alla-scoperta-del-verde-e-dell-arte-di-rimini).
- **Censimento del verde del Comune** (una scheda per albero: specie, tronco, altezza, posizione), app.antheasit.it:
  chiede credenziali (provato anche dall'autore). **Non è una fonte**: non scaricato, non consultato, e non si prova ad
  accedervi. Le specie restano dedotte e dichiarate come stima; nei dati c'è il posto per la specie certa
  (`data/osm/alberi-censimento.json`), se mai arrivasse un elenco con licenza che lo permette.

## D. Che cosa è entrato nel gioco, e con quale certezza

| Dato | Da dove | Certezza |
|---|---|---|
| posizione degli alberi della mappa | OpenStreetMap | quella della mappa |
| posizione degli alberi nuovi | cima del modello delle altezze (spoglianti) o chioma sull'ortofoto (sempreverdi) | ± 2-3 m |
| altezza | modello 2008 (936 alberi nuovi) o laser 2019 (2) | ± 2 m (2008), ± 0,5 m (2019); alberi di allora |
| chioma | idem | ± 2 m |
| sempreverde / spogliante | ortofoto 2023-24 | buona a 20 cm, prudente a 1 m |
| portamento dei sempreverdi | **dedotto** dalla sagoma | cipresso/pino/leccio: da verificare |
| specie al parco Cervi (pini lungo le mura, tigli nei filari) | scheda IBC 2014 + `leaf_type` della mappa | la specie è della fonte; **quale filare** sia di tigli è dedotto |
| tutto il resto | stima dal portamento, col seme dell'albero | stima |

Guardati albero per albero sull'ortofoto a 20 cm tre riquadri di 340 m (Arco d'Augusto, ponte di Tiberio, piazza
Cavour con piazza Malatesta): 39 cime false tolte (parcheggi, strade, piazze rifatte dopo il 2008, tetti), 35 alberi
aggiunti a mano senza altezza (i modelli non li hanno), 11 corretti. Altrove vale la regola prudente (spoglianti solo
nei parchi o lontano dagli edifici). Il Platano dei Malatesta ha la chioma misurata sulla foto: 25 m (± 2).
Attenzione scoperta lavorando: nei dettagli a 20 cm un punto è 0,2 m da nord a sud ma 0,144 m da est a ovest (celle
quadrate in gradi): le immagini sono allargate del 39% in orizzontale. Le misure vanno lette sulle coordinate, non
contando i punti.

## E. Che cosa manca

La stazione (riquadro `verde-stazione` scaricato, non ancora guardato) e il resto della città; i tronchi dei filari
contati; gli aceri del «Bosco dei nomi» (aiuole viste, alberelli non distinguibili uno per uno: non messi); i
sempreverdi nei cortili stretti; il cedro e gli alberi spogli segnalati alla testa del ponte; prati, aiuole e siepi
con la loro altezza (non cominciati: il suolo è dell'agente `strade`).
