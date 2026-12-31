# 0025 — I muri antichi si posano mattone per mattone

**Stato**: accettata (31 dicembre 2026).

## Contesto

Porta Galliana è un muro solo, lungo undici metri, e da ogni lato lo si guarda
da un passo: la cima è rotta, una faccia ha i mattoni e l'altra il nucleo di
ciottoli, l'arco è di conci uno diverso dall'altro, i ponteggi hanno lasciato
file di buche. Con ciò che c'era verrebbe un muro liscio con una mattonella di
mattoni ripetuta ogni tre metri e ritagliata nella sagoma. Un
elemento che in città è uno solo si costruisce per sé, senza ripetizioni.

Le capacità vicine non bastano: `Blockwork` (Porta Montanara) è un arco di soli
conci, senza muro; il castello è fatto di corpi a pianta intera; l'arco romano
«pietra per pietra» posa le pietre una per una ma i suoi mattoni sono
una texture tinta a zone, che da venti metri va bene.

## Decisione

Un tipo nuovo, `OldWall` (`domain/src/old_wall.rs`), dice un muro **di prospetto**,
in un quadro suo: `x` lungo il muro, `y` da una quota sul mare, `out` dal filo
davanti. È fatto di corpi (una sagoma, da dove a dove in profondità, che cosa
mostra ogni faccia), aperture, parti che sporgono o rientrano, buche, conci col
loro contorno, toni letti in un punto.

Il generatore (`worldgen/src/old_wall/`) lavora **a corsi di 7,1 cm**. A ogni
corso chiede alla sagoma quali tratti sono pieni, toglie arco, conci e buche, e
in ciò che resta posa mattoni di punta e di taglio, ognuno con la sua lunghezza,
il suo colore, la sua sporgenza e il suo pezzo di grana, sopra la malta. Non
c'è nessun ritaglio di poligoni: una cima rotta finisce mattone per mattone
perché ogni corso è più corto di quello sotto. Il nucleo a vista è un foglio di
malta mosso con dentro i ciottoli, uno per uno.

Il colore di un mattone viene da cinque tinte lette sulla fotografia, nelle loro
proporzioni, e dal tono della zona. Dove il muro è chiaro e poco rosso c'è **calce**:
i mattoni ne sono coperti, chi più chi meno, e la malta fra loro si confonde. Dove è
rosso la malta sta in ombra, qui lavata via e là no.

I dati stanno nella lista `muri_antichi` sotto un elemento della mappa
(`docs/DATI.md`). Una faccia contro un altro corpo non si disegna da sé.

## Conseguenze

- Un metro quadro di mattoni costa circa 160 triangoli (due per mattone: il tondo
  degli spigoli lo fa la luce, non la geometria), uno di ciottoli circa 450: va
  bene per un monumento che si guarda da vicino, non per un isolato. Il retro
  che nessuno vede si dice `niente`, quello che si vede solo da lontano `lontano`.
- Una superficie nuova, `worn` (`materials/src/worn.rs`): laterizio, calce e pietra
  consumati, senza giunti. Mattoni, conci, ciottoli e malta ne prendono ognuno un
  pezzo suo. L'arenaria di Porta Montanara, coi suoi buchi larghi tre centimetri,
  su un mattone sembrava una pelle di leopardo.
- L'acciottolato ai piedi della porta è posato nello stesso modo, ciottolo per
  ciottolo (`ground/cobbles.rs`), e solo lì: per una strada costerebbe troppo.
- Ferma ciò che è disegnato: ogni corpo a fette, alto quanto è alto lì; sotto
  l'arco si passa.
- Quando l'arco d'Augusto o le mura vorranno mattoni veri da vicino, il posto è
  questo.
