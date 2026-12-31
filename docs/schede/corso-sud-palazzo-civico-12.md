# Palazzo ai civici 12-16 del corso d'Augusto (angolo via Castracane)

Elemento della mappa: `relation/2970607` (isolato intero: il palazzo attorno al suo cortile, più un'ala bassa verso ovest).
Lato monte del corso, fra vicolo Cima e via Castracane; di fronte al Palazzo delle Poste c'è via Castracane.
Il nome del palazzo **non è documentato** nelle fonti consultate (al 14 la mappa segna un consolato): non è stato scritto.

## Fonti

- Fotografia: `File:IT-RN-Rimini034.jpg` («Rimini - Corso d'Augusto 12»), Szeder László, CC BY-SA 4.0, Wikimedia Commons
  (2272×1704; lavorata su una copia a 1265×949).
- Pianta: OpenStreetMap (ODbL): fronte sul corso da (203,9 ; −343,2) a (219,3 ; −362,5), **24,7 m**; fianco su via
  Castracane 43,0 m; cortile 17,7 × 11,5 m.
- Altezze dall'alto: Regione Emilia-Romagna (`data/regione/edifici.json.gz`): sull'isolato p50 16,4 m, p90 18,7 m,
  p97 19,2 m. Tetto a padiglione attorno al cortile: ortofoto `data/regione/dettagli/corso-sud.jpg`.

## Metodo e controlli

1. Segmenti rettilinei della fotografia (LSD), tre punti di fuga: verticali, orizzontali della facciata sul corso,
   orizzontali del fianco su via Castracane.
2. Focale dalle tre coppie di punti di fuga (punto principale al centro): 969, 959 e 975 px: tre stime indipendenti
   entro il 2 %. La distorsione dell'obiettivo non è stata corretta.
3. Raddrizzamento del piano della facciata sul corso; scala dalla lunghezza della mappa (24,7 m fra i due spigoli):
   53,8 px/m sulla vista raddrizzata.
4. Controllo: la gronda letta (≈15,8 m) e un tetto di 3 m danno un colmo a ≈18,8 m; il rilievo dice 18,7 (p90) e 19,2 (p97).
5. Disegno di controllo delle misure sopra la facciata raddrizzata: `(file di lavoro)`.

Incertezza: ±0,1 m sulle quote, ±3 % sulle distanze lungo la facciata (la metà lontana dalla camera è meno sicura:
gli interassi vi risultano il 4 % più larghi).

## Misure verificate (dal suolo allo spigolo di via Castracane, in metri)

| Elemento | Da | A | Larghezza |
|---|---|---|---|
| Finestre del piano terreno (con inferriata) | 1,6 | 3,6 | ≈1,25 |
| Finestre del mezzanino (quadrate, cornice di pietra) | 4,9 | 5,9 | ≈0,95 |
| Marcapiano di pietra | 7,35 | 7,5 | tutta la facciata |
| Finestre del piano nobile (davanzale sul marcapiano) | 7,6 | 9,5 | 1,15 |
| Cimasa sopra le finestre del piano nobile | 9,9 | 10,4 | ≈2,2 |
| Finestre del secondo piano (cornice di pietra, davanzale sporgente) | 12,1 | 13,45 | 1,15 |
| Fregio di mattoni a riquadri sotto il cornicione | 14,3 | 14,9 | tutta la facciata |

- **Assi delle finestre**: 7, a 3,05 – 6,05 – 9,0 – 12,7 – 16,1 – 19,2 – 22,3 m dallo spigolo di via Castracane.
  Interasse 3,0–3,1 m; le due campate ai lati del portale 3,4–3,7 m.
- **Piani**: 4 (terreno, mezzanino, nobile, secondo).
- **Fianco su via Castracane**: stesse quote; 5 assi nel corpo principale fra i due cantonali (contati, non misurati).

## Stime (dichiarate)

- **Gronda** ≈15,8 m: il cornicione sporge e nella vista raddrizzata arriva a 16,5 m; tolto lo sporto (≈0,8 m visto dal
  basso) resta 15,6–16,0.
- **Altezza del tetto** 3 m (colmo del rilievo meno gronda).
- **Portale**: cornice bugnata di pietra larga ≈5,4 m, vano ≈2,0 m, sull'asse centrale; sopra, balcone con ringhiera di
  ferro: piano a ≈6,8 m, corrimano a ≈8,0 m (il balcone sporge: quote meno sicure). La finestra sopra il portale ha un
  timpano.
- **Cantonali**: bugne di pietra alternate, larghe ≈1,4 e ≈0,9 m, dal suolo al fregio; sotto il marcapiano lo spigolo
  è un pilastro di pietra continuo largo ≈1,8 m con un tondo scolpito a ≈7 m.
- **Colori** letti sulla fotografia (cielo coperto, quindi scuri): mattone `#9d8173`, pietra `#b2adac`.

## Che cosa è già nel gioco e che cosa manca

Scritto in `correzioni.json`: edificio storico (un palazzo solo, non una schiera), mattoni, 4 piani, tetto a padiglione
alto 3 m. Il lettore non sa ancora disegnare: il mezzanino più basso degli altri piani, il portale bugnato col balcone,
i cantonali, il fregio; le quote qui sopra bastano per farlo (una facciata «a file di finestre» come quella di palazzo
Garampi, senza portico: `front:windows = 1.6-3.6x1.25; 4.9-5.9x0.95; 7.6-9.5x1.15; 12.1-13.45x1.15`, 7 assi,
marcapiano 7.35-7.5, cornice 14.9).

## Aggiornamento del 29/12 (agente zona-arco)

Il palazzo è ora una **casa dentro l'isolato** (`case` sotto `relation/2970607`): fronte sul corso con i **sette assi**
misurati, portone sull'asse di mezzo, niente botteghe, quattro piani, gronda a 15,8 m, profondo 40 m (il massimo; il
fianco è di 43 m) attorno al cortile, tetto a padiglione. L'ala bassa verso ovest non prende più la gronda del
palazzo: resta con le altezze della Regione. Fianchi e retro: finestre a sorte (sul fianco di via Castracane gli assi
veri sono 5). **Manca**: mezzanino più basso, portale bugnato col balcone, cantonali, marcapiano e cornici di pietra
(servirebbe una facciata misurata senza portico); fotografie del fianco su via Castracane, del retro e del lato su
vicolo Cima.
