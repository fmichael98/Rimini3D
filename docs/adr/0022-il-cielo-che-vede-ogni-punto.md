# 0022 — Il cielo che vede ogni punto: la luce del giorno calcolata prima

**Stato**: accettata. Vale per l'anteprima web; il pacchetto della mappa non cambia.

## Contesto

Di giorno la mappa era piatta: su una stessa pietra, al sole e in ombra, la pagina dava
194 e 143 (1,4 a 1), e nelle fotografie la stessa parete sta a 2,6-2,9
(Duomo), lo stesso lastricato a 1,8 (piazza Tre Martiri) o 3,1 (sotto l'Arco). Un
vicolo era chiaro come una piazza, un portico come la strada, un muro uguale
dalla terra alla gronda; e il sole, a 58° sull'orizzonte, non disegnava le
cornici. Sul telefono, poi, le ombre erano spente.

## Decisione

- **Quanto cielo vede ogni punto si calcola una volta, sulla geometria
  disegnata** (`worldgen::skylight`): quadrati di un metro e mezzo che dicono
  quanto cielo si vede da terra e da sette metri d'altezza, fin dove arriva
  l'ombra delle case, e quanto è alto il soffitto di ciò che è ben sotto un
  tetto. Non ai contorni della mappa: ai triangoli, così valgono portici, logge,
  volte, gronde. Gli alberi no. È lo stesso modo della notte (ADR 0020): la pagina
  legge il quadrato che ha davanti.
- **La luce dell'ombra** è cielo × quanto se ne vede, più ciò che rimandano muri e
  lastricati **al sole**, caldo: di più dove attorno c'è sole, e dal basso. Il
  piede di un muro è più scuro per un metro.
- **Il sole è radente**: 1° ottobre, 12:36 del sole (`Daytime::RAKING`; le 13:36
  dell'orologio), 41° sull'orizzonte, da 192°. La città è a scacchiera e le sue
  facciate guardano a 53, 143, 233 e 323 gradi: da lì il sole ne prende due a
  mezzo angolo retto, e sull'Arco verso il Borgo cade con la stessa forza di
  prima, così i suoi colori tarati restano.
- **Fanno ombra tutte le facce**, non solo quelle di dietro come fa three.js da
  sé. Le case sono gusci: con le sole facce di dietro il sole passava il tetto e
  il muro, e a fermarlo restava l'anta di una porta, a un palmo dalla sua
  spalletta: lì e al piede dei muri filtrava a triangoli. Lo scostamento è in
  proporzione al punto della mappa (1,8 punti) più un dito e mezzo, e il bordo è
  sfumato di un punto e mezzo.
- **La mappa d'ombra si rifà solo quando ci si sposta** (di un sesto del suo
  quadrato), non a ogni fotogramma: il sole sta fermo. Più in là, e con le ombre
  spente, vale l'ombra già calcolata: la città non è mai senza ombre.
- **Nuvole e velature** sono dipinte una volta in un'immagine della volta, con un
  rumore nostro; la foschia finisce nel colore dell'orizzonte.
- **Le normali**: le posizioni viaggiano compresse nel riquadro di ogni pezzo e la
  pagina non ne teneva conto: i tetti prendevano la luce di un'altra falda.

## Scartate

- **Occlusione a schermo** (SSAO): si paga a ogni fotogramma su ogni punto, e su
  un telefono non ci si può permettere; e non sa di un vicolo.
- **Occlusione per vertice**: un muro ha quattro vertici in venti metri.
- **Un cursore dell'ora**: l'ombra calcolata è per un sole solo. Si può fare con
  tre ore (mattina, mezzogiorno, tardo pomeriggio) e un'immagine in più: solo se
  serve davvero.

## Conseguenze

- Un file in più da scaricare all'inizio: `cielo-1.bin`, 1,2 MB su Rimini
  intera (61 MB in tutto). Viaggia a strati, arrotondato al 3% di cielo e al
  mezzo metro d'ombra; senza arrotondare erano 3,1 MB.
- Cambiando `Daytime::RAKING` cambia tutto da sé: sole, ombre, pacchetto
  (`luoghi.json`, `sole`: un suggerimento).
- Una facciata a nord-ovest o a nord-est è in ombra, com'è a quell'ora.
- Il gioco Bevy ha un cielo e un sole suoi: non è toccato.
- Il soffitto si legge sfumato fra un quadrato e l'altro, e «coperto» o
  «scoperto» non va deciso con un taglio netto: il confine diventava una linea a
  onde sul lastricato di portici e volte (31 dicembre 2026). Si passa dall'uno
  all'altro in un metro e mezzo.
