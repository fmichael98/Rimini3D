# 0017 — Ciò che sta sui tetti: visto dove si vede, stimato altrove

**Stato**: accettata (la regola fuori dalle zone guardate la può spegnere una
parola nel file dei dati).

## Contesto

I tetti avevano altezze, forme e colori plausibili, ma erano nudi: niente
comignoli, lucernari, torrini. Dall'alto e dai piani alti era la cosa che più
mancava. Sull'ortofoto a 20 cm un comignolo è tre o quattro punti chiari con
la sua ombra: si legge. Su quella a 1 m, che copre il resto della città, no.

## Decisione

- **Una cosa sul tetto è un dato** (`rimini_domain::on_roof::OnRoof`): che
  cos'è, dove, quanto è larga, profonda e alta sopra i coppi, da che parte
  guarda, il colore se si è visto, e **se qualcuno l'ha vista** (`Known::Seen`)
  **o è stimata** (`Known::Estimated`). Un edificio accetta solo ciò che sta
  sul suo tetto e non al posto di un'altra cosa (`Building::put_on_roof`).
- **Il disegno chiede al tetto quanto è alto** (`worldgen/src/on_roof.rs`):
  guarda i triangoli già fatti sotto la cosa, quale che sia la forma del
  tetto. Il piede entra nella falda, il corpo sta dritto.
- **Dove si è guardato, solo ciò che si è visto.** Cinque zone (piazza
  Cavour, ponte di Tiberio, Arco d'Augusto, stazione, piazza Tre Martiri)
  sono state guardate per intero: lì un tetto nudo è un tetto nudo.
- **Altrove, comignoli e canne stimati**, sui tetti a falde di case e
  palazzi, con la densità **contata nelle zone guardate**: un comignolo ogni
  380 m² di tetto, una canna ogni 320. Il posto è a sorte sulla falda, ad
  almeno 70 cm dai muri, col seme dell'edificio: sempre lo stesso. Misure e
  colori sono quelli visti. **Mai** su un palazzo misurato a mano (facciata,
  prospetto, teatro, muri apertura per apertura), né su chiese, torri,
  terrazze e capanni.
- Il pacchetto della mappa porta l'elenco con la colonna `da`: `visto` o
  `stimato` (`sui_tetti.json`).

## Perché questa regola e non «uno ogni tanti metri di colmo»

Era l'idea di partenza: comignoli vicino al colmo, lungo il muro di spina. I
134 comignoli letti dicono altro. Stanno **dove capita sulla falda**: la
distanza dal muro più vicino, divisa per quella massima di quel tetto, ha
quartili 0,27, 0,41 e 0,62, come punti messi a caso; uno su dieci è quasi sulla
gronda. E sono **pochi**: un tetto di 100 m² ne ha uno ogni quattro volte. Un
comignolo per casa avrebbe fatto una città da cartolina, tre o quattro volte
più fitta del vero.

## Conseguenze

- Una città intera di comignoli costa poco: circa 90 mila triangoli in tutto,
  meno del 2%, senza bisogno di modelli ripetuti. Un comignolo sta sotto i 40
  triangoli.
- La densità contata è un **minimo**: ciò che era dubbio non è stato scritto,
  un tetto in ombra nasconde, un comignolo coi coppi dall'alto somiglia al
  tetto. Se un giorno si guarda un'altra zona a 20 cm basta aggiungerla a
  `zone`: gli stimati lì spariscono e restano i visti.
- Niente di stimato è un fatto. Chi usa la mappa per altro che guardarla
  deve leggere la colonna `da`.
- Lucernari, abbaini, torrini, terrazzini non si stimano: dipendono da come è
  usato il sottotetto, e una regola non ce l'hanno. Le antenne non ci sono: a
  20 cm non si leggono.
- Ciò che sta sui tetti non ferma nessuno e non regge nessuno: sui tetti non
  si cammina.
