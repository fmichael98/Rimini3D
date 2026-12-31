// Centro storico di Rimini e dintorni immediati (borgo San Giuliano, porto
// canale, stazione, anfiteatro, arco d'Augusto), con un margine.
// Riquadro: sud, ovest, nord, est.
[out:json][timeout:180][bbox:44.0540,12.5565,44.0680,12.5790];
(
  // Punti che dicono qualcosa: alberi, lampioni, fontane, ingressi, civici…
  node(if:count_tags() > 0);
  // Tutte le linee e i contorni: edifici, strade, mura, acqua, prati.
  way;
  // Contorni con buchi (cortili) ed edifici descritti in più parti.
  relation["type"~"^(multipolygon|building)$"];
);
// "geom" mette le coordinate dentro ogni elemento: il file basta a sé stesso.
out body geom;
