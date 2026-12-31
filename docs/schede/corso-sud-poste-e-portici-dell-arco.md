# I due edifici a portico davanti all'Arco d'Augusto

Dove il corso sbocca in largo Giulio Cesare, due edifici del dopoguerra si fronteggiano, tutti e due col piano
terreno aperto su **pilastri quadrati con architrave** (non archi):

- lato monte: **Palazzo delle Poste**, `way/223827931` (civico 8; la mappa vi segna l'ufficio postale);
- lato mare: l'isolato dei civici 7-3 e di largo Giulio Cesare 2-4, `relation/2970624`.

## Fonti

- Fotografie (Wikimedia Commons): `File:IT-RN-Rimini027.jpg` (Szeder László, CC BY-SA 4.0), dall'Arco verso il corso;
  `File:Rimini, Province of Rimini, Italy - panoramio (17).jpg` (karel291, CC BY 3.0) e `File:Rimini Corso d'Augusto
  2.jpg` (Zairon, CC BY 4.0), dal corso verso l'Arco.
- Pianta: OpenStreetMap (ODbL). Tetti: ortofoto della Regione, `data/regione/dettagli/corso-sud.jpg`.
- Altezze: Regione (`edifici.json.gz`).

## Misure verificate (dalla mappa e dal rilievo)

| | Poste (`way/223827931`) | Lato mare (`relation/2970624`) |
|---|---|---|
| Fronte sul corso | 32,8 m | 32,0 m |
| Fronte su largo Giulio Cesare | 33,1 m | 32,9 m |
| Distanza fra i due fronti (larghezza del corso) | 12,7 m | |
| Altezze dal rilievo (p50 / p90 / p97) | 15,5 / 17,6 / 18,3 m | 13,9 / 17,7 / 18,5 m |
| Tetto | coppi, a padiglione attorno a un cortile (la mappa il cortile non lo disegna) | coppi, a padiglione attorno a un cortile di 14,4 × 6,4 m; lungo il corso una fila di lucernari |
| Passaggi già sulla mappa | `way/1571245520` (`tunnel=building_passage`) sotto il portico | `way/1571245521`, `way/1571245507` |

## Stime (dichiarate: nessuna fotografia raddrizzata, proporzioni lette sulle foto)

**Poste**
- Tre livelli: portico alto ≈5–5,5 m; due piani di ≈4,5 m con grandi finestre a tutta campata fra lesene verticali
  sporgenti; cornicione piatto sporgente a ≈14,5–15 m; il tetto di coppi dietro non si vede dalla strada.
- Pilastri del portico rivestiti di pietra grigia, sezione ≈0,7 m; verso il largo una campata ogni ≈5,4 m (6 campate
  sul fronte di 33,1 m, contate in parte: il fronte è tagliato nella foto).
- Intonaco ocra: `#d9a860` (stima fra tre foto: `#a27b54` sotto il temporale, più acceso al sole).
- Davanti al portico sul largo, un marciapiede con ringhiere.

**Lato mare**
- Tre livelli più un attico arretrato: portico alto ≈5–6 m; primo piano con finestre quadrate; secondo con
  portefinestre e ringhiera; muro fino a ≈15 m; attico arretrato scuro (rosso bruno).
- Pilastri rivestiti di pietra chiara, sezione ≈0,7 m: 7 sul corso (6 campate di ≈5,3 m su 32,0 m) e 6 campate di
  ≈5,5 m sul largo; pavimento del portico rialzato di qualche gradino con ringhiera verso il corso.
- Intonaco beige rosato: `#cdb9a5` (stima; `#8f7768` sotto il temporale).

## Che cosa è già nel gioco e che cosa manca

- Poste: in `correzioni.json` è un edificio pubblico ocra di tre piani col tetto a padiglione (resta intero: il cortile
  è coperto).
- Lato mare: **niente**. Un colore su un edificio senza nome non cambia i suoi fronti lunghi (il lettore li divide in
  case di 5–10 m, ognuna col suo colore): provato e tolto.
- Manca al lettore il **portico architravato su un fronte**: come `front:arcade`, ma con architrave piatto. Chiavi
  proposte: `front:colonnade` (campate), `front:direction`, `front:pier` (lato del pilastro), `front:lintel` (quota
  dell'architrave), `front:depth`, `front:floor`/`front:steps`, `front:stone`. Con le stime qui sopra: Poste sul corso
  `front:colonnade=6` (da verificare sul posto), `front:pier=0.7`, `front:lintel=5.2`; lato mare `front:colonnade=6`,
  `front:pier=0.7`, `front:lintel=5.5`, `front:floor=0.5`.
- Manca anche un modo per dire «questo elemento è un edificio solo» senza dargli un nome o un uso pubblico.

## Aggiornamento del 29/12 (agente zona-arco)

- **Portici**: i tre percorsi che la mappa disegna come passaggi dentro gli edifici (`way/1571245512` sotto le Poste,
  sui due fronti; `way/1571245506` sotto l'isolato lato mare, sui due fronti; `way/1571245502` sotto la casa ai civici
  27-13) sono ora portici aperti verso la strada (`covered=colonnade` nelle correzioni): il piano terra è aperto, ci si
  cammina, i pilastri stanno sul filo. Altezza (4,0 m), profondità (3,4 m) e passo dei pilastri (3,6 m) sono **quelli
  soliti del lettore**, non quelli veri (circa 5-5,5 m e 5,4 m, stimati sopra): manca la capacità «portico
  architravato misurato».
- **Lato mare** (`relation/2970624`): due case nelle correzioni, l'ala sul corso (32,0 m) e l'ala su largo Giulio
  Cesare (32,9 m), stesso edificio beige rosato di quattro livelli (l'attico arretrato a filo). Visto anche su
  «Arco di Augusto - Rimini - facciata NW.jpg» (Paperoastro, CC BY-SA 4.0), attraverso il fornice.
- **Poste** (`way/223827931`): resta l'edificio pubblico ocra di tre piani con finestre a sorte su tutti i lati; ora
  col portico. **Manca**: le grandi finestre a tutta campata fra lesene, il cornicione piatto, il cortile (la mappa non
  lo disegna), il retro verso via Castracane e vicolo Cima (nessuna foto libera).
- **Interno delle Poste** (edificio pubblico): nessuna pianta né fotografia libera trovata. Sulla mappa: ufficio
  postale al civico 8 del corso, Polizia postale su largo Giulio Cesare.
- **Camminabile**: sotto i tre portici si passa lungo tutto il fronte; davanti alle Poste sul largo la mappa ha una
  ringhiera (`way/1457747361`) col marciapiede.
- **Fotografie che mancano**: fronte delle Poste sul corso e sul largo di fronte (per raddrizzarle), il retro; i due
  fronti dell'isolato lato mare; la casa ai civici 27-13 di fronte.
