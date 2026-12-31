# 0023 — Le texture non si ripetono

31 dicembre 2026. Stato: accettata.

## Perché

Meno una superficie si ripete, più sembra vera. Una texture copre da uno a
cinque metri: su una facciata, un tetto o un prato la stessa macchia torna a passo
fisso e l'occhio la trova subito. Misurato su un muro di prova di 80 m, spostando
l'immagine di un periodo e confrontandola con se stessa (1 = identica): a 20 m
mattoni 0,97, coppi 0,96, erba 0,95, asfalto 0,99, conci 1,00.

## Che cosa si è deciso

Lo fa lo shader della pagina (`TRAME` in `web/app.js`), senza texture nuove e senza
toccare la geometria: ogni punto prende il suo pezzo di texture da un posto a caso,
sempre lo stesso per lo stesso posto della città. Il modo dipende da ciò che è
disegnato:

- **Trame libere** (intonaco, erba, asfalto, ghiaia, ciottoli, marmo, arenaria,
  metallo, acqua): due copie spostate a caso che passano l'una nell'altra a
  chiazze. Asfalto, ghiaia e ciottoli girano anche di quarti di giro; l'erba no,
  perché il suo rilievo pende da una parte e si vedrebbero gli orli.
- **Corsi** (mattoni, conci, lastre, tavole, cubetti, selciato, granito): ogni corso
  scorre per conto suo, prende le pietre di un altro corso alto come lui, e
  cambia ogni metro o due. I giunti orizzontali continuano; il taglio cade in un
  giunto verticale vero, misurato sulla texture (`giunti`), o in un dito di
  sfumatura dove le pietre sono piccole.
- **Coppi**: ognuno è uno dei sessantasei della texture, preso intero coi suoi
  orli.
- **Posate a disegno** (porfido ad archi, spina, lisca, lastre a spacco, grigliato):
  spostarle le romperebbe. Hanno solo il tono.
- Su tutto, una **variazione lenta di tono** su qualche metro, dal 3 al 13%.

Dopo, a 20 m: mattoni 0,35, coppi 0,60, erba 0,23, asfalto 0,34, conci 0,46,
lastre 0,16. Il resto che si somiglia è il passo dei giunti, che c'è davvero.

## Come non rallenta e non si sgrana

- Le trame libere fanno due letture; i corsi una, due solo nel dito di sfumatura.
  Il telefono (qualità leggera) non ha il rilievo: al massimo una lettura in più.
- Gli strati pari li legge una copia, i dispari l'altra: ognuna cambia posto solo
  mentre si vede l'altra, e la lettura solita (con le sue copie piccole e il
  filtro di taglio) basta sempre.
- Nei corsi il posto salta fra un punto e il vicino. Solo lì si legge dando a mano
  la distanza (`textureGrad`); il quadretto di quattro punti decide insieme, o
  lungo gli orli restano puntini.

## Conseguenze

- Le misure in `TRAME` sono lette sulle texture di oggi. Chi cambia una texture con
  corsi (`brick`, `stone`, `slabs`, `sett`, `roof_tiles`, `wood`, `ashlar`,
  `sawn_slabs`, `granite`) deve rimisurarle, o i tagli cadono in mezzo alle pietre.
- `?trame=no` spegne tutto, per confrontare.
- Ciò che è d'un pezzo solo non deve usare una superficie a blocchi: ci cadrebbe un
  giunto. I paracarri della fontana di piazza Cavour erano così.
- Il pacchetto non cambia: chi fa il gioco trova regola e misure in
  `PACCHETTO.md`, «Non far vedere che si ripete».
