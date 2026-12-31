# 0005 — Un'anteprima nel browser, con il suo piccolo server

**Stato**: accettata.

## Contesto

L'autore vuole vedere la città mentre il gioco cresce, anche dal telefono e
senza installare niente; e vuole poterla tenere sul suo server di casa, dietro
il suo pannello (SMonitor), come le altre sue applicazioni.

## Decisione

- `rimini-tools web` esporta la stessa città del gioco (stesse mesh di
  `rimini-worldgen`, stesse texture) in una cartella di file statici: un
  indice `citta.json`, un blocco binario compresso tagliato in parti, le
  immagini dei materiali. Nessuna regola in più: è un altro adattatore di
  uscita, accanto al client Bevy.
- La pagina (`web/`) è JavaScript senza passi di costruzione, con three.js
  (MIT) tenuto nella repo. Rifà in piccolo ciò che serve per guardare:
  camminare con gli ostacoli del nucleo, volare, minimappa, elenco dei luoghi.
  Non è il gioco e non lo diventa: quando le due cose divergono, vale il
  nucleo in Rust.
- `rimini-web` è un server di sola lettura per quella cartella: intestazioni di
  sicurezza, `/api/version` per il pannello. Non conosce la città: per questo
  può usare solo `tiny_http` (tabella in `xtask/src/main.rs`). Dalla 0.4.1 (31
  dicembre 2026) si entra **senza password**: è una scelta, ed è una
  mappa di dati aperti, non c'è niente di privato. Chi raggiunge la porta la
  vede: se si pubblica l'indirizzo da fuori, la vedono tutti.
- `scripts/pacchetto_web.sh` fa lo zip che SMonitor sa installare.

## Conseguenze

- Ogni modifica all'aspetto si vede in due posti: va guardata in tutti e due.
- I calcoli di camminata sono scritti due volte (Rust e JavaScript). I numeri
  viaggiano nell'indice (`passo`), così cambiano in un posto solo; la logica
  della pagina resta volutamente piccola.
- three.js è una dipendenza in più da aggiornare a mano (`web/lib/`).
