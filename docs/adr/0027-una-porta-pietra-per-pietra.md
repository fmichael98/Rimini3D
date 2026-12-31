# 0027 — Una porta pietra per pietra: ciò che resta, non ciò che era

**Stato**: accettata.

## Contesto

I colori della prima versione dell'Arco non convincevano e le rovine non si
vedevano. La regola per i monumenti è: come sono oggi, coi danni, lo sporco, le
superfici irregolari. Il primo giro (`gate.rs`) descriveva l'arco
con una quarantina di misure: colonne, trabeazione, timpano, fin dove arriva la
pietra. Bastano per la forma, non per ciò che si riconosce guardandolo:
l'architrave spezzato, la chiave mutila, i blocchi storti delle spalle, il
nucleo di mattoni dove la pietra è stata portata via, le mura coi profili a
gradoni. Una texture a conci regolari su una parete liscia diceva il contrario.

Le fotografie dell'autore bastano a leggere tutto questo: quattro, risolte
insieme (scarto 2-4 cm), danno le due facce raddrizzate una per una.

## Decisione

- **Un secondo strato, facoltativo, sopra le misure** (`domain/src/ruin.rs`,
  `ArchSurvey::ruin`): chi ha solo le misure ha la porta di prima; chi ha letto
  la porta pietra per pietra scrive i pezzi, e si costruiscono quelli. Le misure
  restano il riferimento dove i pezzi non dicono niente (assi, quote, sporti).
- **Un pezzo è un contorno con un davanti, un dietro, di che cosa è fatto, quanto
  è chiaro e quanto è caldo** (`Piece`). La stessa forma serve per una pietra
  della faccia, una toppa di mattoni, un foro, un pezzo di mura con la sua
  sagoma, un masso a terra. Niente tipi diversi per cose che si disegnano,
  si urtano e si leggono allo stesso modo.
- **Le modanature si scrivono a tratti** (`Stretch`): dove corrono ancora. Dove
  no, ci sono i blocchi rotti che si vedono. Le colonne si scrivono rocchio per
  rocchio (`Drum`), la ghiera concio per concio (`Voussoir`).
- **I toni vengono dalla fotografia come numeri**: la mediana dei punti al sole
  di ogni pietra rispetto alla mediana di tutte; per i mattoni un campione ogni
  metro, e fra l'uno e l'altro il colore scorre. La fotografia non entra nella
  repo né nel gioco. Ciò che è in ombra nella foto non si misura: prende il tono
  medio e basta.
- **Ciò che la forma non dice lo mette il caso, col seme dell'elemento**: quanto è
  sbeccato uno spigolo, come va dentro e fuori un filare rotto, le pietre
  dell'intradosso e dei fianchi (che nessuna fotografia mostra intere).
- **Una texture nuova sola, e solo per i mattoni** (`patched_brick`,
  `materials/src/patchwork.rs`). Si era cominciato riusando quella vecchia di
  Castel Sismondo: i corsi sono gli stessi (14 al metro, contati sulle foto
  raddrizzate), ma lì i mattoni si somigliano, qui accanto a uno bruciato ce n'è
  uno quasi bianco, e da lontano il muro veniva beige. Il contrasto fra un
  mattone e l'altro sta nella texture; il muro dice di che colore è in quel
  punto. Il nucleo scoperto è il `worn_brick` del castello. La pietra usa il `marble`,
  che non ha giunti: i conci sono geometria. Anche il nucleo a sacco del rudere è
  `worn_brick`: visto da vicino è fatto di mattoni rotti nella malta.
- **Una rottura è fatta di piani, non di onde.** Una pietra si spacca in facce
  piane con gli spigoli vivi (`stones::cleft`): di tutti i piani attorno a un
  punto si vede il più alto, così s'incontrano senza gradini. Con un rumore
  morbido le basi rotte sembravano stoffa.
- **Una tinta può essere più chiara del bianco.** Il mattone in media è scuro (0,6):
  un muro al sole ha bisogno di una tinta fino a 1/0,6, che la pagina tagliava a 1
  canale per canale, e i mattoni rossi diventavano verdastri. `Surface::lightest`
  dice fin dove può andare la tinta di una superficie; l'esportatore la divide per
  quel numero e la pagina la rimoltiplica (`schiarita` in `citta.json`). Chi supera
  anche quello scurisce tutto insieme, senza cambiare colore.
- **Lo sporco grande è una pellicola, quello piccolo un tono.** Una pellicola su ogni
  pietra costava 55 mila triangoli (più di tutto l'arco): restano quelle sotto le
  cornici lunghe e al piede; le macchie di pioggia che passano da una pietra
  all'altra sono nei colori dei vertici, e le cornici annerite nella loro tinta.

## Conseguenze

- I dati dell'arco sono lunghi (circa 40 KB di testo nelle correzioni): sono la
  misura, e si rifanno con gli stessi contorni se arriva una foto migliore.
- L'arco con mura e ruderi costa circa 40 mila triangoli (prima 5 mila), più 12
  mila di sporco; una prova ne fissa il tetto.
- Chi cammina è fermato da ogni pezzo in piedi alla sua altezza, a tratti: un
  rudere che scende a terra si scavalca dove è basso.
- Porta Montanara (`blockwork.rs`, scritta prima dei pezzi) resta com'è:
  è fatta di soli conci con quattro spigoli, e funziona.
