# 0031 — Le insegne si scrivono, lettera per lettera, coi nostri caratteri

**Stato**: accettata (31 dicembre 2026). Cambia la decisione 0002 su un punto: i
nomi dei negozi entrano, per scelta dell'autore.

## Contesto

Una via del centro si riconosce dalle sue botteghe: senza un nome sopra le
vetrine le facciate misurate restano mute. Fin qui la mappa non sapeva scrivere un
testo da nessuna parte. Serve un modo solo, che valga per il cassonetto di un bar,
la targa di una via e il numero di una porta; che si legga da tre metri e resti
pulito da cinquanta; che funzioni nella pagina, in Bevy e nel pacchetto per il
gioco; che non pesi di più quando le insegne diventano centinaia.

## Decisione

- **Un foglio di lettere, non un foglio di insegne.** Le lettere di Lato, Lato
  grassetto e Cardo (OFL, già in `assets/fonts`) sono lette dal file del carattere
  e dipinte in codice in **una** immagine (`rimini_materials::letters`, superficie
  `lettering`): bianca, con nel quarto numero quanto copre ogni punto. Un'insegna è
  una fila di quadretti, uno per lettera, ognuno col suo ritaglio del foglio, tinti
  del colore della scritta. **Due triangoli a lettera**, qualunque cosa dica.
- **Il foglio è uguale per tutte le città** e non cresce con le insegne: 2048 punti
  di lato, dove una maiuscola è alta un'ottantina di punti, cioè meno di 4 mm per
  punto su lettere di 30 cm. Con le copie ridotte e il filtro di taglio da lontano sfuma
  invece di sfarfallare. Fra una lettera e l'altra restano sedici punti, perché le
  copie piccole non mescolino i vicini.
- **È un velo** (`Surface::is_film`, come la patina, ADR 0021): si mescola con ciò
  che ha dietro, non fa ombra, non nasconde. La pagina, Bevy e il pacchetto
  sapevano già disegnarlo. La faccia di un'insegna è una superficie a parte, `board`,
  liscia e d'un pezzo; né l'una né l'altra si spostano per non ripetersi (ADR 0023).
- **Le luminose** usano le stesse immagini sotto un altro nome (`lit_lettering`,
  `lit_board`, `Surface::pictured_as`): di giorno sono identiche, di notte danno la
  luce del loro colore. Ognuna è anche una luce della città (`LightKind::Sign`, ADR
  0020), che rischiara il marciapiede; non conta come lampione: una via ha i suoi
  lampioni anche coi negozi chiusi.
- **Le lettere staccate dal muro** sono qualche velo uno davanti all'altro, scuri
  quelli dietro: lo spessore si vede di sbieco e costa sei triangoli in più a lettera.
- **La misura vince sul carattere.** Il nostro carattere non è quello vero, ma
  altezza e larghezza della scritta sì: le lettere si avvicinano, si allontanano e,
  se non basta, si stringono, finché la scritta occupa il posto misurato.
- **Il file del carattere lo leggiamo noi**: sette tabelle, solo i contorni e le
  larghezze, trecento righe con le loro prove. Nessuna dipendenza nuova. Le coppie
  come «AV» si accostano misurando l'aria fra le due sagome.
- **I dati stanno in un file loro** (`data/osm/insegne.json`), appesi a un pezzo di
  muro e non a una casa: chi rimisura una facciata non li tocca, e se il muro si
  sposta di un metro l'insegna ritrova il suo.

Che cosa resta fuori, e il nucleo lo rifiuta da sé dove può
(`rimini_domain::sign`): marchi disegnati, simboli e caratteri propri di
un'azienda (il nome sì, in lettere nostre), nomi di persone (studi, campanelli),
telefoni, indirizzi web, manifesti, graffiti, targhe d'auto. Ciò che non si legge
resta un cassonetto vuoto, e il rapporto lo conta.

## Alternative scartate

- **Un foglio con dentro ogni insegna, fondo e lettere**: a 3 mm per punto
  un'insegna di 4 metri per 50 cm sono 220 mila punti; cento non stanno in
  un'immagine da 4096, che su un telefono occupa 85 MB. E ogni nome nuovo rifarebbe
  il foglio, legando le texture alla città.
- **Lettere di geometria**: nitide a ogni distanza, ma una «S» curva sono un
  centinaio di triangoli e un'insegna duemila; da lontano sfarfallano, perché un
  triangolo più piccolo di un punto non si può sfumare.
- **Testo disegnato dal browser** su una tela: niente in Bevy né nel pacchetto,
  caratteri diversi da un telefono all'altro, un'immagine per insegna.
- **Campi di distanza** (SDF): da vicino sarebbero più nitidi, ma chiedono uno
  shader apposta in ogni motore che apre il pacchetto.

## Conseguenze

- Mancano un **corsivo da insegna** (a mano) e un carattere **stretto**: oggi si
  imitano inclinando e stringendo i nostri. Un carattere nuovo è una riga in
  `Face`, il suo file con la licenza OFL, e un foglio un po' più fitto.
- Bevy mostra le luminose come di giorno: quel client non ha luci di notte, né
  lampioni né finestre.
- Da vicino, sotto il metro, l'orlo delle lettere grandi è morbido.
- `rimini-tools` e il gioco portano dentro i tre caratteri: 2,4 MB.
