# 0004 — Texture dipinte in codice, fotografiche dove ce n'è una adatta

**Stato**: accettata.

## Contesto

L'autore vuole texture fotorealistiche. Le sessioni di lavoro in cloud non
raggiungono i siti da cui scaricarle; i test non possono dipendere da file
di decine di megabyte; alcune superfici (una finestra con il suo telaio, una
persiana) non esistono come scansione pronta nella forma che serve.

## Decisione

- Ogni `Surface` ha una texture **dipinta in codice**, deterministica, che
  c'è sempre.
- Dove esiste una scansione adatta (Poly Haven, CC0) la si mette in
  `assets/materials/` e il gioco la preferisce. Le scarica un flusso di
  GitHub da un elenco scritto a mano (`elenco.json`), non una persona né una
  sessione cloud.
- Il client non sa da dove vengono: riceve una funzione (`Painter`) dalla
  radice di composizione.
- Le texture stanno nella repo a 1024 pixel (2048 per le lastre): circa
  25 MB. Se cresceranno molto, Git LFS.

## Conseguenze

- Il gioco parte e i test passano anche senza `assets/materials/`.
- Cambiare un materiale è cambiare una riga e rilanciare un flusso.
- Le superfici «colorate dalla geometria» (intonaco, legno) perdono il loro
  colore fotografico: resta la grana, il colore è della casa.
