# 0021 — La patina: un velo sopra le superfici

**Stato**: accettata.

## Contesto

Le superfici vere hanno irregolarità, difetti, danni, muffa e sporco, e nel gioco
si devono vedere. Finora ognuno l'aveva
fatto sul proprio monumento: la Pescheria tingeva i vertici ogni 70 cm e per
farlo tagliava i muri (`loggia/weather.rs`), il ponte di Tiberio tinge un tratto
ogni 2 m, Porta Montanara un concio alla volta. Una colatura vera è larga due
o tre centimetri: a colpi di vertice non ci sta, e ogni taglio costa triangoli
sul telefono di chi guarda. E dove sta uno sporco lo sapeva solo il codice di
chi l'aveva messo.

## Decisione

- **Lo sporco è un velo**, non un colore del muro. Una superficie nuova,
  `Surface::Stains`: un foglio solo dipinto in codice (6,24 m, `stains.rs`),
  sei strisce, ognuna un modo di sporcarsi: colature, crosta, umido, macchie,
  scaglie, mattoni di un'altra infornata. Si vede attraverso: quanto copre è il
  suo quarto numero per quello del vertice; il colore lo dà la geometria. È la
  sola superficie semitrasparente della città (`Surface::is_film`).
- **Il velo si stende dopo**, su ciò che è già costruito
  (`worldgen/src/patina.rs`): prende i triangoli aggiunti da un elemento, li
  ricalca 6 mm più in fuori e li ritaglia dove serve. Chi costruisce muri,
  monumenti e sponde non ne sa niente e non cambia; vetri, persiane e ferri
  restano puliti perché non sono muro.
- **Dove cola lo dice la forma.** Uno spigolo basso e orizzontale con niente
  sotto è un gocciolatoio: davanzale, marcapiano, cimasa, cornice. Sotto di lui
  l'acqua segna il muro che ha dietro, fino alla sporgenza seguente. Nessuno
  elenca davanzali.
- **Che cosa, quanto e fra quali quote lo dicono i dati** (`patina` in
  `correzioni.json`), e ogni segno dice se qualcuno l'ha **visto** o se è una
  **stima**. Chi non ha niente scritto resta pulito: uno sporco uguale
  dappertutto si vede subito che è finto.
- **Il posto di ogni striscia è a sorte, col seme dell'elemento.** Dal vero si
  prende dove sta lo sporco e quanto è forte, non la singola macchia.
- **Le patine stanno in una tabella della città** (`City::patina_of`), non
  dentro `Building`, `Arch` o `Barrier`: quei tipi non cambiano. Un contorno
  che non è niente di tutto questo è un pezzo di suolo
  (`Subject::Within`): serve ai muri di sponda e ai lastricati.
- **Due cose non sono veli.** Il sopra e il sotto delle sporgenze si scuriscono
  coi vertici che hanno già (zero triangoli). E l'**intonaco caduto che scopre
  i mattoni** è una toppa disegnata in mattoni (`patina/bare.rs`): i corsi
  devono essere dritti per tutta la toppa, e una striscia di un foglio non ci
  riesce.

## Conseguenze

- Costa da 2 a 8 triangoli per davanzale, circa uno al metro quadro dove ci
  sono macchie o mattoni di toni diversi, un centinaio per toppa. La Pescheria,
  che per sporcarsi tagliava i muri, ne ha di meno.
- Il foglio pesa circa 200 KB nell'anteprima (colore e opacità in due JPEG).
- Tocca chi disegna: la pagina e il gioco mescolano il velo dopo le cose piene
  e non gli fanno fare ombra; nel pacchetto è un materiale `alphaMode: BLEND`,
  il primo che si vede attraverso.
- I controlli della camminabilità e degli appoggi non guardano i veli: non sono
  muri.
- Il gioco mescola in luce, il browser nei numeri dell'immagine: lo stesso velo
  nel gioco è un po' più leggero. Le tinte sono tarate sulla pagina.
- I mattoni di toni diversi stanno nei corsi di `pale_brick`; sul mattone rosso
  fotografico (`brick`) e sui conci non si posano: per quelli il tono lo dà chi
  li costruisce uno per uno.
