# 0002 — Solo dati e materiali aperti; Google si guarda, non si usa

**Stato**: accettata.

## Contesto

La mappa dev'essere più accurata possibile e le texture fotorealistiche. Restava
da decidere se guardare anche Maps e Street View, e le foto trovate in rete.

## Che cosa dicono le regole degli altri

- I termini aggiuntivi di Google Maps per gli utenti vietano di copiare i
  contenuti, di scaricarli in massa e di creare un prodotto o servizio nuovo
  basato su Google Maps (<https://www.google.com/help/terms_maps/>).
- Le linee guida di Google vietano di usare ciò che esce da Google Earth per
  ricostruire modelli 3D, e di fare schermate di Street View o di scaricarne
  le immagini per usarle fuori dai servizi Google
  (<https://about.google/brand-resource-center/products-and-services/geo-guidelines/>).
- Una foto trovata in rete, senza una licenza scritta, è di chi l'ha fatta.

Non siamo avvocati: quando c'è un dubbio, la risposta è no e si cerca una
fonte libera.

## Decisione

- **Geometria**: OpenStreetMap (ODbL), con il credito a schermo. Correzioni
  solo da conoscenza diretta o da fonti libere.
- **Texture**: Poly Haven (CC0), dipinte in codice, o fotografie
  dell'autore.
- **Foto di riferimento** (per capire com'è fatto un palazzo): Wikimedia
  Commons e simili, con licenza libera e autore annotato; o le foto
  dell'autore. Guardare una foto per capire non è copiarla; incollarla su un
  muro del gioco sì, e allora serve la licenza.
- **Google Maps e Street View**: si possono guardare come chiunque guarda
  una mappa prima di un viaggio. Non entrano nella repo, né come immagini né
  come misure ricalcate.
- Niente marchi disegnati, persone vere o targhe d'auto nel gioco. **Dal 31
  dicembre 2026 i nomi dei negozi e le insegne ci sono**, per scelta dell'autore:
  solo il nome, scritto coi nostri caratteri liberi (ADR 0031).

## Conseguenze

- Il gioco si può mostrare, condividere e, volendo, pubblicare.
- Dove OpenStreetMap è povero (le altezze) la mappa è meno precisa di Google:
  si rimedia con altre fonti aperte (la cartografia regionale) e con il
  lavoro sul posto, non copiando.
