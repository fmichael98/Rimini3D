# 0030 — Un fronte che gira: costruito in piano e poi piegato

31 dicembre 2026. Stato: accettata.

## Contesto

Il palazzo fra viale Tiberio e via San Giuliano ha una facciata curva lunga 28
metri: lesene, riquadri di mattoni, sette assi di finestre, cornicione e tende
seguono un arco di 17 metri di raggio. Per il lettore una facciata era un tratto
di muro dritto: la curva della mappa diventava venti case strette, o nessuna.
Lo stesso vale per la casa d'angolo di fronte, che ha un fronte solo attorno
allo spigolo delle due vie.

## Decisione

- `"fronte": "curvo"` in una casa dice che il fronte segue il suo muro da un
  capo all'altro. Le misure si scrivono **lungo il muro**, come si leggono su
  una fotografia raddrizzata seguendo la curva.
- Nel nucleo il percorso è una `FrontLine` (`domain/src/bent.rs`): dove sta ogni
  metro del fronte, da che parte si esce, da che parte guarda il muro. Dove la
  pianta gira di pochi gradi lo sguardo gira a poco a poco (una curva); dove
  gira di più c'è uno spigolo; oltre i 60 gradi il fronte finisce.
- Il mondo costruisce il fronte **in piano**, con lo stesso codice di tutti gli
  altri muri visti, e poi lo piega (`worldgen/src/building/bent.rs`): ogni faccia
  è tagliata dove il muro gira, e ogni suo vertice va al suo posto sulla curva,
  alla stessa distanza dal muro. Persiane, fasce, tende e cornicione non sanno
  di essere curvi.
- La gronda e il cornicione seguono la stessa linea; il tetto è quello della
  pianta.

## Conseguenze

- Ogni parola nuova dei muri vale da subito anche sui fronti curvi.
- Costa triangoli dove una cosa lunga attraversa molti tratti della curva: le
  bugne a righe del palazzo tondo sono le più care.
- Un portico su pilastri non può stare su un fronte curvo: la casa è scartata,
  e il rapporto lo dice.
