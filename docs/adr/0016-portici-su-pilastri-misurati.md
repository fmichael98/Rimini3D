# 0016 — I portici su pilastri, misurati

**Stato**: accettata.

## Contesto

I palazzi del dopoguerra in fondo al corso stanno su pilastri con una trave
piatta. La mappa ne dà solo il percorso (`tunnel=building_passage`, a volte
`covered=colonnade`): il gioco apriva il piano terra, ma i piani di sopra
restavano sospesi o su pilastri tutti uguali. Le facciate ad archi
(`ArcadeFront`) chiedono archi; i muri misurati (`SeenWalls`) partivano da terra.

## Decisione

- Un tipo del dominio, `Colonnade`, dentro i muri misurati di una casa. Da lì
  vengono **sia il disegno sia ciò che ferma e regge**: pilastri, pareti di
  fondo, ringhiere, pavimento, gradini. Non possono dire due cose diverse.
- Le quote si prendono da un piano scritto sul mare (`piano`) quando più case
  dividono lo stesso portico: travi e soffitti si incontrano.
- Un capo aperto segue il fianco vero della casa, che dentro un isolato può
  essere sghembo: supporlo a squadra lasciava un ostacolo che non si vedeva.
- Dove nessuno ha misurato, un percorso coperto che corre **lungo un fronte**
  mette i pilastri da sé; uno che attraversa l'edificio resta un androne.

## Conseguenze

- Nei portici si entra fra ogni coppia di pilastri; lo provano i test sui
  dati veri che ci camminano dentro.
- Un pavimento in piano può restare sotto il suolo di qualche centimetro dove
  la piazza sale (fino a 20 cm nell'angolo interno del largo): lì si cammina
  sul suolo, che è disegnato.
- I balconi si vedono e non si percorrono.
