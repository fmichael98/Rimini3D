# 0024 — Un castello, opera per opera

**Stato**: accettata.

## Contesto

Castel Sismondo è, sulla mappa, un contorno solo (`way/223826361`): nel gioco
era una scatola di mattoni alta 14 metri coi merli. Dal vero sono ventisette
pezzi: torri con la scarpa, cortine, una torretta d'ingresso sui beccatelli, un
palazzo, un mastio, una terrazza, un avancorpo in rovina, le mura di una corte
grande sopra un fossato quattro metri più basso. In mezzo ci sono due corti, e
**si attraversa a piedi**: portale, corte, androne, prato, varco nelle mura.

Un `Building` non lo sa dire: ha un contorno, una gronda, sta tutto alla quota
media dei suoi muri, e dentro non ci si cammina. Un muro che si allarga verso
terra non c'era in nessun tipo.

## Decisione

- **Un castello è un monumento** (`Monument::Castle`), non un edificio: dove
  stava il contorno della mappa ora ci sono le sue opere e il suolo fra loro.
- **Un castello è un elenco di opere** (`Work`): la pianta dei muri diritti, di
  quanto esce la scarpa di ogni lato per metro che scende (`lean`), la quota del
  cordone da cui comincia (`belt`), dove sta il piede, la cima spigolo per
  spigolo, che cosa la corona (`Crown`: niente, terrazza, loggia sotto il tetto
  basso, beccatelli e merli), e che cosa c'è in ogni lato (`Feature`). Le opere
  si compenetrano: nessuno calcola dove si toccano.
- **Le quote sono sul mare.** Il cordone corre in piano attorno a torri che
  hanno il piede in piazza, in corte o nel fossato: dal suolo di ognuna sarebbero
  venti numeri diversi per la stessa pietra, e tutti sbagliati al primo ritocco
  del terreno. Senza rilievo del terreno il castello scende di quanto dice
  `castle:ground`.
- **Com'è oggi**: un lato di scarpa può essere rotto (`broken`), e dove un muro
  è stato strappato restano i mattoni che lo legavano (`Tear`).
- **Una scarpa ferma dove la si incontra.** Fra il piede e il cordone i contorni
  che fermano sono uno ogni mezzo metro (`Castle::standing`), ognuno largo
  quanto la scarpa a quella quota: chi arriva da terra ci appoggia i piedi, chi
  salta non attraversa.
- **I tetti si dicono falda per falda** (`Slope`), coi loro spigoli: quelli di un
  castello non seguono nessuna regola.
- I dati sono parole nel file delle correzioni (`castle:work:…`,
  `castle:side:…`), una riga per opera, come porte e chiese; una parola che non
  si capisce lascia la scatola della mappa e il rapporto dice perché.

## Conseguenze

- Chi disegna, chi ferma e chi controlla leggono le stesse misure. Il castello
  intero costa circa ventimila triangoli.
- `City::building_at` lì non trova niente: il castello non ha piani, finestre a
  sorte, colori dalla foto aerea. Il suo nome resta fra i luoghi.
- Un secondo castello (o le porte a torre delle mura) si scrive coi soli dati.
- Dentro le torri e nel palazzo non si entra: sono chiusi, e si vedono chiusi.
