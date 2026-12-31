# Palazzi attorno all'Arco

L'Arco, le mura accanto e il loro suolo sono fatti. Per i palazzi coi portici, le
Poste e largo Giulio Cesare le misure ci sono e sono già tradotte in dati:

```sh
python3 docs/schede/da-fare/arco-palazzi/palazzi.py    # scrive in data/osm/correzioni.json
python3 docs/schede/da-fare/arco-palazzi/largo.py      # e in data/osm/pavimentazioni.json
```

Erano stati provati su una versione di `main` precedente **[?]**: lanciarli in un
ramo, guardare la differenza, poi l'immagine. Fonte: `rimini3dproject2027/zona_arco_augusto`.

## Prima di lanciarli

1. La testata dell'isolato verso la via laterale rientra più di quanto il lettore
   accetti: va scritta come casa a parte (finestre a 2,1 · 3,9 · 7,5 · 9,3 m dallo
   spigolo).
2. In `crates/osm/src/sections.rs` manca la fascia «cubetti a due toni» per il corso.
3. Le tapparelle a metà e le insegne usano parole dei rami `lavoro/piazza-mazzini`
   e `lavoro/insegne`.

## Isolato coi pilastri (6 7 8 10 12 14 17)

- Intonaco grigio rosato chiaro; attico di pannelli bruni con finestre a nastro;
  cornicione largo con fascia crema sotto; tapparelle brune, molte a metà;
  portefinestre con ringhierina bianca; davanzali bianchi sporgenti.
- Portico: pilastri di marmo venato a corsi di circa 60 cm (STIMA) con capitello
  liscio; travi bianche; muro di lastre chiare con vetrine; pavimento scuro
  rialzato; muretto di marmo con ringhiera grigia a losanghe; scala di 4 gradini
  nella quarta campata, di 7 in testa al corso; veranda del caffè.
- Ala che sporge: 5 finestre per piano (1 + 2 + 2), testa con 2 + 2 finestre strette.
- Davanti: palo coi due fari sullo spigolo dell'ala, lampione a braccio, edicola
  ottagonale verde con tende crema, dehors, oleandri in vaso.

## Poste (0 1 9 11 13 15 16)

- Intonaco giallo crema, fasce a ogni piano, orlo di gronda di rame scuro; finestre
  incassate di circa 40 cm (STIMA) con pannelli verdi sopra e sotto.
- Portico: pilastri di pietra grigia a buchi in quattro blocchi; soffitto bianco;
  sul corso vetrine larghe; sul largo muro di pietra liscia con finestre a nastro.
- Testa verso via Castracane: due pannelli lisci a L, scala larga di 7 gradini; sul
  fianco 6 finestre alte per piano. Il cantiere che si vede lì non si fa.

## Corso e largo

- Corso: carreggiata a spina di lastre grigie; guida di lastre, fila di cubetti a
  due toni (circa 0,5 m), seconda guida; poi cubetti fino al muretto da un lato,
  sosta e marciapiede di lastre dall'altro; caditoie quadrate, chiusini tondi e uno
  rettangolare grande in mezzo; strisce bianche prima dell'Arco.
- Largo: sette strisce su cubetti, guida per non vedenti, marciapiede di porfido ad
  archi, prato, aiuole tonde, siepi, panche; dal lato esterno la scritta RIMINI in
  lettere bianche e l'isola con zebratura.

Insegne: [`insegne.md`](insegne.md).
