# 0025 — Gli intagli stanno in un foglio dipinto, la forma nella geometria

**Stato**: accettata.

## Contesto

Il Tempio Malatestiano è coperto di rilievi: cento metri di fregio nello
zoccolo, venti ghirlande attorno ai tondi, capitelli, festoni, dentelli. Fatti
di soli triangoli costavano più di tutto il resto della chiesa e da vicino
restavano sfaccettati; fatti con una texture di muro ripetuta non erano più di
quel monumento.

## Decisione

- Una superficie nuova, `Surface::Carving`: **un foglio solo**, dipinto in
  codice, con un pezzo per ogni cosa scolpita (`Carving`) e col suo rilievo. È
  disegnato guardando le fotografie di quel monumento, con le sue misure; chi
  farà un altro edificio scolpito aggiunge i suoi pezzi al foglio.
- **La geometria tiene la forma grossa** (l'anello di una ghirlanda, il fascio
  di un festone, la campana di un capitello), con le normali morbide, e porta
  sopra lo stesso pezzo del foglio: profilo e ombre sono veri, il dettaglio fine
  è rilievo dipinto.
- **Niente da leggere**: al posto di lettere, stemmi, iniziali e volti ci sono
  segni che non sono di nessun alfabeto, scudi vuoti, rose.
- **Lo sporco dei cavi è già nel colore**: l'anteprima web non ha una mappa
  delle ombre strette, e un intaglio senza cavi scuri non si legge.
- I marmi colorati (porfido, breccia) stanno nello stesso foglio e non nella
  lista delle superfici: servono a pezzi piccoli, e un foglio in più pesa sul
  telefono.
- Un piano più basso della strada (il sagrato) riusa le **banchine** (ADR
  0018): non serve un secondo modo di scavare il suolo.

## Conseguenze

- La chiesa costa meno triangoli di prima e regge da un metro.
- Il foglio pesa circa un megabyte nell'anteprima (è scritto al doppio dei punti).
- Le ghirlande sono di due disegni, il fregio di quattro tratti: chi li cerca
  uno per uno ritrova lo stesso dopo cinque metri.
