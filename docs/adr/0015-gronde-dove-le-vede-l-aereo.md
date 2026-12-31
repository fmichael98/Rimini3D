# 0015 — Le gronde dove le vede l'aereo

**Stato**: accettata.

## Contesto

In centro le altezze vengono dal modello delle superfici del 2008, a 2 m. È
la città vista attraverso un vetro smerigliato: ogni quota è sparsa attorno
su una campana larga circa 2 m (scarto tipo). Letto dritto (il 90° percentile
sopra il contorno, più 40 cm) fa troppo alta una casa bassa accanto a una
alta e abbassa la gronda dei tetti larghi. In più i corpi di un isolato (ADR
0006) uscivano a strisce: le righe di celle, ruotate una per una, non si
riunivano, e un «edificio» su quattro era largo meno di 2 m.

## Decisione

- **Un corpo è uno solo**: le sue celle si riuniscono sulla griglia, dove gli
  spigoli sono numeri interi, e si ruota il contorno finito
  (`volumes::Grid::ground_of`). Gli aghi che restano nel ritaglio si tolgono.
- **Le gronde si mettono all'indietro** (`rimini-osm`, modulo `eaves`): la
  città è stesa sulla griglia del rilievo coi suoi tetti, guardata attraverso
  la stessa sfocatura, e la gronda di ogni edificio si sposta finché ciò che
  si vede è ciò che è stato misurato. Sei giri; conta il valore di mezzo
  delle celle, le più lontane dai muri di più.
- **Ciò che è misurato a mano non si muove**: `height`, `gronda`, facciate
  `front:*`, teatri, prospetti, case coi `muri`. Sta nella scena com'è, e i
  vicini si assestano contro di lui. Torri e mura non si muovono: sono più
  strette di ciò che il rilievo vede.
- Dove il rilievo non vede niente: un pezzo d'isolato senza coppi nella foto
  è un **cortile** e resta aperto; uno coi coppi è più nuovo del rilievo e
  prende la gronda del **vicino più basso** (una stima). Un edificio che la
  mappa disegna da solo non si toglie mai.

## Conseguenze

- Gli edifici passano da 5.699 a circa 3.600, i triangoli calano del 3%.
- Contro il rilievo, letto dritto: scarto mediano da 1,07 a 0,80 m; oltre i
  2 m, da 694 corpi a 152.
- Prova indipendente: il laser della costa a 1 m, sfocato come il 2008 e ridato
  al gioco, confrontato poi col laser vero (91 corpi): scarto tipico mediano
  da 1,00 a 0,60 m.
- Dove c'è una misura a mano da confrontare (13 case sul fiume), l'automatico
  sbaglia in media di 1,1 m (prima 1,5): su una casa stretta resta una stima.
- L'importazione costa circa un secondo in più.
