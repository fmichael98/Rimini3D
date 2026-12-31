# Fonti nuove per la mappa di Rimini — scheda di lavoro (agente `fonti`, 30 dicembre 2026)

Il giudizio voce per voce, con gli indirizzi delle condizioni lette, è in `docs/FONTI.md` (ramo `fonti`). Qui c'è ciò
che sta dietro: che cosa ho visto funzionare, i numeri, che cosa non ho verificato, i testi pronti per l'autore.

## 1. Che cosa ho chiesto, e che cosa è arrivato

| Flusso (dal ramo `fonti`) | Esito | Che cosa ha lasciato |
| --- | --- | --- |
| Fonti Regione | finito bene in 1 min 17 s | elenco di 199 servizi; quali coprono Rimini |
| DBTR Regione, primo giro | quattro lavori finiti bene | contorni di acque, verde, suolo, volumi (circa 15 MB passati) |
| DBTR Regione, secondo e terzo giro | verde e volumi bene; acque bene al terzo; suolo caduto due volte | il servizio ha smesso di rispondere alle domande sulla legenda: «timed out», poi «connection refused». Il file del suolo è quello del primo giro, ripulito qui senza altre richieste |
| DBTR Regione, quarto giro | bene, con due domande senza risposta | il contorno dell'alveo. Poi non ho insistito |
| Infrarosso Regione | finito bene in 1 min 15 s | cinque immagini |
| Rive Regione | finito bene in 37 s | quote a 0,5 m attorno all'acqua |
| prove sul laser nazionale (tolte dal ramo) | il WMS del Ministero risponde vuoto, anche dove il rilievo c'è di sicuro, e 503 alle domande | niente; la copertura l'ho letta dal terreno PST del servizio della Regione, senza tenere i valori |

Partono al push su un ramo diverso da `main`, come `dettagli-regione.yml`: un flusso solo a mano comparirebbe soltanto
dal ramo predefinito.

## 2. I numeri del controllo (`scripts/controllo_fonti.py`)

- **Case**: 2.174 contorni in OpenStreetMap, 4.682 nel DBTR. Superficie 895 mila m² contro 878 mila, in comune 796 mila.
  Isolati con una casa sola 1.419; da 2 a 4: 353; da 5 a 9: 69; da 10 in su: 85 (il più grande ne ha 67).
- **Posto**: il DBTR combacia meglio con OpenStreetMap se lo si sposta di 0,5-1 m a sud. Cioè OpenStreetMap sta più a sud.
- **Alberi del gioco (1.057) contro l'infrarosso**: sempreverdi 444 confermati, 28 a metà, 23 smentiti; «non si sa» 200
  verdi, 60 a metà, 203 no; spogli 55 giustamente non verdi, 26 verdi (quasi sempre il prato sotto).
- **Alberi del DBTR (1.346)**: 212 già nel gioco, 75 di un filare, 848 nuovi con qualcosa di alto (3 m) o di verde sopra
  il punto, 211 da guardare. Il posto del segno è verificato col servizio: 5 su 5.
- **Acqua**: il bordo di OpenStreetMap sta a 1,1 m da quello del laser; banchina bassa a circa 0,5 m sul mare.
- **Muri**: 47,5 km in muratura nel DBTR contro 6,3 km di barriere in OpenStreetMap.

Fogli: `(file di lavoro)`, `fonti-infrarosso.jpg`, `fonti-rive.jpg`.

## 3. Che cosa NON ho verificato

- Che il **DSM** del laser nazionale copra il centro: ho visto il terreno dello stesso rilievo (88% della mappa).
- La **licenza di `DsmAgea2008`**, da cui viene il 94% delle altezze del gioco: nessuna scheda trovata.
- Il testo intero di «Utilizzo ristretto dei dati»: la pagina della licenza non si è aperta. Ho letto la dicitura sulle
  schede di AGEA 2008, AGEA 2020, CGR 2018 e volo 1976-78.
- Da che anno viene **ogni** albero del DBTR: ne ho interrogato uno (carta 1977-98). In piazza Malatesta, guardata da
  vicino sull'ortofoto, i punti seguono i filari di prima dei lavori, non le vasche di oggi: vecchi anche quelli.
- Che cosa vogliono dire le tinte dei manufatti (`MED_…`): guardate a occhio.
- Le quote dei ponti: dal modello del 2008 a 2 m, che sfoca. Buone a circa mezzo metro sui tre ponti larghi.
- Le webcam di Windy: ho letto le condizioni, non che cosa inquadrano. Nessuna immagine di webcam è stata aperta.
- Il gioco: nessun dato nuovo è ancora letto dal codice. Rust non toccato, niente da compilare.

## 4. Testi pronti per l'autore

**All'Archivio cartografico**:

> Buongiorno, sto realizzando una ricostruzione 3D non commerciale del centro storico di Rimini con dati aperti, citando
> la fonte. Chiedo due cose. 1) I prodotti LiDAR RER 2023-24 (DSM primo e ultimo impulso a 0,5 m e, se possibile, la nuvola
> di punti classificata) per i fogli del centro: 32_78404884, 32_78404885, 32_78504884, 32_78504885, 32_78604884 e
> 32_78604885. 2) Con quale licenza è distribuito il modello delle superfici pubblicato come servizio «DsmAgea2008». Grazie.

(Da togliere «non commerciale» se non è così.)

**Laser nazionale** (l'autore ha detto che lo scarica lui): https://sim.mase.gov.it/pst/ → «Cerca prodotti» → disegna l'area (sud 44.052, ovest 12.553, nord
44.070, est 12.582) → LiDAR 1x1: DSM First, DSM Last, DTM → carrello → scarica lo zip. Poi lo zip a un agente: va ridotto
alla forma di `altezze.json.gz`, come fa `scripts/istantanea_regione.py`.

## 5. Aggiunta: i dati aperti del Comune (30 dicembre, dopo il sì dell'autore)

Flusso `Comune Rimini`, tre lavori finiti bene al primo colpo: 5.557 edifici, 72 monumenti e chiese, 30 parchi, rotonde e
percorsi. CC BY 4.0 dichiarata dalla piattaforma insieme per insieme. Foglio: `(file di lavoro)`.

- Edifici pubblicati 0,91 m a est e 1,79 m a nord del catasto; rimessi a posto, metà degli spigoli entro mezzo metro.
- In comune con OpenStreetMap il 70% della superficie, col DBTR il 71% (DBTR con OpenStreetMap: 80%). 429 isolati di
  OpenStreetMap divisi in 2.534 case (il DBTR ne divide 498 in 2.850, contate allo stesso modo).
- 181 edifici da 30 m² in su li ha solo il Comune: 12 sono muri lunghi e sottili, 2,6 km in tutto (mura e muri del canale).
  Dei primi otto guardati sull'ortofoto, sei sono muri, uno è una copertura sportiva, uno è un cortile oggi scoperto.
- 18 edifici che OpenStreetMap e il DBTR hanno, il Comune no.
- Monumenti: una trentina su 72 non ha un nome nella mappa (contati a occhio sull'elenco, non con una regola).
- Parchi: OpenStreetMap li ha già tutti; i contorni si sovrappongono dal 60 al 94%.

Non verificato: se monumenti e parchi abbiano lo stesso spostamento degli edifici; a che data sono aggiornate le righe (la
piattaforma dice solo quando è stata toccata la scheda: dicembre 2024 per edifici e parchi, novembre 2025 per i monumenti);
le altre 173 forme che ha solo il Comune.
