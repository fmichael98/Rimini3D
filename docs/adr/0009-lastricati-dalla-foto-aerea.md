# 0009 — Il colore dei lastricati dalla foto aerea

Data: 2026-12-28 · Stato: accettata

## Contesto

Ogni piazza lastricata aveva il colore della fotografia della sua pietra
(calda, beige), appena variato da una tinta a caso per nome. Dal vero le
piazze di Rimini non si somigliano: Tre Martiri è grigia e chiara, Cavour
più scura e bruna. L'ortofoto della Regione (ADR 0007) lo fa vedere.

## Decisione

1. **Chi legge la mappa guarda ogni piazza di pietra dall'alto**
   (`osm/src/photo.rs::ground`): dei punti di suolo aperto (non sotto un
   tetto, non nei buchi del contorno) scarta ombre, chiome e tende chiare,
   tiene la metà più luminosa di ciò che resta (una piazza sta per metà
   all'ombra delle sue case) e ne prende il colore di mezzo. Con meno di
   trenta punti non dice niente. Il colore va nell'area (`Area::tone`).
2. **Il suolo la posa di quel colore** (`worldgen/src/ground.rs::toned`): la
   tinta è, canale per canale, la parte del colore medio della fotografia
   della pietra che quel colore è. Una fotografia non si può schiarire: dove
   la piazza è più chiara, la tinta ne tiene il tono (il grigio resta grigio)
   e rinuncia alla luminosità. Mai più scura di poco più di metà.
3. I colori medi delle due pietre (`AS_PHOTOGRAPHED`) sono misurati sui file
   in `assets/materials`: se una texture cambia, vanno rimisurati.

## Conseguenze

- Solo le piazze, non le strade: lungo una via stretta l'ombra e le auto
  coprono quasi tutto.
- Il confronto è fatto sui numeri dei colori così come sono scritti (sRGB),
  non sulla luce: basta per il tono, non è una misura.
- La luminosità assoluta della foto non è tarata: una piazza molto chiara
  nel gioco resta chiara quanto la sua texture.
