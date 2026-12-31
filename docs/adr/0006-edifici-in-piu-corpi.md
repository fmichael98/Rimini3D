# 0006 — Un isolato della mappa, più corpi di fabbrica

**Stato**: accettata.

## Contesto

In centro OpenStreetMap disegna spesso un intero isolato come un solo
edificio. Costruito così è una scatola con un tetto enorme: non somiglia a
Rimini. La Regione Emilia-Romagna pubblica però i modelli altimetrici (suolo
e superfici): la loro differenza, cella per cella, dice quanto è alto ciò che
sta in ogni metro quadrato (`data/regione/altezze.json.gz`, vedi
`docs/DATI.md`).

## Decisione

- La divisione si fa **all'importazione** (`rimini-osm`, moduli `heights` e
  `volumes`): un edificio di cui nessuno ha scritto l'altezza, e che dall'alto
  risulta fatto di parti di altezza diversa, entra nella città come più
  `Building`, ognuno col suo contorno, la sua altezza e un id derivato
  (`ElementSource::Derived`). Il resto del programma non cambia: facciate,
  muri ciechi sopra il vicino più basso, tetti, ostacoli e pianta funzionano
  già edificio per edificio.
- Come si taglia: una griglia di un metro stesa lungo l'isolato; tagli
  ripetuti dove due metà sono descritte meglio da due piani inclinati che da
  uno (così una falda non diventa una scalinata); i pezzi alla stessa quota
  si riuniscono, le briciole vanno al vicino; le celle a meno di due metri
  dal bordo non si usano, perché lì un rilievo grossolano mescola tetto e
  strada. Un pezzo più basso di 2,4 m è un cortile: non si costruisce.
- I fronti sulla strada restano **esattamente** quelli della mappa; i muri fra
  due corpi corrono dritti lungo la griglia.
- Chi ha scritto qualcosa vince: un'altezza o dei piani nella mappa o in
  `correzioni.json`, e l'edificio resta intero. Lo stesso per chiese, torri,
  mura (hanno forme loro) e per ciò che è troppo piccolo o poco misurato.
- Per ritagliare i pezzi dall'impronta `rimini-osm` usa `i_overlay`, la
  stessa libreria di `rimini-worldgen` (aritmetica intera: le impronte vere
  sono piene di lati quasi paralleli). È una dipendenza in più per un
  adattatore, non per il nucleo.

## Conseguenze

- Rimini passa da 2.023 a circa 5.700 edifici (429 isolati divisi in circa
  4.100 corpi; corretto il difetto delle strisce, ADR 0015: circa 3.600
  edifici e 1.500 corpi); l'importazione resta sotto i tre secondi.
- La qualità dipende dal rilievo: dove c'è solo il modello del 2008 a 2 m i
  bordi fra i corpi sono giusti a un paio di metri; dove arriva il laser del
  2019 a 1 m sono molto più fedeli.
- I cortili trovati dall'alto non hanno un ingresso: ci si arriva solo
  volando.
- Se la mappa un giorno disegnerà i singoli edifici (`building:part` o
  impronte separate), quelli vincono e questo passo non fa più nulla.
