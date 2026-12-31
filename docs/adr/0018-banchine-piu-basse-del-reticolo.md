# 0018 — Banchine più basse del reticolo

**Stato:** accettata (30 dicembre 2026). Aggiunge un caso allo 0008.

## Il problema

Il suolo è un reticolo di celle da 10 m (ADR 0008): va bene per una città di
pianura, non per una fascia di pietra larga cinque metri, a mezzo metro sul
mare, ai piedi di un muro di quattro. Il laser della Regione la mostra lungo
tutto il porto canale; nel gioco spariva, e le scale che ci scendono restavano
in piano.

## La decisione

Una banchina è **suolo suo** (`rimini_domain::quay::Quay`): linee misurate
lungo l'acqua, triangoli piani fra l'una e l'altra. Sta dentro `Terrain`:

- `Terrain::height_at` è il suolo su cui si sta: la banchina dove c'è, il
  reticolo altrove. Alberi, scale, passo, tutto chiede a lui e non cambia;
- `Terrain::lattice_at` è il reticolo solo: ci si posa la pelle della città,
  che si ritaglia attorno alle banchine come attorno all'acqua;
- dove il suolo accanto è più alto o più basso c'è un `Fall`: lo stesso elenco
  dà il muro da disegnare e l'ostacolo per chi sta sotto. Dall'alto niente
  ferma: si cade.

I dati escono coi triangoli (`terreno.banchine`): chi legge la mappa da fuori
deve usarli, o sta a mezz'aria sopra la banchina.

## Alternative scartate

- *Reticolo più fine lungo l'acqua*: un muro diventerebbe una scarpata a denti,
  con decine di migliaia di triangoli.
- *Un pavimento* (`Floor`): sta solo sopra il suolo.
- *`sponde_naturali`*: riporta il reticolo alla quota del rilievo; va bene per
  un prato di venti metri, non per un muro.

## Che cosa resta fuori

- **Sotto i ponti**: la banchina si ferma prima del ponte dei Mille, contro una
  testata. Passarci sotto vuole l'impalcato come pavimento con l'aria sotto.
- L'assito sporge dal muro di circa un metro; qui il muro gli sta a filo.
