// Rimini sul web: la città preparata da `rimini-tools web`, da girare a piedi
// nel browser. Niente da installare: three.js disegna, questa pagina fa il resto.
//
// Le regole del camminare non si inventano qui: i numeri arrivano dal gioco
// (`citta.json`, voce "passo") e gli urti ricalcano il nucleo: `spingi` è
// `City::push_out`, `ferma` è `Reach::stops`, `sostegno` è `City::support`,
// `passo` e `appoggia` sono `Walker::step` e `Walker::stand`. Ferma solo ciò
// che è disegnato: sotto un arco si passa, un gradino si sale, su un
// pavimento si sta (docs/adr/0011). Se cambia là, va cambiato anche qui.
//
// Convenzioni, le stesse del gioco: la pianta è (est, nord) in metri; il mondo
// è (est, su, sud); direzione 0 = nord, positiva = verso ovest.

import * as THREE from './lib/three.module.js';

const $ = (id) => document.getElementById(id);
const richieste = new URLSearchParams(location.search);
// I file della pagina, per indirizzo intero: senza nome e password, anche se qualcuno li ha scritti nella barra.
const qui = (percorso) => {
  const indirizzo = new URL(percorso, document.baseURI);
  indirizzo.username = '';
  indirizzo.password = '';
  return indirizzo.href;
};
const tocco = matchMedia('(pointer: coarse)').matches;
// Ciò che il visitatore ha scelto resta nel suo browser, dove si può (non sempre: si prova e basta).
const ricordo = {
  leggi(chiave) {
    try {
      return localStorage.getItem(`rimini-${chiave}`);
    } catch {
      return null;
    }
  },
  scrivi(chiave, valore) {
    try {
      localStorage.setItem(`rimini-${chiave}`, valore);
    } catch {
      // Senza memoria la scelta vale fino alla prossima apertura.
    }
  },
};
// Qualità "leggera" per telefoni e schede deboli: immagini piccole, niente rilievi.
const scelta = richieste.get('q') ?? ricordo.leggi('qualita');
const leggera = scelta ? scelta === 'leggera' : tocco;
// `?prova`: niente ciclo di disegno, un fotogramma alla volta su richiesta (per i controlli).
const prova = richieste.has('prova');
document.body.classList.toggle('tocco', tocco);

// Superfici che fanno da pavimento (non fanno ombra), finiture appoggiate ai
// muri (vincono sul muro quando sono alla stessa profondità), cose minute e
// verde (da lontano non si disegnano).
const FONDI = new Set(['asphalt', 'sett', 'slabs', 'cubes', 'porphyry', 'porphyry_pointed', 'flagstone', 'sawn_slabs', 'split_slabs', 'two_tone_cubes', 'limestone', 'granite', 'concrete', 'grating', 'pebbles', 'gravel', 'track', 'grass', 'water', 'shallows']);
const FINITURE = new Set(['window', 'shutter', 'door', 'glass', 'stains', 'lettering', 'lit_lettering']);
const MINUTE = new Set(['window', 'shutter', 'door', 'glass', 'metal', 'wood', 'lettering', 'lit_lettering', 'board', 'lit_board']);
// Veli stesi su altro: non fanno ombra e non fermano lo sguardo.
const VELI = new Set(['stains', 'shallows', 'lettering', 'lit_lettering']);
// Le insegne con una lampada dentro: di notte fanno luce col colore che hanno di giorno.
const LUMINOSE = new Set(['lit_lettering', 'lit_board']);
// La luce di giorno, tarata sulle fotografie (docs/STRUMENTI.md, «La luce dell'anteprima»): sole, e nell'ombra ciò che
// scende dal cielo (`volta`) e ciò che rimandano muri e lastricati al sole (`rimando`). La qualità leggera non ha
// riflessi: il loro velo chiaro, che schiarisce e rinfresca soprattutto le ombre, glielo dà `velo`.
const GIORNO = leggera
  ? { sole: 0xfffaf4, forza: 3.6, cielo: 0xd9e8ff, volta: 0.76, suolo: 0xe8dccb, rimando: 0.44, velo: [0.034, 0.042, 0.06] }
  : { sole: 0xfffaf4, forza: 3.6, cielo: 0xd9e8ff, volta: 0.55, suolo: 0xecdfcc, rimando: 0.32, velo: [0, 0, 0] };
// Ciò che specchia il cielo davvero; il resto (pietra, intonaco, legno) ne prende un velo.
const SPECCHI = new Set(['window', 'glass', 'water', 'shallows', 'metal']);
const VERDE = new Set(['foliage', 'fronds', 'bark', 'pale_bark']);
// `fronde`: fin dove una chioma si disegna col modello da vicino.
const VISTA = leggera ? { minute: 230, verde: 420, fronde: 28, nebbia: [40, 1500] } : { minute: 460, verde: 900, fronde: 80, nebbia: [60, 2600] };
// Metri dal centro al bordo della minimappa.
const RAGGIO_MAPPA = 130;

// `terra`: quota (sul mare) di ciò che regge i piedi, suolo o pavimento; `quota`: i piedi sopra di esso;
// `ritardo`: quanto manca agli occhi per raggiungere i piedi dopo un gradino.
const occhio = { x: 0, y: 0, terra: 0, quota: 0, ritardo: 0, pavimento: false, direzione: 0, sguardo: 0, vx: 0, vy: 0, salita: 0, volo: false };
const comandi = { tasti: new Set(), avanti: 0, lato: 0, su: 0, veloce: false };

// ------------------------------------------------------------------ attesa

function stato(testo, parte) {
  $('stato').textContent = testo;
  if (parte !== undefined) $('barra').firstElementChild.style.width = `${Math.round(Math.min(parte, 1) * 100)}%`;
}

function guasto(errore) {
  console.error(errore);
  $('attesa').classList.add('errore');
  $('attesa').style.display = 'flex';
  stato(`Qualcosa non va: ${errore.message ?? errore}`);
}

// Il blocco binario della città: arriva strizzato (gzip) e a pezzi, qui torna intero.
async function scarica(cartella, blocco, avanza) {
  if (typeof DecompressionStream === 'undefined') throw new Error('questo browser è troppo vecchio per aprire la città');
  const attesi = blocco.parti.reduce((somma, parte) => somma + parte.byte, 0);
  const strizzato = new Uint8Array(attesi);
  let letti = 0;
  for (const parte of blocco.parti) {
    const risposta = await fetch(qui(`${cartella}/${parte.file}`));
    if (!risposta.ok) throw new Error(`${parte.file} non si scarica (${risposta.status})`);
    const inizio = letti;
    const metti = (pezzo) => {
      if (letti + pezzo.length > inizio + parte.byte) throw new Error(`${parte.file} è più lungo del previsto`);
      strizzato.set(pezzo, letti);
      letti += pezzo.length;
      avanza(letti / attesi);
    };
    if (risposta.body) {
      const lettore = risposta.body.getReader();
      for (;;) {
        const { done, value } = await lettore.read();
        if (done) break;
        metti(value);
      }
    } else {
      metti(new Uint8Array(await risposta.arrayBuffer()));
    }
    if (letti !== inizio + parte.byte) throw new Error(`${parte.file} è arrivato a metà`);
  }
  const aperto = await new Response(new Blob([strizzato]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
  if (aperto.byteLength !== blocco.byte) throw new Error(`la città è arrivata rovinata (${aperto.byteLength} byte su ${blocco.byte})`);
  return aperto;
}

async function immagine(indirizzo, colori, finezza) {
  // Le immagini si chiedono come ogni altra parte della pagina: così le accompagna la password
  // del sito, se ce n'è una, e non importa da dove il server le fa arrivare.
  const risposta = await fetch(qui(indirizzo));
  if (!risposta.ok) throw new Error(`manca ${indirizzo}`);
  const pezzo = await risposta.blob();
  let figura;
  try {
    figura = new THREE.Texture(await createImageBitmap(pezzo, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' }));
  } catch {
    // I browser più vecchi: la stessa immagine, per la via lunga.
    const locale = URL.createObjectURL(pezzo);
    try {
      const disegno = new Image();
      disegno.src = locale;
      await disegno.decode();
      figura = new THREE.Texture(disegno);
    } catch {
      throw new Error(`${indirizzo} non si apre`);
    } finally {
      URL.revokeObjectURL(locale);
    }
  }
  figura.wrapS = figura.wrapT = THREE.RepeatWrapping;
  // Come nel gioco: v cresce verso il basso, la prima riga dell'immagine sta in alto.
  figura.flipY = false;
  figura.anisotropy = finezza;
  if (colori) figura.colorSpace = THREE.SRGBColorSpace;
  figura.needsUpdate = true;
  return figura;
}

// Dove una superficie bucata ha materia e dove no: un'immagine grigia con la grande a sinistra e le sue copie
// sempre più piccole in colonna accanto. Le copie arrivano già fatte (`save_holes`): quelle del browser
// farebbero una media, e da lontano gli aghi dei pini sparirebbero.
async function ritaglio(indirizzo, finezza) {
  const figura = await immagine(indirizzo, false, finezza);
  const intera = figura.image;
  const lato = intera.height;
  figura.mipmaps = [];
  for (let misura = lato, x = 0, y = 0; misura >= 1; misura /= 2) {
    const copia = Object.assign(document.createElement('canvas'), { width: misura, height: misura });
    copia.getContext('2d').drawImage(intera, x, y, misura, misura, 0, 0, misura, misura);
    figura.mipmaps.push(copia);
    if (x > 0) y += misura;
    x = lato;
  }
  figura.image = figura.mipmaps[0];
  figura.generateMipmaps = false;
  return figura;
}

// ------------------------------------------------------------------ la notte
//
// Dove stanno le luci, di che colore e fin dove arrivano è scritto nella mappa (`citta.json`, voce "luci"); qui c'è
// solo come si vedono (docs/adr/0020). Oltre mille lampioni come luci vere non li regge nessun telefono: ciò che
// illuminano è già calcolato, in un'immagine della città vista dall'alto (`notte-1-….bin`, chiesta solo a chi
// accende la notte), e ogni punto disegnato la interroga una volta sola. I fari dei monumenti sono pochi e si
// calcolano uno per uno, ma solo vicino a loro. Di giorno di tutto questo negli shader non c'è niente.

const FARI = 16;
// Tarati misurando le catture contro la fotografia notturna dell'Arco, non a occhio.
const NOTTE = {
  zenit: 0x252c70,
  orizzonte: 0x1c4189,
  terra: 0x05070d,
  ambiente: 1.2, // la luce del cielo, che di notte è il solo a farla dove non arriva nessun lampione
  lampioni: 6.5,
  fari: 3,
  bagliore: 0.34, // ciò che ne resta in giro, a decine di metri
  rimbalzo: 0.022, // la parte di un faro che i muri rimandano attorno
  finestre: [0.16, 0.45], // quante sono accese: nelle case, nei vetri di negozi e portici
  insegne: 0.95, // quanto è forte la luce di un'insegna, per il suo colore
};

const LUCE_NOTTURNA = {
  prima: /* glsl */ `
    #ifdef NOTTE
      uniform sampler2D uPianta;   // forza (radice), da che parte viene (est, sud), quota
      uniform vec4 uRiquadro;      // ovest, sud, larghezza, altezza
      uniform vec2 uQuote;         // la più bassa, quanto è più alta la più alta
      uniform vec3 uLampada;
      uniform int uQuanti;
      uniform vec4 uVicino;        // centro e raggio di ciò che i fari illuminano
      uniform vec4 uPosto[ ${FARI} ];  // dov'è, fin dove arriva
      uniform vec4 uVerso[ ${FARI} ];  // dove guarda, coseno del mezzo cono
      uniform vec3 uColore[ ${FARI} ];
      #ifdef FINESTRE
        varying float vAccesa;
        varying float vAlta;
      #endif

      vec3 lampioni( vec3 posto, vec3 verso ) {
        // Un muro chiede al suolo che ha davanti, non a quello che ha sotto.
        vec2 scarto = verso.xz * 0.9;
        vec2 pianta = vec2( posto.x + scarto.x, - posto.z - scarto.y );
        vec2 punto = ( pianta - uRiquadro.xy ) / uRiquadro.zw;
        vec4 letto = textureLod( uPianta, punto, 0.0 );
        float forza = letto.r * letto.r;
        // Il bagliore: la stessa immagine sfocata su una trentina di metri è la luce che gira fra muri, selciato e
        // aria. Senza, il mezzo di una piazza larga e il prato dell'Arco sarebbero neri, e nelle foto non lo sono.
        float intorno = textureLod( uPianta, punto, 4.6 ).r;
        vec3 bagliore = uLampada * intorno * intorno * ( verso.y > 0.0 ? 1.0 : 0.75 ) * ${NOTTE.bagliore.toFixed(2)};
        if ( forza < 0.0005 ) return bagliore;
        vec2 lato = ( letto.gb * 255.0 - 128.0 ) / 127.0;
        float su = sqrt( max( 1.0 - dot( lato, lato ), 0.02 ) );
        // La direzione è scritta come se ogni lampada fosse a quattro metri e mezzo: quanto è lontana si ricava così.
        vec2 lontana = lato * ( 4.5 / su );
        float quadra = dot( lontana, lontana ) + 20.25;
        vec3 via = vec3( lontana.x + scarto.x, uQuote.x + letto.a * uQuote.y - posto.y, lontana.y + scarto.y );
        float resta = max( dot( via, via ), 1.2 );
        via /= sqrt( resta );
        // Un lampione ha il suo cappello: in su ne va poca.
        float cappello = mix( 0.1, 1.0, smoothstep( - 0.85, 0.1, via.y ) );
        float diretta = max( dot( verso, via ), 0.0 ) * quadra / resta * cappello;
        // Il resto è la luce che la strada rimanda, anche sotto i portici e le gronde. Non sui tetti: la pianta è una
        // sola, e il tetto di un portico illuminato sta sopra la luce, non dentro.
        // E un muro ne prende sempre meno salendo.
        float sopra = max( posto.y - uQuote.x - letto.a * uQuote.y, 0.0 );
        float tetto = max( verso.y, 0.0 ) * smoothstep( 0.5, 2.0, sopra );
        float rimandata = 0.28 * ( 1.0 - tetto ) / ( 1.0 + sopra * sopra / 196.0 );
        return bagliore + uLampada * forza * ( min( diretta, 3.5 ) + rimandata );
      }

      vec3 fari( vec3 posto, vec3 verso ) {
        vec3 somma = vec3( 0.0 );
        if ( distance( posto, uVicino.xyz ) > uVicino.w ) return somma;
        for ( int i = 0; i < ${FARI}; i ++ ) {
          if ( i >= uQuanti ) break;
          vec3 via = uPosto[ i ].xyz - posto;
          float lunga = length( via );
          via /= max( lunga, 0.05 );
          float cono = smoothstep( uVerso[ i ].w, mix( uVerso[ i ].w, 1.0, 0.7 ), - dot( via, uVerso[ i ].xyz ) );
          float parte = min( lunga / uPosto[ i ].w, 1.0 );
          float resta = ( 1.0 - parte * parte ) / ( 1.0 + 9.0 * parte * parte );
          // Un muro illuminato rimanda luce al prato e al selciato che ha davanti, dovunque guardi il faro.
          somma += uColore[ i ] * resta * ( cono * max( dot( verso, via ), 0.0 ) + ${NOTTE.rimbalzo.toFixed(3)} );
        }
        return somma;
      }
    #endif`,
  // Dietro una vetrina c'è una stanza buia: di suo il vetro non rimanda luce, giorno e notte, o resterebbe bianco.
  vetri: /* glsl */ `
    #ifdef FINESTRE
      float lanterna = FINESTRE > 1 ? step( 0.3, vColor.r - vColor.b ) : 0.0;
      if ( FINESTRE > 1 ) diffuseColor.rgb *= mix( 0.07, 1.0, lanterna );
    #endif`,
  poi: /* glsl */ `
    #ifdef NOTTE
      vec3 qui = cameraPosition - ( vec4( vViewPosition, 0.0 ) * viewMatrix ).xyz;
      vec3 girata = inverseTransformDirection( normal, viewMatrix );
      reflectedLight.indirectDiffuse += diffuseColor.rgb * ( lampioni( qui, girata ) + fari( qui, girata ) );
      #ifdef LUMINOSA
        totalEmissiveRadiance += diffuseColor.rgb * ${NOTTE.insegne.toFixed(2)};
      #endif
      #ifdef FINESTRE
        // Accesi sono i vetri, non il telaio: nell'immagine di una finestra i vetri sono la parte scura.
        float vetro = FINESTRE > 1 ? 1.0 : 1.0 - smoothstep( 0.05, 0.3, dot( texture2D( map, vMapUv ).rgb, vec3( 0.333 ) ) );
        vec3 interno = vAccesa < 0.4 ? vec3( 1.0, 0.62, 0.26 ) : vAccesa < 0.75 ? vec3( 1.0, 0.78, 0.48 ) : vec3( 0.72, 0.95, 0.82 );
        // In un negozio la luce è bianca e calda. Una vetrina è grande: con la forza di una finestra abbaglierebbe.
        if ( FINESTRE > 1 ) interno = mix( vec3( 1.0, 0.72, 0.42 ), vec3( 1.0, 0.9, 0.74 ), fract( vAccesa * 13.0 ) );
        float quanta = ( 0.35 + 0.65 * fract( vAccesa * 37.0 ) ) * ( FINESTRE > 1 ? 0.42 : 0.9 ) * mix( 0.35, 1.0, vAlta * vAlta );
        totalEmissiveRadiance += interno * vetro * step( 0.02, vAccesa ) * quanta;
        #if FINESTRE > 1
          // Il vetro giallo è quello delle lanterne: loro sono accese sempre.
          totalEmissiveRadiance = mix( totalEmissiveRadiance, vColor.rgb * 1.6, lanterna );
        #endif
      #endif
    #endif`,
};

// Prepara un materiale alla notte: finché nessuno l'accende (`defines.NOTTE`) il suo shader è quello di sempre.
function allaNotte(fatto, nome, uniformi) {
  const prima = fatto.onBeforeCompile;
  fatto.defines = { ...fatto.defines };
  if (nome === 'window') fatto.defines.FINESTRE = 1;
  if (nome === 'glass') fatto.defines.FINESTRE = 2;
  if (LUMINOSE.has(nome)) fatto.defines.LUMINOSA = 1;
  fatto.onBeforeCompile = (programma, pittore) => {
    prima.call(fatto, programma, pittore);
    Object.assign(programma.uniforms, uniformi);
    programma.vertexShader = programma.vertexShader
      .replace('#include <common>', `#include <common>
        #if defined( NOTTE ) && defined( FINESTRE )
          attribute vec2 accesa;
          varying float vAccesa;
          varying float vAlta;
        #endif`)
      .replace('#include <begin_vertex>', `#include <begin_vertex>
        #if defined( NOTTE ) && defined( FINESTRE )
          vAccesa = accesa.x;
          vAlta = accesa.y;
        #endif`);
    programma.fragmentShader = programma.fragmentShader
      .replace('void main() {', `${LUCE_NOTTURNA.prima}\nvoid main() {`)
      .replace('#include <color_fragment>', `#include <color_fragment>\n${LUCE_NOTTURNA.vetri}`)
      .replace('#include <lights_fragment_end>', `#include <lights_fragment_end>\n${LUCE_NOTTURNA.poi}`);
  };
  // three.js riconosce un programma dal testo di `onBeforeCompile`, che qui è lo stesso per tutti.
  const suo = fatto.customProgramCacheKey();
  fatto.customProgramCacheKey = () => suo;
  return fatto;
}

// Quali finestre sono accese: un numero per ognuna (0 = spenta), lo stesso sui suoi quattro angoli. Lo decide il
// posto in cui sta, così la stessa finestra è accesa ogni sera e su ogni telefono. Nessuno le ha viste: è resa.
function finestreAccese(m, dati, quante) {
  const triangoli = m.indici16 ? new Uint16Array(dati, m.triangoli, m.indici) : new Uint32Array(dati, m.triangoli, m.indici);
  const posizioni = m.compatte ? new Uint16Array(dati, m.posizioni, m.vertici * 3) : new Float32Array(dati, m.posizioni, m.vertici * 3);
  const vero = (i, asse) => (m.compatte ? m.da[asse] + (posizioni[i * 3 + asse] / 65535) * m.lato[asse] : posizioni[i * 3 + asse]);
  // Per ogni angolo: quale luce ha dentro (0 = spenta), e se sta in alto: le lampade di una stanza stanno al soffitto.
  const accese = new Uint8Array(m.vertici * 2);
  // I triangoli di una finestra sono di fila e hanno angoli in comune.
  for (let inizio = 0; inizio < triangoli.length; ) {
    const suoi = new Set(triangoli.subarray(inizio, inizio + 3));
    let fine = inizio + 3;
    while (fine < triangoli.length && (suoi.has(triangoli[fine]) || suoi.has(triangoli[fine + 1]) || suoi.has(triangoli[fine + 2]))) {
      for (let k = 0; k < 3; k++) suoi.add(triangoli[fine + k]);
      fine += 3;
    }
    const primo = triangoli[inizio];
    // Le ante di una stessa finestra (a meno di un metro e mezzo) si accendono insieme.
    const cella = [Math.floor(vero(primo, 0) / 1.6), Math.floor(vero(primo, 1) / 2.2), Math.floor(vero(primo, 2) / 1.6)];
    let seme = (Math.imul(cella[0], 73856093) ^ Math.imul(cella[1], 19349663) ^ Math.imul(cella[2], 83492791)) >>> 0;
    seme = Math.imul(seme ^ (seme >>> 15), 0x2c1b3c6d);
    seme = Math.imul(seme ^ (seme >>> 12), 0x297a2d39);
    seme = (seme ^ (seme >>> 15)) >>> 0;
    if ((seme % 1000) / 1000 < quante) {
      const quale = 6 + ((seme >>> 10) % 250);
      const alti = [...suoi].map((angolo) => vero(angolo, 1));
      const [basso, cima] = [Math.min(...alti), Math.max(...alti)];
      for (const angolo of suoi) {
        accese[angolo * 2] = quale;
        accese[angolo * 2 + 1] = vero(angolo, 1) > (basso + cima) / 2 ? 255 : 0;
      }
    }
    inizio = fine;
  }
  return new THREE.BufferAttribute(accese, 2, true);
}

// Gli aloni: un punto luminoso dove c'è una luce, nascosto da ciò che ha davanti. Una chiamata sola per tutti.
function aloni(luci, uniformi) {
  const forma = new THREE.BufferGeometry();
  forma.setAttribute('position', new THREE.BufferAttribute(Float32Array.from(luci.flatMap((l) => l.posto)), 3));
  forma.setAttribute('color', new THREE.BufferAttribute(Float32Array.from(luci.flatMap((l) => l.colore.toArray())), 3));
  forma.setAttribute('largo', new THREE.BufferAttribute(Float32Array.from(luci.map((l) => (l.tipo === 'faro' ? 0.5 : 2.4))), 1));
  const punti = new THREE.Points(forma, new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    uniforms: { uAltezza: uniformi.uAltezza },
    vertexShader: /* glsl */ `
      attribute float largo;
      attribute vec3 color;
      uniform float uAltezza;
      varying vec3 vColore;
      void main() {
        vec4 visto = modelViewMatrix * vec4( position, 1.0 );
        gl_Position = projectionMatrix * visto;
        float lontano = max( - visto.z, 0.3 );
        float misura = largo * projectionMatrix[ 1 ][ 1 ] * 0.5 * uAltezza / lontano;
        // Da lontano resta un puntino, sempre più fioco.
        gl_PointSize = clamp( misura, 2.5, 220.0 );
        vColore = color * min( 1.0, 0.25 + misura / 3.0 ) * exp( - lontano * 0.0016 );
      }`,
    fragmentShader: /* glsl */ `
      varying vec3 vColore;
      void main() {
        float fuori = length( gl_PointCoord - 0.5 ) * 2.0;
        if ( fuori > 1.0 ) discard;
        float cuore = smoothstep( 0.2, 0.06, fuori );
        float alone = pow( 1.0 - fuori, 2.6 ) * 0.42;
        gl_FragColor = vec4( mix( vColore, vec3( 1.0, 0.97, 0.9 ), cuore ) * ( cuore + alone ), 1.0 );
        #include <colorspace_fragment>
      }`,
  }));
  punti.frustumCulled = false;
  punti.renderOrder = 1001;
  return punti;
}

// I lampioni che nessuno ha visto (`da`: "stimato") di giorno non si disegnano: di notte hanno un palo sottile, o la
// loro luce starebbe per aria. Quelli della mappa sono già nella città.
function paliDiNotte(luci) {
  const stimati = luci.filter((l) => l.tipo === 'lampione' && l.stimato);
  const forma = new THREE.CylinderGeometry(0.06, 0.1, 1, 6).translate(0, -0.5, 0);
  const pali = new THREE.InstancedMesh(forma, new THREE.MeshBasicMaterial({ color: 0x0b0d14 }), Math.max(stimati.length, 1));
  pali.count = stimati.length;
  stimati.forEach((l, i) => pali.setMatrixAt(i, new THREE.Matrix4().makeScale(1, l.alto, 1).setPosition(...l.posto)));
  pali.frustumCulled = false;
  return pali;
}

// Le luci della mappa, coi numeri che servono a disegnarle.
function leggiLuci(indice) {
  const { campi, valori } = indice.luci ?? { campi: [], valori: [] };
  const posto = Object.fromEntries(campi.map((campo, i) => [campo, i]));
  return valori.map((riga) => {
    const di = (campo) => riga[posto[campo]];
    const [gira, alza] = [((di('bussola') ?? 0) * Math.PI) / 180, ((di('alzo') ?? 0) * Math.PI) / 180];
    return {
      tipo: di('tipo'),
      stimato: di('da') === 'stimato',
      alto: di('alto'),
      posto: [di('x'), di('quota'), -di('y')],
      verso: [Math.sin(gira) * Math.cos(alza), Math.sin(alza), -Math.cos(gira) * Math.cos(alza)],
      cono: Math.cos((((di('apertura') ?? 180) / 2) * Math.PI) / 180),
      portata: di('portata'),
      colore: new THREE.Color(di('colore')),
    };
  });
}

// ------------------------------------------------------------------ l'acqua che specchia
//
// Di notte il ponte di Tiberio illuminato si specchia intero nel bacino: la scena si disegna una seconda volta, piccola,
// da sotto il pelo dell'acqua, e l'acqua ci guarda dentro. Costa solo a chi ha l'acqua davanti e vicina.

// A che distanza dall'acqua comincia, quanti punti ha l'immagine, fin dove si vedono le case capovolte.
const SPECCHIO = leggera ? { lontano: 120, largo: 320, fino: 180 } : { lontano: 170, largo: 960, fino: 450 };

const NELL_ACQUA = {
  prima: /* glsl */ `
    uniform sampler2D uSpecchiata;
    uniform mat4 uDaSotto;      // dal mondo all'immagine specchiata
    uniform vec2 uPelo;         // quota dell'acqua, quanto specchia (0: niente immagine)`,
  poi: /* glsl */ `
    if ( uPelo.y > 0.0 ) {
      vec3 punto = cameraPosition - ( vec4( vViewPosition, 0.0 ) * viewMatrix ).xyz;
      if ( abs( punto.y - uPelo.x ) < 0.25 ) {
        vec3 guarda = normalize( cameraPosition - punto );
        // Appena mossa: onde larghe e basse, ferme. Più in là si vedono di taglio e allungano i riflessi.
        vec2 onda = vec2( sin( punto.x * 1.7 + 2.3 * sin( punto.z * 0.6 ) ), sin( punto.z * 2.1 + 1.9 * sin( punto.x * 0.5 ) ) );
        vec4 dove = uDaSotto * vec4( punto + vec3( onda.x, 0.0, onda.y ) * 0.05, 1.0 );
        vec2 li = dove.xy / dove.w;
        vec3 specchiata = vec3( 0.0 );
        for ( int k = - 1; k <= 1; k ++ ) specchiata += texture2D( uSpecchiata, li + vec2( 0.0, float( k ) * 0.004 ) ).rgb / 3.0;
        // Guardata di taglio l'acqua è uno specchio, dall'alto lascia vedere il fondo.
        float quanto = mix( 0.1, 0.9, pow( 1.0 - clamp( guarda.y, 0.0, 1.0 ), 3.0 ) );
        outgoingLight = mix( outgoingLight, specchiata, quanto * uPelo.y );
      }
    }`,
};

function chiSpecchia(fatto, uniformi) {
  const prima = fatto.onBeforeCompile;
  fatto.onBeforeCompile = (programma, pittore) => {
    prima.call(fatto, programma, pittore);
    Object.assign(programma.uniforms, uniformi);
    programma.fragmentShader = programma.fragmentShader
      .replace('void main() {', `${NELL_ACQUA.prima}\nvoid main() {`)
      .replace('#include <opaque_fragment>', `${NELL_ACQUA.poi}\n#include <opaque_fragment>`);
  };
  const suo = fatto.customProgramCacheKey();
  fatto.customProgramCacheKey = () => `${suo} specchio`;
  return fatto;
}

// Chi disegna l'immagine specchiata. `pezzi` sono quelli della città: l'acqua sono le sue distese piatte e larghe.
function specchioDAcqua(pezzi, uniformi) {
  const acque = pezzi.filter(({ m, raggio }) => m.superficie === 'water' && m.lato[1] < 0.3 && raggio > 8);
  if (acque.length === 0) return () => {};
  const tela = new THREE.WebGLRenderTarget(SPECCHIO.largo, SPECCHIO.largo, { type: THREE.HalfFloatType });
  tela.texture.minFilter = THREE.LinearFilter;
  uniformi.uSpecchiata.value = tela.texture;
  const sotto = new THREE.PerspectiveCamera();
  const [campo, sfera, piano, taglio, angolo] = [new THREE.Frustum(), new THREE.Sphere(), new THREE.Plane(), new THREE.Vector4(), new THREE.Vector4()];
  const matrice = new THREE.Matrix4();
  const inSu = new THREE.Vector3(0, 1, 0);

  return (pittore, scena, camera, volta) => {
    uniformi.uPelo.value.y = 0;
    camera.updateMatrixWorld();
    campo.setFromProjectionMatrix(matrice.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    let [vicina, distanza] = [null, SPECCHIO.lontano];
    for (const acqua of acque) {
      const quota = acqua.m.da[1] + acqua.m.lato[1] / 2;
      sfera.center.set(acqua.cx, quota, acqua.cz);
      sfera.radius = acqua.raggio;
      const lontana = Math.max(0, sfera.center.distanceTo(camera.position) - acqua.raggio);
      if (lontana < distanza && camera.position.y > quota + 0.05 && campo.intersectsSphere(sfera)) [vicina, distanza] = [quota, lontana];
    }
    if (vicina === null) return;

    // La camera di sotto: la stessa, capovolta attorno al pelo dell'acqua.
    const davanti = camera.getWorldDirection(new THREE.Vector3());
    const suo = new THREE.Vector3(0, 1, 0).applyQuaternion(camera.quaternion);
    sotto.position.set(camera.position.x, 2 * vicina - camera.position.y, camera.position.z);
    sotto.up.set(suo.x, -suo.y, suo.z).negate();
    sotto.lookAt(sotto.position.x + davanti.x, sotto.position.y - davanti.y, sotto.position.z + davanti.z);
    sotto.projectionMatrix.copy(camera.projectionMatrix);
    sotto.updateMatrixWorld();
    uniformi.uDaSotto.value.set(0.5, 0, 0, 0.5, 0, 0.5, 0, 0.5, 0, 0, 0.5, 0.5, 0, 0, 0, 1).multiply(sotto.projectionMatrix).multiply(sotto.matrixWorldInverse);

    // Ciò che sta sotto l'acqua (il fondo, i piedi delle sponde) non si deve specchiare: il piano vicino della camera
    // si inclina fino al pelo (Lengyel, «Oblique View Frustum»).
    piano.setFromNormalAndCoplanarPoint(inSu, new THREE.Vector3(0, vicina, 0)).applyMatrix4(sotto.matrixWorldInverse);
    taglio.set(piano.normal.x, piano.normal.y, piano.normal.z, piano.constant);
    const p = sotto.projectionMatrix.elements;
    angolo.set((Math.sign(taglio.x) + p[8]) / p[0], (Math.sign(taglio.y) + p[9]) / p[5], -1, (1 + p[10]) / p[14]);
    taglio.multiplyScalar(2 / taglio.dot(angolo));
    [p[2], p[6], p[10], p[14]] = [taglio.x, taglio.y, taglio.z + 1, taglio.w];
    sotto.projectionMatrixInverse.copy(sotto.projectionMatrix).invert();

    const fuori = ({ cx, cz, raggio }) => Math.hypot(cx - camera.position.x, cz - camera.position.z) - raggio > SPECCHIO.fino;
    const nascosti = pezzi.filter((p) => p.pezzo.visible && (p.m.superficie === 'water' || fuori(p)));
    for (const { pezzo } of nascosti) pezzo.visible = false;
    volta.position.copy(sotto.position);
    const alta = uniformi.uAltezza.value;
    uniformi.uAltezza.value = SPECCHIO.largo;
    pittore.setRenderTarget(tela);
    pittore.clear();
    pittore.render(scena, sotto);
    pittore.setRenderTarget(null);
    uniformi.uAltezza.value = alta;
    volta.position.copy(camera.position);
    for (const { pezzo } of nascosti) pezzo.visible = true;
    // Verso il limite svanisce, o a un passo dall'altro l'acqua cambierebbe di colpo.
    uniformi.uPelo.value.set(vicina, Math.min(1, (SPECCHIO.lontano - distanza) / 40));
  };
}

// ------------------------------------------------------------------ il giorno
//
// Quanto cielo vede ogni punto della città e fin dove arriva l'ombra è già calcolato dallo strumento sulla geometria
// disegnata (`cielo-1-….bin`, docs/adr/0022): un'immagine vista dall'alto, come per i lampioni. Qui si legge: un vicolo
// è più scuro di una piazza, il piede di un muro più della gronda, sotto un portico entra solo la luce di lato. Vicino
// a chi guarda il sole lo ferma la mappa d'ombra, che vede anche le cornici; più in là, e con le ombre spente, la
// stessa immagine.

const LUCE_DIURNA = {
  prima: /* glsl */ `
    #ifndef NOTTE
      uniform sampler2D uCielo;   // cielo visto da terra, dal primo piano; altezza dell'ombra; soffitto
      uniform vec4 uSopra;        // ovest, sud, larghezza, altezza
      uniform vec3 uMisure;       // primo piano, ombra più alta, soffitto più alto (metri)
      uniform sampler2D uTerreno;
      uniform vec4 uCampo;
      uniform vec3 uVolta;        // la luce che scende dal cielo
      uniform vec3 uVelo;         // il riflesso del cielo dove i riflessi non ci sono
      uniform vec3 uRimando;      // quella che rimandano selciato e muri al sole
      uniform vec4 uOmbre;        // dove la mappa d'ombra fa da sé: centro, raggio, o niente

      // In ordine: cielo visto, quanto sole arriva, rimbalzo, quota sopra il suolo.
      vec4 giorno( vec3 posto, vec3 verso ) {
        vec2 pianta = vec2( posto.x, - posto.z );
        float suolo = textureLod( uTerreno, ( pianta - uCampo.xy ) / uCampo.zw, 0.0 ).r;
        // Banchine, acqua e campagna lontana stanno più in basso del terreno: contano come suolo.
        float alto = max( posto.y - suolo, 0.0 );
        // Un muro chiede al suolo che ha davanti, non a quello che ha sotto.
        vec2 punto = ( pianta + vec2( verso.x, - verso.z ) * 0.9 - uSopra.xy ) / uSopra.zw;
        vec4 letto = textureLod( uCielo, punto, 0.0 );
        vec4 intorno = textureLod( uCielo, punto, 3.0 );
        // Oltre l'orlo della città è campagna aperta.
        vec2 orlo = abs( punto - 0.5 );
        if ( max( orlo.x, orlo.y ) > 0.495 ) letto = intorno = vec4( 1.0, 1.0, 0.0, 0.0 );
        // Fra un quadrato coperto e uno scoperto il soffitto letto scende a zero: ci si passa piano, in un metro e mezzo.
        // Tagliato netto, il confine si vedeva sul lastricato: una linea a onde sotto portici e volte.
        float tetto = smoothstep( 0.0, 0.11, letto.a );
        float coperto = tetto * step( alto, letto.a * uMisure.z + 0.3 * ( 1.0 - tetto ) );
        float visto = mix( letto.r, letto.g, clamp( alto / uMisure.x, 0.0, 1.0 ) );
        visto = mix( visto, 1.0, smoothstep( uMisure.x, 22.0, alto ) );
        visto = mix( visto, letto.r, coperto );
        // Sotto un tetto la luce che entra di lato rimbalza più volte.
        visto = mix( visto, min( visto * 2.2 + 0.2, 1.0 ), coperto );
        // Fra due muri vicini la luce passa dall'uno all'altro: un vicolo è in penombra, non al buio.
        visto = mix( 0.28, 1.0, visto );
        // Metà del cielo a un muro la toglie il muro stesso: quella è già nel suo verso.
        visto = min( visto * mix( 1.9, 1.0, abs( verso.y ) ), 1.0 );
        float sole = smoothstep( 0.0, 1.5, alto + 1.5 - letto.b * uMisure.y );
        float dentro = 1.0 - smoothstep( uOmbre.w * 0.86, uOmbre.w * 0.97, distance( posto.xz, uOmbre.xy ) );
        sole = max( sole, dentro * step( 1.0, uOmbre.w ) );
        // Attorno: quanto suolo prende il sole, in una quindicina di metri.
        float acceso = 1.0 - smoothstep( 0.0, 9.0, intorno.b * uMisure.y );
        float rimbalzo = ( 0.45 + 0.55 * acceso ) * mix( 1.0, min( letto.r * 3.0 + 0.35, 1.0 ), tetto );
        return vec4( visto, sole, rimbalzo, alto );
      }
    #endif`,
  // Un vetro è scuro dentro e fuori specchia: il cielo se si guarda in su, le case di fronte se no.
  vetri: /* glsl */ `
    #if ! defined( NOTTE ) && defined( FINESTRE ) && FINESTRE > 1
      vec3 specchiato = reflect( normalize( dove - cameraPosition ), girato );
      float quantoCielo = smoothstep( -0.05, 0.45, specchiato.y ) * mix( 0.35, 1.0, delGiorno.x );
      float obliquo = 1.0 - abs( dot( normalize( dove - cameraPosition ), girato ) );
      totalEmissiveRadiance += mix( vec3( 0.07, 0.065, 0.06 ), vec3( 0.32, 0.5, 0.78 ), quantoCielo ) * ( 0.34 + 0.6 * obliquo * obliquo * obliquo ) * ( 1.0 - lanterna );
    #endif`,
  sole: /* glsl */ `
    #ifndef NOTTE
      vec3 dove = cameraPosition - ( vec4( vViewPosition, 0.0 ) * viewMatrix ).xyz;
      vec3 girato = inverseTransformDirection( normal, viewMatrix );
      vec4 delGiorno = giorno( dove, girato );
    #endif`,
  ombra: /* glsl */ `
    #ifndef NOTTE
      float insu = girato.y * 0.5 + 0.5;
      // Lo scuro dove un muro tocca terra: lì la strada e il muro si tolgono la luce a vicenda.
      float contatto = mix( mix( 0.62, 1.0, smoothstep( 0.0, 1.1, delGiorno.w ) ), 1.0, smoothstep( 0.4, 0.8, abs( girato.y ) ) );
      irradiance = uVolta * insu * delGiorno.x * contatto + uRimando * ( 1.0 - 0.6 * insu ) * delGiorno.z * contatto;
      reflectedLight.indirectDiffuse += uVelo * delGiorno.x * ( 0.5 + 0.9 * pow( 1.0 - abs( dot( normal, normalize( vViewPosition ) ) ), 3.0 ) );
    #endif`,
};

// Aggiunge a un materiale la luce del giorno: sta dopo le altre funzioni che toccano gli shader e non sa niente di loro.
function alGiorno(fatto, specchio, uniformi) {
  const prima = fatto.onBeforeCompile;
  const chi = fatto.customProgramCacheKey();
  fatto.onBeforeCompile = (programma, pittore) => {
    prima.call(fatto, programma, pittore);
    Object.assign(programma.uniforms, uniformi);
    programma.vertexShader = programma.vertexShader.replace('#include <beginnormal_vertex>', `#include <beginnormal_vertex>
      #ifndef USE_BATCHING
        // Le posizioni sono compresse nel loro riquadro, le normali no: senza tenerne conto i tetti prendevano la luce di
        // una falda che non è la loro.
        objectNormal *= vec3( length( modelMatrix[ 0 ] ), length( modelMatrix[ 1 ] ), length( modelMatrix[ 2 ] ) );
      #endif`);
    const luci = THREE.ShaderChunk.lights_fragment_begin.replace('getDirectionalLightInfo( directionalLight, directLight );', `getDirectionalLightInfo( directionalLight, directLight );
      #ifndef NOTTE
        directLight.color *= delGiorno.y;
      #endif`);
    programma.fragmentShader = programma.fragmentShader
      .replace('void main() {', `${LUCE_DIURNA.prima}\nvoid main() {`)
      .replace('#include <lights_fragment_begin>', `${LUCE_DIURNA.sole}\n${LUCE_DIURNA.vetri}\n${luci}\n${LUCE_DIURNA.ombra}`);
    // Sotto un tetto il cielo non si specchia (negli specchi veri sì: vetri e acqua lo prendono da lontano).
    if (!specchio) {
      programma.fragmentShader = programma.fragmentShader.replace('#include <lights_fragment_end>', `
        #if ! defined( NOTTE ) && defined( RE_IndirectSpecular )
          radiance *= delGiorno.x;
        #endif
        #include <lights_fragment_end>`);
    }
  };
  fatto.customProgramCacheKey = () => `giorno${specchio}${chi}`;
  return fatto;
}

// Le immagini della pianta viaggiano a strati (prima tutti i primi valori, poi tutti i secondi…): pesano un terzo di meno.
// La scheda video le vuole coi quattro valori vicini. Una città scritta prima li ha già così.
function rimettiInsieme(byte, voce) {
  if (!voce.a_strati) return byte;
  const punti = byte.length / 4;
  const insieme = new Uint8Array(byte.length);
  for (let strato = 0; strato < 4; strato += 1)
    for (let i = 0; i < punti; i += 1) insieme[i * 4 + strato] = byte[strato * punti + i];
  return insieme;
}

// L'immagine del cielo visto e il reticolo del terreno, per gli shader. Senza (una città scritta da uno strumento più
// vecchio) tutto è all'aperto e in pianura, come prima.
async function preparaGiorno(indice, dati, scarica) {
  const c = indice.cielo;
  const punti = c ? rimettiInsieme(new Uint8Array(await scarica(c)), c) : new Uint8Array([255, 255, 0, 0]);
  const sopra = new THREE.DataTexture(punti, c?.colonne ?? 1, c?.righe ?? 1, THREE.RGBAFormat);
  sopra.magFilter = THREE.LinearFilter;
  // Si chiede sempre una copia precisa, mai a metà fra due: metà letture.
  sopra.minFilter = THREE.LinearMipmapNearestFilter;
  sopra.generateMipmaps = true;
  const t = indice.terreno;
  const quote = t ? new Float32Array(dati, t.da, t.colonne * t.righe) : new Float32Array(1);
  const terra = new THREE.DataTexture(Uint16Array.from(quote, THREE.DataUtils.toHalfFloat), t?.colonne ?? 1, t?.righe ?? 1, THREE.RedFormat, THREE.HalfFloatType);
  terra.magFilter = terra.minFilter = THREE.LinearFilter;
  for (const figura of [sopra, terra]) figura.needsUpdate = true;
  // I nodi del terreno stanno negli angoli delle celle, i punti di un'immagine nel mezzo.
  const mezzo = t ? t.lato / 2 : 0;
  return {
    uCielo: { value: sopra },
    uSopra: { value: c ? new THREE.Vector4(c.x, c.y, c.colonne * c.lato, c.righe * c.lato) : new THREE.Vector4(0, 0, 1, 1) },
    uMisure: { value: new THREE.Vector3(c?.primo_piano ?? 7, c?.ombra_fino_a ?? 32, c?.soffitto_fino_a ?? 25.5) },
    uTerreno: { value: terra },
    uCampo: { value: t ? new THREE.Vector4(t.x - mezzo, t.y - mezzo, t.colonne * t.lato, t.righe * t.lato) : new THREE.Vector4(0, 0, 1, 1) },
    uVolta: { value: new THREE.Color(GIORNO.cielo).multiplyScalar(GIORNO.volta) },
    uVelo: { value: new THREE.Vector3(...GIORNO.velo) },
    uRimando: { value: new THREE.Color(GIORNO.suolo).multiplyScalar(GIORNO.rimando) },
    uOmbre: { value: new THREE.Vector4(0, 0, 0, 0) },
  };
}

// La nebbia si mescola dopo i toni della pellicola, il cielo prima: per finire proprio nel colore dell'orizzonte la
// foschia deve partire da ciò che di quel colore si vede sullo schermo (la stessa curva di three.js, ACES).
function foschia(orizzonte, pittore) {
  const per = (m, v) => m.map((r) => r[0] * v[0] + r[1] * v[1] + r[2] * v[2]);
  const luce = orizzonte.toArray().map((n) => (n * pittore.toneMappingExposure) / 0.6);
  const curva = per([[0.59719, 0.35458, 0.04823], [0.076, 0.90834, 0.01566], [0.0284, 0.13383, 0.83777]], luce)
    .map((v) => (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.432951) + 0.238081));
  const visto = per([[1.60475, -0.53108, -0.07367], [-0.10208, 1.10813, -0.00605], [-0.00327, -0.07276, 1.07602]], curva);
  return new THREE.Color(...visto.map((n) => Math.min(Math.max(n, 0), 1)));
}

// Velature e qualche nuvola bassa, dipinte una volta sola in un'immagine della volta: a ogni fotogramma il cielo la legge
// e basta. Non sono di una foto: rumore a più scale, sempre lo stesso.
function nuvole(pittore) {
  const lato = leggera ? 1024 : 2048;
  const tela = new THREE.WebGLRenderTarget(lato, lato, { generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, depthBuffer: false });
  const scena = new THREE.Scene();
  const pittura = new THREE.ShaderMaterial({
    depthTest: false,
    vertexShader: 'varying vec2 vDove; void main() { vDove = uv * 2.0 - 1.0; gl_Position = vec4( position.xy, 0.0, 1.0 ); }',
    fragmentShader: /* glsl */ `
      varying vec2 vDove;
      float caso( vec2 p ) { vec3 q = fract( vec3( p.xyx ) * 0.1031 ); q += dot( q, q.yzx + 33.33 ); return fract( ( q.x + q.y ) * q.z ); }
      float liscio( vec2 p ) {
        vec2 i = floor( p ), f = fract( p ); f = f * f * ( 3.0 - 2.0 * f );
        return mix( mix( caso( i ), caso( i + vec2( 1, 0 ) ), f.x ), mix( caso( i + vec2( 0, 1 ) ), caso( i + 1.0 ), f.x ), f.y );
      }
      float strati( vec2 p ) { float s = 0.0, a = 0.5; for ( int i = 0; i < 6; i ++ ) { s += a * liscio( p ); p = mat2( 1.6, 1.2, -1.2, 1.6 ) * p + 7.1; a *= 0.5; } return s; }
      void main() {
        // Dal punto dell'immagine alla direzione: lo zenit nel mezzo, l'orizzonte sull'orlo.
        float r2 = dot( vDove, vDove );
        vec3 verso = vec3( 2.0 * vDove.x, 1.0 - r2, 2.0 * vDove.y ) / ( 1.0 + r2 );
        vec2 piano = verso.xz / ( max( verso.y, 0.0 ) + 0.13 );
        // Velature alte, tirate dal vento.
        vec2 tirate = mat2( 0.8, 0.6, -0.6, 0.8 ) * piano * vec2( 0.55, 1.5 );
        float velo = smoothstep( 0.5, 0.95, strati( tirate + 0.7 * strati( piano * 0.6 ) + 3.0 ) ) * 0.42;
        // Nuvole bianche, rade.
        float corpo = strati( piano * 0.9 + 11.0 );
        float bianche = smoothstep( 0.57, 0.76, corpo ) * smoothstep( 0.52, 0.8, liscio( piano * 0.3 + 5.0 ) );
        float sotto = strati( piano * 0.9 + 11.0 + vec2( 0.05, 0.09 ) );
        float quanta = max( velo, bianche * 0.9 );
        gl_FragColor = vec4( quanta * smoothstep( 0.02, 0.2, verso.y ), mix( 1.0, clamp( 0.9 + ( corpo - sotto ) * 2.2, 0.72, 1.0 ), bianche ), 0.0, 1.0 );
      }`,
  });
  const foglio = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), pittura);
  foglio.frustumCulled = false;
  scena.add(foglio);
  pittore.setRenderTarget(tela);
  pittore.render(scena, new THREE.Camera());
  pittore.setRenderTarget(null);
  pittura.dispose();
  foglio.geometry.dispose();
  return tela.texture;
}

// ------------------------------------------------------------------- scena

function cielo(versoSole, colori, disco, nubi) {
  const materiale = new THREE.ShaderMaterial({
    side: THREE.BackSide,
    depthWrite: false,
    fog: false,
    uniforms: {
      uSole: { value: versoSole },
      uZenit: { value: colori.zenit },
      uOrizzonte: { value: colori.orizzonte },
      uTerra: { value: colori.terra },
      uDisco: { value: disco },
      uAlone: { value: 1 },
      uNubi: { value: nubi },
      uVelo: { value: 1 },
    },
    vertexShader: /* glsl */ `
      varying vec3 vVerso;
      void main() {
        vVerso = position;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        gl_Position.z = gl_Position.w; // in fondo a tutto: riempie solo dove non c'è altro
      }`,
    fragmentShader: /* glsl */ `
      uniform vec3 uSole;
      uniform vec3 uZenit;
      uniform vec3 uOrizzonte;
      uniform vec3 uTerra;
      uniform float uDisco;
      uniform float uAlone;
      uniform sampler2D uNubi;
      uniform float uVelo;
      varying vec3 vVerso;
      void main() {
        vec3 verso = normalize(vVerso);
        vec3 colore = mix(uOrizzonte, uZenit, pow(clamp(verso.y, 0.0, 1.0), 0.42));
        float vicino = max(dot(verso, uSole), 0.0);
        // Le nuvole: bianche dove il sole le prende, più accese attorno a lui.
        vec2 nube = texture2D(uNubi, verso.xz / (1.0 + max(verso.y, 0.0)) * 0.5 + 0.5).rg;
        colore = mix(colore, vec3(0.84, 0.83, 0.82) * nube.g * (0.95 + 0.25 * pow(vicino, 6.0)), nube.r * uVelo);
        colore = mix(colore, uTerra, smoothstep(0.0, -0.06, verso.y));
        colore += vec3(1.0, 0.85, 0.62) * (pow(vicino, 10.0) * 0.22 * uAlone + pow(vicino, 900.0) * 6.0 * uDisco);
        gl_FragColor = vec4(colore, 1.0);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }`,
  });
  const volta = new THREE.Mesh(new THREE.SphereGeometry(1, 32, 16), materiale);
  volta.scale.setScalar(200);
  volta.frustumCulled = false;
  volta.renderOrder = 1000;
  return volta;
}

function materiale(nome, fatti, figure) {
  const comune = { map: figure.colori, vertexColors: true };
  // Un'immagine più scura del muro che mostra: i colori dei vertici valgono di più.
  if (fatti.schiarita) comune.color = new THREE.Color().setScalar(fatti.schiarita);
  if (FINITURE.has(nome)) Object.assign(comune, { polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -6 });
  // Le fronde: foglie col contorno ritagliato, viste da tutte e due le facce. Dove la scheda smussa gli spigoli,
  // l'opacità dice quanta parte di un punto è foglia; non deve però restare scritta nell'immagine, o lì si vedrebbe
  // attraverso la tela, fino allo sfondo della pagina: la mescola tiene quella che c'era.
  if (figure.fori) Object.assign(comune, { alphaMap: figure.fori, alphaTest: fatti.soglia, side: THREE.DoubleSide });
  if (figure.fori && !leggera) {
    Object.assign(comune, { alphaToCoverage: true, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.ZeroFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor });
  }
  // La patina (un velo sul muro) e l'acqua di una vasca bassa (un velo sul lastricato). Quanto copre lo dicono la sua immagine e il quarto numero dei vertici; si disegna dopo
  // ciò che è pieno e non nasconde niente a chi viene dopo.
  if (figure.velo) Object.assign(comune, { alphaMap: figure.velo, transparent: true, depthWrite: false });
  if (leggera) {
    // Senza riflessi l'acqua resterebbe nera: un po' di cielo glielo si dà a mano.
    if (nome === 'water') comune.emissive = new THREE.Color(0x2f5f8f);
    return comeUnaChioma(new THREE.MeshLambertMaterial(comune), figure);
  }
  const fatto = new THREE.MeshStandardMaterial({ ...comune, roughness: fatti.ruvidezza, metalness: nome === 'metal' ? 0.55 : 0 });
  if (figure.rilievo) {
    fatto.normalMap = figure.rilievo;
    // Rilievi "alla OpenGL" su coordinate con v verso il basso, senza tangenti: come nei file glTF.
    fatto.normalScale.set(1, -1);
  }
  if (nome === 'shallows') return comeUnVeloDAcqua(cieloSoloNeiRiflessi(fatto, true));
  return cieloSoloNeiRiflessi(comeUnaChioma(fatto, figure), SPECCHI.has(nome));
}

// Un velo d'acqua si guarda dall'alto e si vede il fondo, di striscio e si vede il cielo. L'opacità di un materiale
// spegnerebbe anche il riflesso: qui il riflesso resta intero e copre quanto l'acqua riflette da quell'angolo (Schlick).
function comeUnVeloDAcqua(fatto) {
  const prima = fatto.onBeforeCompile;
  fatto.onBeforeCompile = (programma, pittore) => {
    prima.call(fatto, programma, pittore);
    programma.fragmentShader = programma.fragmentShader.replace('#include <opaque_fragment>', `
      float diStriscio = 1.0 - saturate( dot( normal, normalize( vViewPosition ) ) );
      float riflette = 0.02 + 0.98 * pow( diStriscio, 5.0 );
      float copre = 1.0 - ( 1.0 - diffuseColor.a ) * ( 1.0 - riflette );
      outgoingLight = ( totalDiffuse * diffuseColor.a + totalSpecular ) / copre;
      diffuseColor.a = copre;
      #include <opaque_fragment>`);
  };
  fatto.customProgramCacheKey = () => `velo d'acqua ${prima}`;
  return fatto;
}

// Tre cose che una foglia ha e un muro no. Le normali delle fronde dicono come gira la massa della chioma, non la
// singola carta: vista da dietro una carta prende la stessa luce che davanti (three.js le girerebbe la normale e
// metà chioma sarebbe nera). La luce le attraversa: contro sole l'orlo della chioma si accende. E mille foglie
// girate a caso non fanno da specchio al cielo: senza toglierlo, il verde scuro diventa azzurro.
function comeUnaChioma(fatto, figure) {
  if (!figure.fori) return fatto;
  const pezzo = (nome) => THREE.ShaderChunk[nome].replace('gl_FrontFacing ? 1.0 : - 1.0', '1.0')
    .replace('vec3 irradiance = dotNL * directLight.color;', `vec3 irradiance = dotNL * directLight.color;
      vec3 attraverso = 0.4 * saturate( - dot( geometryNormal, directLight.direction ) ) * directLight.color;`)
    .replace('directDiffuse += irradiance *', 'directDiffuse += ( irradiance + attraverso ) *');
  fatto.onBeforeCompile = (programma) => {
    programma.fragmentShader = programma.fragmentShader
      .replace('#include <normal_fragment_begin>', pezzo('normal_fragment_begin'))
      .replace('#include <lights_lambert_pars_fragment>', pezzo('lights_lambert_pars_fragment'))
      .replace('#include <lights_physical_pars_fragment>', pezzo('lights_physical_pars_fragment'))
      .replace('#include <lights_physical_fragment>', `#include <lights_physical_fragment>
        material.specularColor *= 0.3; material.specularColorBlended *= 0.3; material.specularF90 = 0.2;`);
  };
  return fatto;
}

// ------------------------------------------------------------------ non ripetersi
//
// Una texture copre due o tre metri: su una facciata o un tetto lo stesso mattone macchiato torna ogni due metri, e
// l'occhio lo trova subito. Qui ogni punto prende il suo pezzo di texture da un posto a caso, sempre lo stesso per lo
// stesso posto della città. Tre modi, secondo che cosa c'è disegnato:
// - trame libere (intonaco, erba, asfalto): due copie spostate a caso, che passano l'una nell'altra a chiazze larghe;
// - corsi (mattoni, conci, lastre, tavole; `dritti` se vanno in verticale): ogni corso scorre per conto suo e cambia ogni pochi metri. I giunti
//   orizzontali continuano, e il taglio cade in un giunto verticale (`giunti`) o in un dito di sfumatura;
// - tegole: ognuna è una delle sessantasei della texture, presa intera coi suoi orli.
// Su tutto una variazione lenta di tono, su metri. Le misure sono frazioni del riquadro, lette sulle texture.

const TRAME = {
  plaster: { libera: 0.55, tono: 0.07 },
  grass: { libera: 0.6, tono: 0.13 }, // non si gira: il suo rilievo pende da una parte, e si vedrebbero gli orli
  asphalt: { libera: 0.45, gira: true, tono: 0.1 },
  gravel: { libera: 0.6, gira: true, tono: 0.09 },
  pebbles: { libera: 0.6, gira: true, tono: 0.07 },
  foliage: { libera: 0.6, tono: 0.1 },
  marble: { libera: 0.5, tono: 0.05 },
  roughcast: { libera: 0.6, tono: 0.05 },
  travertine: {
    righe: 8, fase: 0, tratto: 1 / 4, salta: true, fermi: true, tono: 0.05,
    giunti: [[0.015, 0.265, 0.515, 0.765], [0.133, 0.383, 0.633, 0.883], [0.008, 0.258, 0.508, 0.758], [0.138, 0.388, 0.638, 0.888], [0.015, 0.265, 0.515, 0.765], [0.142, 0.392, 0.642, 0.892], [0.012, 0.262, 0.512, 0.762], [0.13, 0.38, 0.63, 0.88]],
  },
  sandstone: { libera: 0.5, tono: 0.06 },
  water: { libera: 0.5, tono: 0 },
  shallows: { libera: 0.5, tono: 0 },
  metal: { libera: 0.6, tono: 0.03 },
  brick: { righe: 30, fase: 0.0038, tratto: 1.3, sfuma: 0.02, salta: true, tono: 0.09 },
  pale_brick: { righe: 24, fase: -0.0008, tratto: 1.3, sfuma: 0.02, salta: true, tono: 0.06 },
  old_brick: { righe: 44, fase: 0, tratto: 1.3, sfuma: 0.012, salta: true, tono: 0.08 },
  worn_brick: { righe: 44, fase: 0, tratto: 1.3, sfuma: 0.012, salta: true, tono: 0.08 },
  patched_brick: { righe: 44, fase: 0, tratto: 1.3, sfuma: 0.012, salta: true, tono: 0.08 },
  cubes: { dritti: true, righe: 40, fase: 0, tratto: 1.3, sfuma: 0.012, salta: true, tono: 0.05 },
  two_tone_cubes: { righe: 30, fase: 0, tratto: 1.3, sfuma: 0.012, salta: true, tono: 0.05 },
  sett: {
    linee: [0.0166, 0.1221, 0.2041, 0.3066, 0.4102, 0.5137, 0.6074, 0.708, 0.8086, 0.917], salta: true, tratto: 1, tono: 0.08,
    giunti: [[0.113, 0.237, 0.349, 0.471, 0.619], [0.04, 0.188, 0.322, 0.73, 0.908], [0.22, 0.343, 0.44, 0.664, 0.88], [0.301, 0.434, 0.528, 0.641, 0.776], [0.201, 0.341, 0.536, 0.771, 0.931], [0.074, 0.569, 0.655, 0.857, 0.946], [0.154, 0.252, 0.464, 0.8, 0.92], [0.041, 0.156, 0.372, 0.609, 0.812], [0.486, 0.583, 0.722, 0.842, 0.939], [0.077, 0.215, 0.479, 0.877, 0.971]],
  },
  wood: { linee: [0, 0.124, 0.25, 0.372, 0.471, 0.575, 0.694, 0.797, 0.899], salta: true, tratto: 1.7, sfuma: 0.004, tono: 0.06 },
  roof_tiles: {
    tono: 0.09, pezzo: 0.09, // dove comincia ogni tegola: le undici colonne, e il giunto di sopra di ognuna nelle sei file
    colonne: [0.0586, 0.1523, 0.2432, 0.3389, 0.4287, 0.5264, 0.6113, 0.7051, 0.793, 0.8818, 0.9717],
    file: [
      [0.0635, 0.0684, 0.0625, 0.0713, 0.0684, 0.0664, 0.0635, 0.0625, 0.0742, 0.0615, 0.0771],
      [0.2324, 0.2256, 0.2275, 0.2295, 0.2266, 0.2305, 0.2344, 0.2285, 0.2227, 0.2305, 0.2285],
      [0.3857, 0.3838, 0.3857, 0.3848, 0.3779, 0.3828, 0.3867, 0.3857, 0.3779, 0.3838, 0.3848],
      [0.5566, 0.5518, 0.5479, 0.5586, 0.5596, 0.5566, 0.5557, 0.5674, 0.5605, 0.5547, 0.5566],
      [0.7246, 0.7227, 0.7246, 0.7227, 0.7168, 0.7207, 0.7256, 0.7246, 0.7168, 0.7227, 0.7227],
      [0.8916, 0.8867, 0.8848, 0.8955, 0.8965, 0.8945, 0.8916, 0.9043, 0.8984, 0.8926, 0.8955],
    ],
  },
  ashlar: {
    righe: 6, fase: 0, tratto: 1 / 3, salta: true, fermi: true, tono: 0.05,
    giunti: [[0.003, 0.337, 0.67], [0.145, 0.478, 0.811], [0.003, 0.337, 0.669], [0.171, 0.504, 0.837], [0.012, 0.345, 0.678], [0.15, 0.483, 0.817]],
  },
  stone: {
    linee: [0.0117, 0.1621, 0.3174, 0.4707, 0.627, 0.7441, 0.8574], salta: true, tratto: 1, tono: 0.08,
    giunti: [[0.024, 0.23, 0.411, 0.644, 0.852], [0.295, 0.768, 0.976], [0.136, 0.315, 0.496, 0.672, 0.919], [0.128, 0.351, 0.43, 0.624, 0.904], [0.014, 0.196, 0.407, 0.573, 0.734], [0.119, 0.345, 0.416, 0.812], [0.172, 0.502, 0.725, 0.897]],
  },
  slabs: {
    linee: [0.022, 0.287, 0.533, 0.776], salta: true, tratto: 1, tono: 0.07,
    giunti: [[0.03, 0.111, 0.334, 0.559, 0.693, 0.807], [0.147, 0.373, 0.461, 0.584, 0.818], [0.024, 0.545, 0.69, 0.912], [0.151, 0.374, 0.508, 0.624, 0.955]],
  },
  sawn_slabs: {
    linee: [0.001, 0.1211, 0.251, 0.373, 0.498, 0.623, 0.7559, 0.873], salta: true, tratto: 1, tono: 0.05,
    giunti: [[0.047, 0.228, 0.358, 0.557, 0.726, 0.875], [0.057, 0.204, 0.431, 0.575, 0.74, 0.881], [0.121, 0.327, 0.447, 0.599, 0.808, 0.954], [0.023, 0.23, 0.387, 0.516, 0.718, 0.884], [0.146, 0.286, 0.439, 0.597, 0.773, 0.989], [0.056, 0.285, 0.402, 0.637, 0.751, 0.934], [0.079, 0.291, 0.445, 0.633, 0.744, 0.93], [0.056, 0.238, 0.379, 0.58, 0.74, 0.937]],
  },
  granite: {
    dritti: true, righe: 5, fase: 0, salta: true, tratto: 1, tono: 0.06,
    giunti: [[0.153, 0.401, 0.65, 0.994], [0.211, 0.498, 0.688, 0.938], [0.142, 0.358, 0.684, 0.898], [0.196, 0.434, 0.653, 0.972], [0.022, 0.288, 0.619, 0.893]],
  },
  kerb: { righe: 1, solo: true, fase: 0, tratto: 1, tono: 0.07, giunti: [[0.298, 0.498, 0.701, 0.998]] },
  // Posate a disegno (archi, spina, lastre messe una per una): spostarle le romperebbe. Hanno solo il tono.
  porphyry: { tono: 0.07 },
  porphyry_pointed: { tono: 0.07 },
  flagstone: { tono: 0.06 },
  chevron: { tono: 0.08 },
  split_slabs: { tono: 0.06 },
  concrete: { tono: 0.06 },
  grating: { tono: 0.08 },
  carving: { tono: 0.05 },
  corten: { tono: 0.06 }, // una lastra ogni due metri: coi suoi giunti, non si sposta
};

// Il pezzo di shader di una trama. `leggi` prende il colore o il rilievo dal posto scelto da `scegli`.
function lettura(t) {
  const n = (x) => Number(x).toFixed(5);
  const righe = t.linee?.length ?? t.righe ?? t.file?.length;
  const quanti = t.giunti ? Math.max(...t.giunti.map((g) => g.length)) : 0;
  const elenco = (g) => Array.from({ length: quanti }, (_, i) => n(g[i % g.length]));
  // Corsi alti diversi: ognuno si scambia solo con quelli alti quasi come lui (entro il 12%), stirato di quel poco.
  const alti = t.linee?.map((y, i) => (t.linee[i + 1] ?? 1 + t.linee[0]) - y);
  const simili = alti?.map((h) => alti.flatMap((k, i) => (Math.abs(k / h - 1) < 0.12 ? [i] : [])));
  const scambi = t.linee && t.salta ? Math.max(...simili.map((x) => x.length)) : 0;
  return /* glsl */ `
    float caso( vec2 c ) {
      vec3 p = fract( vec3( c.xyx ) * 0.1031 );
      p += dot( p, p.yzx + 33.33 );
      return fract( ( p.x + p.y ) * p.z );
    }
    float chiazze( vec2 p ) {
      vec2 i = floor( p ), f = fract( p );
      f = f * f * ( 3.0 - 2.0 * f );
      return mix( mix( caso( i ), caso( i + vec2( 1.0, 0.0 ) ), f.x ), mix( caso( i + vec2( 0.0, 1.0 ) ), caso( i + vec2( 1.0, 1.0 ) ), f.x ), f.y );
    }
    vec2 qua, la, lungoX, lungoY;
    float quanto, tono;
    bool salta;
    ${t.linee ? `const float LINEE[ ${righe} ] = float[]( ${t.linee.map(n).join(', ')} );` : ''}
    ${t.giunti ? `const float GIUNTI[ ${righe * quanti} ] = float[]( ${t.giunti.flatMap(elenco).join(', ')} );` : ''}
    ${scambi ? `
    const float ALTI[ ${righe} ] = float[]( ${alti.map(n).join(', ')} );
    const int SIMILI[ ${righe * scambi} ] = int[]( ${simili.flatMap((x) => Array.from({ length: scambi }, (_, i) => x[i % x.length])).join(', ')} );` : ''}
    ${t.gira ? `
    // Quarti di giro: una crepa o un filo d'erba non hanno un verso.
    mat2 giroQua = mat2( 1.0 ), giroLa = mat2( 1.0 );
    mat2 quarto( float caso ) {
      float q = floor( caso * 4.0 );
      return q < 1.0 ? mat2( 1.0, 0.0, 0.0, 1.0 ) : q < 2.0 ? mat2( 0.0, 1.0, - 1.0, 0.0 ) : q < 3.0 ? mat2( - 1.0, 0.0, 0.0, - 1.0 ) : mat2( 0.0, - 1.0, 1.0, 0.0 );
    }` : ''}
    ${t.libera ? `
    // Gli strati pari li legge \`qua\`, i dispari \`la\`: ognuno cambia posto solo mentre si vede l'altro, e così nessuna
    // delle due letture salta mai dove si vede.
    void scegli( vec2 uv ) {
      float dove = chiazze( uv * ${n(t.libera)} + 17.3 ) * 9.0;
      float strato = floor( dove );
      float pari = 2.0 * floor( strato * 0.5 + 0.5 );
      float dispari = 2.0 * floor( strato * 0.5 ) + 1.0;
      ${t.gira ? `
      giroQua = quarto( caso( vec2( pari, 23.0 ) ) );
      giroLa = quarto( caso( vec2( dispari, 23.0 ) ) );` : ''}
      qua = ${t.gira ? 'giroQua * ' : ''}uv + vec2( caso( vec2( pari, 3.0 ) ), caso( vec2( pari, 9.0 ) ) );
      la = ${t.gira ? 'giroLa * ' : ''}uv + vec2( caso( vec2( dispari, 3.0 ) ), caso( vec2( dispari, 9.0 ) ) );
      quanto = smoothstep( 0.3, 0.7, dove - strato );
      if ( pari > strato ) quanto = 1.0 - quanto;
    }` : t.file ? `
    const float COLONNE[ 12 ] = float[]( ${[...t.colonne, 1 + t.colonne[0]].map(n).join(', ')} );
    const float FILE[ 77 ] = float[]( ${[...t.file, t.file[0].map((y) => y + 1)].flat().map(n).join(', ')} );
    // Un giunto non sta mai dritto: ogni tegola è posata un dito più su o più giù.
    float giunto( float colonna, float fila ) {
      return fila + 0.1 * ( caso( vec2( colonna, fila ) ) - 0.5 );
    }
    void scegli( vec2 uv ) {
      float x = ( uv.x - COLONNE[ 0 ] ) * 11.0;
      float y = ( uv.y - FILE[ 0 ] ) * 6.0;
      float colonna = floor( x ), fila = floor( y + 0.5 );
      if ( y < giunto( colonna, fila ) ) fila -= 1.0;
      float sopra = giunto( colonna, fila ), sotto = giunto( colonna, fila + 1.0 );
      int quale = int( caso( vec2( fila * 1.37 + 5.0, colonna ) ) * 65.99 );
      int c = quale % 11;
      qua = vec2(
        mix( COLONNE[ c ], COLONNE[ c + 1 ], x - colonna ),
        mix( FILE[ quale ], FILE[ quale + 11 ], ( y - sopra ) / ( sotto - sopra ) ) );
      la = qua;
      quanto = 0.0;
      tono *= 1.0 + ${n(t.pezzo * 2)} * ( caso( vec2( colonna, fila * 1.7 ) ) - 0.5 );
    }` : !righe ? `
    void scegli( vec2 uv ) {
      qua = la = uv;
      quanto = 0.0;
    }` : `
    // Da dove prende il tratto \`tratto\` del corso \`riga\` (in tutta la città), che nella texture è il corso \`corso\`.
    vec2 preso( vec2 uv, float riga, int corso, float resto, float tratto, float inizio ) {
      float a = caso( vec2( riga * 1.37 + 5.0, tratto ) );
      float b = caso( vec2( tratto + 31.0, riga ) );
      ${scambi ? `
      int fonte = SIMILI[ corso * ${scambi} + int( b * ${n(scambi)} * 0.9999 ) ];
      float y = LINEE[ fonte ] + ( resto - LINEE[ corso ] ) * ALTI[ fonte ] / ALTI[ corso ];` : `
      float giu = ${t.salta ? `floor( b * ${n(righe)} )` : '0.0'};
      int fonte = int( mod( float( corso ) + giu, ${n(righe)} ) );
      float y = uv.y + giu / ${n(righe)};`}
      ${t.giunti ? `
      float x = GIUNTI[ fonte * ${quanti} + int( a * ${n(quanti)} * 0.9999 ) ] + uv.x - inizio;` : `
      float x = uv.x + a;`}
      return ${t.dritti ? 'vec2( y, x )' : 'vec2( x, y )'};
    }
    void scegli( vec2 uv ) {
      ${t.dritti ? 'uv = uv.yx;' : ''}
      ${t.linee ? `
      float giro = floor( uv.y - LINEE[ 0 ] );
      float resto = uv.y - giro;
      int corso = 0;
      for ( int i = 1; i < ${righe}; i ++ ) if ( resto >= LINEE[ i ] ) corso = i;
      float riga = giro * ${n(righe)} + float( corso );` : `
      float resto = 0.0;
      float riga = ${t.solo ? '0.0' : `floor( ( uv.y - ${n(t.fase)} ) * ${n(righe)} )`};
      int corso = int( mod( riga, ${n(righe)} ) );`}
      float sfalsa = ${t.fermi ? `GIUNTI[ corso * ${quanti} ]` : `caso( vec2( riga, 71.0 ) ) * ${n(t.tratto)}`};
      float dove = ( uv.x - sfalsa ) / ${n(t.tratto)};
      float tratto = floor( dove );
      qua = preso( uv, riga, corso, resto, tratto, sfalsa + tratto * ${n(t.tratto)} );
      la = qua;
      quanto = 0.0;
      ${t.sfuma ? `
      float fine = ( dove - tratto - 1.0 ) * ${n(t.tratto / t.sfuma)} + 1.0;
      if ( fine > 0.0 ) {
        la = preso( uv, riga, corso, resto, tratto + 1.0, 0.0 );
        quanto = fine;
      }` : ''}
    }`}
    void trama( vec2 uv ) {
      lungoX = dFdx( uv );
      lungoY = dFdy( uv );
      tono = 1.0;
      scegli( uv );
      ${righe ? `
      vec2 spostato = qua - uv;
      vec2 scatto = abs( dFdx( spostato ) ) + abs( dFdy( spostato ) );
      float vede = step( 0.001 + 0.25 * max( length( lungoX ), length( lungoY ) ), max( scatto.x, scatto.y ) );
      // La scheda video lavora a quadretti di quattro punti: se uno vede il salto lo sanno anche gli altri tre.
      vede += fwidth( vede );
      vede += fwidth( vede );
      salta = vede > 0.0;` : ''}
      ${t.tono ? `tono *= 1.0 + ${n(t.tono * 2)} * ( 0.62 * chiazze( uv * 0.29 + 3.1 ) + 0.38 * chiazze( uv * 0.97 - 8.7 ) - 0.5 );` : ''}
    }
    ${t.libera ? `
    vec4 leggi( sampler2D figura ) {
      return mix( texture2D( figura, qua ), texture2D( figura, la ), quanto );
    }` : !righe ? `
    vec4 leggi( sampler2D figura ) {
      return texture2D( figura, qua );
    }` : `
    // Dove fra un punto e il vicino il posto salta, quanto è lontano il muro lo dicono le coordinate di prima; altrove
    // basta la lettura solita, che costa meno e di taglio resta più nitida.
    vec4 leggi( sampler2D figura ) {
      vec4 letto = salta ? textureGrad( figura, qua, lungoX, lungoY ) : texture2D( figura, qua );
      ${t.sfuma ? 'if ( quanto > 0.0 ) letto = mix( letto, textureGrad( figura, la, lungoX, lungoY ), quanto );' : ''}
      return letto;
    }`}
    ${t.gira ? `
    // Un rilievo girato pende anche lui dall'altra parte: si rigira indietro.
    vec4 leggiRilievo( sampler2D figura ) {
      vec3 uno = texture2D( figura, qua ).xyz * 2.0 - 1.0;
      vec3 due = texture2D( figura, la ).xyz * 2.0 - 1.0;
      uno.xy = uno.xy * mat2( giroQua[ 0 ].x, - giroQua[ 0 ].y, - giroQua[ 1 ].x, giroQua[ 1 ].y );
      due.xy = due.xy * mat2( giroLa[ 0 ].x, - giroLa[ 0 ].y, - giroLa[ 1 ].x, giroLa[ 1 ].y );
      return vec4( mix( uno, due, quanto ) * 0.5 + 0.5, 1.0 );
    }` : `
    #define leggiRilievo leggi`}`;
}

function senzaRipetersi(fatto, nome) {
  const t = TRAME[nome];
  if (!t || richieste.get('trame') === 'no') return fatto;
  const prima = fatto.onBeforeCompile;
  const pezzo = lettura(t);
  fatto.onBeforeCompile = (programma, pittore) => {
    prima.call(fatto, programma, pittore);
    programma.fragmentShader = programma.fragmentShader
      .replace('void main() {', `${pezzo}\nvoid main() {`)
      .replace('#include <map_fragment>', THREE.ShaderChunk.map_fragment
        .replace('vec4 sampledDiffuseColor = texture2D( map, vMapUv );', 'trama( vMapUv );\n\tvec4 sampledDiffuseColor = leggi( map );\n\tsampledDiffuseColor.rgb *= tono;'))
      .replace('#include <normal_fragment_maps>', THREE.ShaderChunk.normal_fragment_maps
        .replaceAll('texture2D( normalMap, vNormalMapUv )', 'leggiRilievo( normalMap )'));
  };
  const suo = fatto.customProgramCacheKey();
  fatto.customProgramCacheKey = () => `${suo} trama ${nome}`;
  return fatto;
}

// Il cielo dipinto si specchia in vetri e acqua, ma non illumina. Come luce d'ambiente era troppo azzurro (su un bianco
// in ombra che guarda in su il rosso era un terzo del blu) e ciò che guardava in giù veniva arancio: banchi e selciato
// all'ombra sembravano celesti. La luce dell'ombra la dà solo l'emisfero (`GIORNO`). Su ciò che non è uno specchio anche il
// riflesso è smorzato: la pagina non sa che sotto un tetto il cielo non si vede.
function cieloSoloNeiRiflessi(fatto, specchio) {
  const prima = fatto.onBeforeCompile;
  fatto.onBeforeCompile = (programma, pittore) => {
    prima.call(fatto, programma, pittore);
    programma.fragmentShader = programma.fragmentShader.replace('#include <lights_fragment_maps>',
      THREE.ShaderChunk.lights_fragment_maps.replace('iblIrradiance += getIBLIrradiance( geometryNormal );', '')
        .replaceAll('radiance += getIBL', specchio ? 'radiance += getIBL' : 'radiance += 0.3 * getIBL'));
  };
  // three.js riconosce un programma dal testo di `onBeforeCompile`, che qui è lo stesso per tutti: conta quello di prima.
  fatto.customProgramCacheKey = () => `${specchio}${prima}`;
  return fatto;
}

function liberaMemoria() {
  this.array = null;
}

function costruisci(indice, dati, materiali, scena) {
  const pezzi = [];
  for (const m of indice.mesh) {
    const n = m.vertici;
    const forma = new THREE.BufferGeometry();
    const posizioni = m.compatte
      ? new THREE.BufferAttribute(new Uint16Array(dati, m.posizioni, n * 3), 3, true)
      : new THREE.BufferAttribute(new Float32Array(dati, m.posizioni, n * 3), 3);
    // Le coordinate delle immagini arrivano in 16 bit sul loro intervallo: qui tornano numeri veri.
    const strette = new Uint16Array(dati, m.uv, n * 2);
    const uv = new Float32Array(n * 2);
    const [u0, v0] = m.uv_da;
    const [du, dv] = [m.uv_lato[0] / 65535, m.uv_lato[1] / 65535];
    for (let i = 0; i < n * 2; i += 2) {
      uv[i] = u0 + strette[i] * du;
      uv[i + 1] = v0 + strette[i + 1] * dv;
    }
    const triangoli = m.indici16 ? new Uint16Array(dati, m.triangoli, m.indici) : new Uint32Array(dati, m.triangoli, m.indici);
    forma.setAttribute('position', posizioni);
    forma.setAttribute('normal', new THREE.BufferAttribute(new Int8Array(dati, m.normali, n * 3), 3, true));
    forma.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(dati, m.colori, n * (m.per_colore ?? 3)), m.per_colore ?? 3, true));
    forma.setAttribute('uv', new THREE.BufferAttribute(uv, 2));
    forma.setIndex(new THREE.BufferAttribute(triangoli, 1));
    // Una volta sulla scheda video, la copia in memoria non serve più.
    for (const dato of [...Object.values(forma.attributes), forma.index]) dato.onUpload(liberaMemoria);

    const [x, y, z] = m.da;
    const [lx, ly, lz] = m.lato;
    const centro = new THREE.Vector3(x + lx / 2, y + ly / 2, z + lz / 2);
    if (m.compatte) {
      forma.boundingBox = new THREE.Box3(new THREE.Vector3(0, 0, 0), new THREE.Vector3(1, 1, 1));
      forma.boundingSphere = new THREE.Sphere(new THREE.Vector3(0.5, 0.5, 0.5), 0.8661);
    } else {
      forma.boundingBox = new THREE.Box3(new THREE.Vector3(x, y, z), new THREE.Vector3(x + lx, y + ly, z + lz));
      forma.boundingSphere = new THREE.Sphere(centro, Math.hypot(lx, ly, lz) / 2);
    }
    const pezzo = new THREE.Mesh(forma, materiali[m.superficie]);
    if (m.compatte) {
      pezzo.position.set(x, y, z);
      pezzo.scale.set(lx, ly, lz);
    }
    pezzo.matrixAutoUpdate = false;
    pezzo.updateMatrix();
    pezzo.castShadow = !FONDI.has(m.superficie) && m.superficie !== 'glass' && !VELI.has(m.superficie);
    pezzo.receiveShadow = true;
    scena.add(pezzo);
    const limite = MINUTE.has(m.superficie) ? VISTA.minute : VERDE.has(m.superficie) ? VISTA.verde : Infinity;
    pezzi.push({ pezzo, m, cx: centro.x, cz: centro.z, raggio: Math.hypot(lx, lz) / 2, limite });
  }
  return pezzi;
}

// Il primo triangolo della città che un raggio incontra: il punto e il verso della faccia, girato verso
// chi guarda. Le forme stanno sulla scheda video e la loro copia è stata lasciata andare: qui si
// rileggono dal blocco dei dati, e solo per i pezzi di cui il raggio attraversa l'ingombro.
function primoColpo(pezzi, dati, o, d) {
  let [vicino, colpo] = [Infinity, null];
  for (const { pezzo, m } of pezzi) {
    if (!pezzo.visible || VELI.has(m.superficie)) continue;
    // L'ingombro del pezzo, con un filo di margine per ciò che è piatto.
    let [entra, esce] = [0, vicino];
    for (let asse = 0; asse < 3 && entra <= esce; asse++) {
      const [da, a] = [m.da[asse] - 0.02, m.da[asse] + m.lato[asse] + 0.02];
      if (Math.abs(d[asse]) < 1e-9) {
        if (o[asse] < da || o[asse] > a) entra = Infinity;
        continue;
      }
      const [t0, t1] = [(da - o[asse]) / d[asse], (a - o[asse]) / d[asse]];
      entra = Math.max(entra, Math.min(t0, t1));
      esce = Math.min(esce, Math.max(t0, t1));
    }
    if (entra > esce) continue;
    const punti = m.compatte ? new Uint16Array(dati, m.posizioni, m.vertici * 3) : new Float32Array(dati, m.posizioni, m.vertici * 3);
    const indici = m.indici16 ? new Uint16Array(dati, m.triangoli, m.indici) : new Uint32Array(dati, m.triangoli, m.indici);
    const base = m.compatte ? m.da : [0, 0, 0];
    const scala = m.compatte ? m.lato.map((lato) => lato / 65535) : [1, 1, 1];
    const vertice = (i) => [base[0] + punti[i * 3] * scala[0], base[1] + punti[i * 3 + 1] * scala[1], base[2] + punti[i * 3 + 2] * scala[2]];
    for (let i = 0; i < indici.length; i += 3) {
      const [a, b, c] = [vertice(indici[i]), vertice(indici[i + 1]), vertice(indici[i + 2])];
      const [e1, e2] = [meno(b, a), meno(c, a)];
      const p = croce(d, e2);
      const det = scalare(e1, p);
      if (Math.abs(det) < 1e-12) continue;
      const s = meno(o, a);
      const u = scalare(s, p) / det;
      if (u < 0 || u > 1) continue;
      const q = croce(s, e1);
      const v = scalare(d, q) / det;
      if (v < 0 || u + v > 1) continue;
      const t = scalare(e2, q) / det;
      if (t <= 0.05 || t >= vicino) continue;
      let faccia = croce(e1, e2);
      const lunga = Math.hypot(...faccia);
      if (lunga === 0) continue;
      faccia = faccia.map((n) => (n / lunga) * (scalare(faccia, d) > 0 ? -1 : 1));
      [vicino, colpo] = [t, { punto: [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t], faccia }];
    }
  }
  return colpo;
}

const meno = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const croce = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const scalare = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

// Le chiome degli alberi (docs/adr/0014): pochi modelli, ognuno in due versioni (da vicino e da lontano), e per
// ogni albero quale modello, dove comincia la chioma, quanto è girata, quanto è più larga e più alta del modello.
// Una mesh sola le disegna tutte; `aggiorna` sceglie la versione, e quali sono troppo lontane per vedersi.
function chiome(indice, dati, materiali, scena) {
  const a = indice.alberi;
  if (!a || a.quanti === 0) return null;
  const voci = a.modelli.flatMap((modello) => [modello.vicino, modello.lontano]);
  const somma = (cosa) => voci.reduce((totale, voce) => totale + voce[cosa], 0);
  const tutte = new THREE.BatchedMesh(a.quanti, somma('vertici'), somma('indici'), materiali[a.superficie]);
  const numeri = voci.map((m) => {
    // Un modello è piccolo: le posizioni tornano numeri veri, così ogni albero ha una matrice sola.
    const strette = new Uint16Array(dati, m.posizioni, m.vertici * 3);
    const posizioni = Float32Array.from(strette, (n, i) => m.da[i % 3] + (n / 65535) * m.lato[i % 3]);
    const forma = new THREE.BufferGeometry();
    forma.setAttribute('position', new THREE.BufferAttribute(posizioni, 3));
    forma.setAttribute('normal', new THREE.BufferAttribute(new Int8Array(dati, m.normali, m.vertici * 3), 3, true));
    forma.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(dati, m.colori, m.vertici * 3), 3, true));
    const uv = Float32Array.from(new Uint16Array(dati, m.uv, m.vertici * 2), (n, i) => m.uv_da[i % 2] + (n / 65535) * m.uv_lato[i % 2]);
    forma.setAttribute('uv', new THREE.BufferAttribute(uv, 2));
    forma.setIndex(new THREE.BufferAttribute(m.indici16 ? new Uint16Array(dati, m.triangoli, m.indici) : new Uint32Array(dati, m.triangoli, m.indici), 1));
    return tutte.addGeometry(forma);
  });
  const posti = new Float32Array(dati, a.da, a.quanti * a.numeri);
  const [matrice, giro, su] = [new THREE.Matrix4(), new THREE.Quaternion(), new THREE.Vector3(0, 1, 0)];
  const alberi = [];
  for (let i = 0; i < posti.length; i += a.numeri) {
    const [modello, x, y, z, girata, larga, alta] = posti.subarray(i, i + a.numeri);
    const [vicino, lontano] = [numeri[modello * 2], numeri[modello * 2 + 1]];
    const numero = tutte.addInstance(lontano);
    tutte.setMatrixAt(numero, matrice.compose(new THREE.Vector3(x, y, z), giro.setFromAxisAngle(su, girata), new THREE.Vector3(larga, alta, larga)));
    alberi.push({ numero, x, y, z, vicino, lontano, ora: lontano });
  }
  tutte.castShadow = tutte.receiveShadow = true;
  scena.add(tutte);
  return {
    tutte,
    aggiorna(occhi, portata) {
      for (const albero of alberi) {
        const lontananza = Math.hypot(albero.x - occhi.x, albero.y - occhi.y, albero.z - occhi.z);
        const quale = lontananza < VISTA.fronde ? albero.vicino : lontananza < portata ? albero.lontano : null;
        if (quale === albero.ora) continue;
        tutte.setVisibleAt(albero.numero, quale !== null);
        if (quale !== null) tutte.setGeometryIdAt(albero.numero, quale);
        albero.ora = quale;
      }
    },
  };
}

// -------------------------------------------------------------- urti e passi

// Il terreno: un reticolo di triangoli, come nel nucleo (`Terrain::height_at`).
// Ogni cella è tagliata in due lungo la diagonale da sud-est a nord-ovest, e
// dentro ogni triangolo il suolo è un piano. Fuori dal reticolo continua piatto.
// Dove c'è una banchina più bassa della città il suolo è lei, coi suoi triangoli.
function terreno(indice, dati) {
  const t = indice.terreno;
  if (!t) return () => 0;
  const bassa = banchine(t.banchine);
  const quote = new Float32Array(dati, t.da, t.colonne * t.righe);
  const nodo = (c, r) => quote[Math.min(r, t.righe - 1) * t.colonne + Math.min(c, t.colonne - 1)];
  return (x, y) => {
    const banchina = bassa(x, y);
    if (banchina !== null) return banchina;
    const est = Math.min(Math.max((x - t.x) / t.lato, 0), t.colonne - 1);
    const nord = Math.min(Math.max((y - t.y) / t.lato, 0), t.righe - 1);
    const c = Math.min(Math.floor(est), Math.max(t.colonne - 2, 0));
    const r = Math.min(Math.floor(nord), Math.max(t.righe - 2, 0));
    const [u, v] = [est - c, nord - r];
    const [so, se, no, ne] = [nodo(c, r), nodo(c + 1, r), nodo(c, r + 1), nodo(c + 1, r + 1)];
    return u + v <= 1 ? so + (se - so) * u + (no - so) * v : ne + (no - ne) * (1 - u) + (se - ne) * (1 - v);
  };
}

// Le banchine, come nel nucleo (`Quay::height_at`): ognuna una fila di triangoli, nove numeri l'uno
// (est, nord e quota di ogni vertice, in senso antiorario). Dà la quota in un punto, o niente.
function banchine(elenco) {
  const tutte = (elenco ?? []).map((n) => {
    const riquadro = [Infinity, Infinity, -Infinity, -Infinity];
    for (let i = 0; i < n.length; i += 3) {
      riquadro[0] = Math.min(riquadro[0], n[i]);
      riquadro[1] = Math.min(riquadro[1], n[i + 1]);
      riquadro[2] = Math.max(riquadro[2], n[i]);
      riquadro[3] = Math.max(riquadro[3], n[i + 1]);
    }
    return { n, riquadro };
  });
  const SUL_LATO = 1e-3;
  return (x, y) => {
    for (const { n, riquadro: r } of tutte) {
      if (x < r[0] - SUL_LATO || y < r[1] - SUL_LATO || x > r[2] + SUL_LATO || y > r[3] + SUL_LATO) continue;
      for (let i = 0; i < n.length; i += 9) {
        const [ax, ay, az, bx, by, bz, cx, cy, cz] = [n[i], n[i + 1], n[i + 2], n[i + 3], n[i + 4], n[i + 5], n[i + 6], n[i + 7], n[i + 8]];
        const lato = (px, py, qx, qy) => (qx - px) * (y - py) - (qy - py) * (x - px) >= -SUL_LATO * Math.hypot(qx - px, qy - py);
        if (!lato(ax, ay, bx, by) || !lato(bx, by, cx, cy) || !lato(cx, cy, ax, ay)) continue;
        const giro = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        const u = ((x - ax) * (cy - ay) - (y - ay) * (cx - ax)) / giro;
        const v = ((bx - ax) * (y - ay) - (by - ay) * (x - ax)) / giro;
        return az + (bz - az) * u + (cz - az) * v;
      }
    }
    return null;
  };
}

// Griglia degli ostacoli, come quella del nucleo: celle di 16 m. Ogni ostacolo è `numeri` numeri di fila.
function griglia(ostacoli, quanti, numeri) {
  const CELLA = 16;
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let i = 0; i < quanti * numeri; i += numeri) {
    x0 = Math.min(x0, ostacoli[i], ostacoli[i + 2]);
    x1 = Math.max(x1, ostacoli[i], ostacoli[i + 2]);
    y0 = Math.min(y0, ostacoli[i + 1], ostacoli[i + 3]);
    y1 = Math.max(y1, ostacoli[i + 1], ostacoli[i + 3]);
  }
  if (!(x1 >= x0)) [x0, y0, x1, y1] = [0, 0, 0, 0];
  const colonne = Math.floor((x1 - x0) / CELLA) + 1;
  const righe = Math.floor((y1 - y0) / CELLA) + 1;
  const celle = Array.from({ length: colonne * righe }, () => []);
  const colonna = (x) => Math.min(colonne - 1, Math.max(0, Math.floor((x - x0) / CELLA)));
  const riga = (y) => Math.min(righe - 1, Math.max(0, Math.floor((y - y0) / CELLA)));
  for (let k = 0; k < quanti; k++) {
    const i = k * numeri;
    const [ca, cb] = [colonna(Math.min(ostacoli[i], ostacoli[i + 2])), colonna(Math.max(ostacoli[i], ostacoli[i + 2]))];
    const [ra, rb] = [riga(Math.min(ostacoli[i + 1], ostacoli[i + 3])), riga(Math.max(ostacoli[i + 1], ostacoli[i + 3]))];
    for (let r = ra; r <= rb; r++) for (let c = ca; c <= cb; c++) celle[r * colonne + c].push(i);
  }
  return { celle, colonne, colonna, riga };
}

// I pavimenti (gradini, pavimenti dei portici, banchine): ognuno un contorno e una quota sul mare,
// in una griglia come quella degli ostacoli. `sopra(x, y)` dà quelli che coprono un punto.
function pavimenti(elenco) {
  const CELLA = 16;
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  const tutti = (elenco ?? []).map((p) => {
    const c = p.contorno;
    const riquadro = [Infinity, Infinity, -Infinity, -Infinity];
    for (let i = 0; i < c.length; i += 2) {
      riquadro[0] = Math.min(riquadro[0], c[i]);
      riquadro[1] = Math.min(riquadro[1], c[i + 1]);
      riquadro[2] = Math.max(riquadro[2], c[i]);
      riquadro[3] = Math.max(riquadro[3], c[i + 1]);
    }
    [x0, y0, x1, y1] = [Math.min(x0, riquadro[0]), Math.min(y0, riquadro[1]), Math.max(x1, riquadro[2]), Math.max(y1, riquadro[3])];
    return { quota: p.quota, pieno: p.sotto === null || p.sotto === undefined, contorno: c, riquadro };
  });
  if (!(x1 >= x0)) [x0, y0, x1, y1] = [0, 0, 0, 0];
  const colonne = Math.floor((x1 - x0) / CELLA) + 1;
  const righe = Math.floor((y1 - y0) / CELLA) + 1;
  const celle = Array.from({ length: colonne * righe }, () => []);
  const colonna = (x) => Math.min(colonne - 1, Math.max(0, Math.floor((x - x0) / CELLA)));
  const riga = (y) => Math.min(righe - 1, Math.max(0, Math.floor((y - y0) / CELLA)));
  for (const p of tutti) {
    for (let r = riga(p.riquadro[1]); r <= riga(p.riquadro[3]); r++) for (let c = colonna(p.riquadro[0]); c <= colonna(p.riquadro[2]); c++) celle[r * colonne + c].push(p);
  }
  // Come `Polygon::contains`.
  const dentro = (p, x, y) => {
    const [c, r] = [p.contorno, p.riquadro];
    if (x < r[0] || y < r[1] || x > r[2] || y > r[3]) return false;
    let si = false;
    for (let i = 0, j = c.length - 2; i < c.length; j = i, i += 2) {
      if (c[i + 1] > y !== c[j + 1] > y && x < c[j] + ((y - c[j + 1]) / (c[i + 1] - c[j + 1])) * (c[i] - c[j])) si = !si;
    }
    return si;
  };
  return {
    quanti: tutti.length,
    sopra: (x, y) => (x < x0 || y < y0 || x > x1 || y > y1 ? [] : celle[riga(y) * colonne + colonna(x)].filter((p) => dentro(p, x, y))),
  };
}

// Su tutto ciò che è disegnato si sale (docs/CAMMINABILITA.md): tetti, muri, panchine, paletti. Reggono i triangoli
// disegnati, quelli rivolti in su. Le forme si rileggono dal blocco dei dati un pezzo di città alla volta, solo quando
// qualcuno si stacca da terra lì vicino, e si tengono in celle di quattro metri. `sopra(x, y, piedi)` dà la più alta che
// un passo raggiunge e, se niente regge, se lì c'è altro più su.
const NON_REGGE = new Set(['stains', 'shallows', 'water', 'foliage', 'fronds', 'glass', 'window', 'paint']);
// Più in basso di così è un gradino, e lo sanno già suolo e pavimenti; più in alto di un piano è un tetto.
const SU_UNA_COSA = 0.31;
const SUL_TETTO = 2;
function tetti(pezzi, dati, suolo) {
  const CELLA = 4;
  const letti = new Map();
  const leggi = (m) => {
    const celle = new Map();
    const tenuti = [];
    const punti = m.compatte ? new Uint16Array(dati, m.posizioni, m.vertici * 3) : new Float32Array(dati, m.posizioni, m.vertici * 3);
    const indici = m.indici16 ? new Uint16Array(dati, m.triangoli, m.indici) : new Uint32Array(dati, m.triangoli, m.indici);
    const base = m.compatte ? m.da : [0, 0, 0];
    const scala = m.compatte ? m.lato.map((lato) => lato / 65535) : [1, 1, 1];
    // In pianta: est, nord, quota.
    const [ex, ey, ez] = [(i) => base[0] + punti[i * 3] * scala[0], (i) => -(base[2] + punti[i * 3 + 2] * scala[2]), (i) => base[1] + punti[i * 3 + 1] * scala[1]];
    for (let i = 0; i < indici.length; i += 3) {
      const [a, b, c] = [indici[i], indici[i + 1], indici[i + 2]];
      const [ax, ay, az, bx, by, bz, cx, cy, cz] = [ex(a), ey(a), ez(a), ex(b), ey(b), ez(b), ex(c), ey(c), ez(c)];
      const [ux, uy, uz, vx, vy, vz] = [bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az];
      const su = ux * vy - uy * vx;
      // Rivolto in su, e meno ripido di sessanta gradi.
      if (su <= 0 || su < 0.5 * Math.hypot(uy * vz - uz * vy, uz * vx - ux * vz, su)) continue;
      if (Math.max(az, bz, cz) < suolo((ax + bx + cx) / 3, (ay + by + cy) / 3) + SU_UNA_COSA) continue;
      const quale = tenuti.length;
      tenuti.push(ax, ay, az, bx, by, bz, cx, cy, cz);
      const [e0, e1] = [Math.floor(Math.min(ax, bx, cx) / CELLA), Math.floor(Math.max(ax, bx, cx) / CELLA)];
      const [n0, n1] = [Math.floor(Math.min(ay, by, cy) / CELLA), Math.floor(Math.max(ay, by, cy) / CELLA)];
      for (let e = e0; e <= e1; e++) {
        for (let r = n0; r <= n1; r++) {
          const dove = e * 100003 + r;
          const cella = celle.get(dove);
          if (cella) cella.push(quale);
          else celle.set(dove, [quale]);
        }
      }
    }
    return { celle, t: new Float32Array(tenuti) };
  };
  const vicino = (m, x, y, margine) => x >= m.da[0] - margine && x <= m.da[0] + m.lato[0] + margine && -y >= m.da[2] - margine && -y <= m.da[2] + m.lato[2] + margine;
  const sopra = (x, y, piedi) => {
    let [quota, coperto] = [-Infinity, false];
    for (const { m } of pezzi) {
      if (NON_REGGE.has(m.superficie) || !vicino(m, x, y, 0)) continue;
      if (!letti.has(m)) letti.set(m, leggi(m));
      const { celle, t } = letti.get(m);
      for (const i of celle.get(Math.floor(x / CELLA) * 100003 + Math.floor(y / CELLA)) ?? []) {
        const [ax, ay, az] = [t[i], t[i + 1], t[i + 2]];
        const [ux, uy, vx, vy] = [t[i + 3] - ax, t[i + 4] - ay, t[i + 6] - ax, t[i + 7] - ay];
        const giro = ux * vy - uy * vx;
        const u = ((x - ax) * vy - (y - ay) * vx) / giro;
        const v = (ux * (y - ay) - uy * (x - ax)) / giro;
        if (!(u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001)) continue;
        const z = az + (t[i + 5] - az) * u + (t[i + 8] - az) * v;
        if (z > piedi) coperto = true;
        else if (z > quota) quota = z;
      }
    }
    return { quota, coperto };
  };
  // Prepara un pezzo vicino a chi cammina, uno per volta: chi salta non aspetta.
  const prepara = (x, y) => {
    const manca = pezzi.find(({ m }) => !letti.has(m) && !NON_REGGE.has(m.superficie) && vicino(m, x, y, 12));
    if (manca) letti.set(manca.m, leggi(manca.m));
  };
  return { sopra, prepara };
}

// Come `City::support`: ciò che regge chi ha i piedi a quella quota (sul mare): il pavimento più alto
// lì sotto che un passo raggiunge, o il suolo.
function sostegno(mondo, x, y, piedi) {
  const suolo = mondo.suolo(x, y);
  let quota = -Infinity;
  for (const p of mondo.pavimenti.sopra(x, y)) if (p.quota <= piedi + mondo.passo.alzata) quota = Math.max(quota, p.quota);
  if (piedi > suolo + 0.05) {
    // Chi è già salito fa i passi di sempre; chi cade si posa su ciò che ha sotto i piedi.
    const cosa = mondo.tetti.sopra(x, y, piedi + (piedi > suolo + SU_UNA_COSA ? mondo.passo.alzata : 0)).quota;
    if (cosa > suolo + SU_UNA_COSA) quota = Math.max(quota, cosa);
  }
  return quota > suolo ? { quota, pavimento: true } : { quota: suolo, pavimento: false };
}

// Come `City::standing`: dove sta chi viene posato in un punto: sul pavimento pieno più alto, o sul suolo.
function inPiedi(mondo, x, y) {
  const suolo = mondo.suolo(x, y);
  let quota = -Infinity;
  for (const p of mondo.pavimenti.sopra(x, y)) if (p.pieno) quota = Math.max(quota, p.quota);
  return quota > suolo ? { quota, pavimento: true } : { quota: suolo, pavimento: false };
}

// Come `Reach::stops`: non ferma ciò che un passo sale, né ciò che comincia sopra la testa.
function ferma(mondo, piede, cima, piedi) {
  return piedi + mondo.passo.alzata < cima && piede < piedi + mondo.passo.corpo;
}

// Come `City::push_out`: sposta fuori da ciò che tocca un corpo con i piedi `quota` metri sopra il suolo.
function spingi(mondo, x, y, corpo, quota) {
  const { ostacoli, griglia: g, soccorso } = mondo;
  const suolo = mondo.suolo(x, y);
  for (let giro = 0; giro < 4; giro++) {
    let mosso = false;
    const portata = corpo + soccorso;
    const [ca, cb, ra, rb] = [g.colonna(x - portata), g.colonna(x + portata), g.riga(y - portata), g.riga(y + portata)];
    for (let r = ra; r <= rb; r++) {
      for (let c = ca; c <= cb; c++) {
        for (const i of g.celle[r * g.colonne + c]) {
          // Tre bit: 1 = libero da tutti e due i lati, 2 = ferma solo i piedi, 4 = quote sul mare.
          const bit = ostacoli[i + 8];
          const piedi = bit & 4 ? suolo + quota : quota;
          if (!ferma(mondo, ostacoli[i + 6], ostacoli[i + 7], piedi)) continue;
          // Il fianco di un pavimento ferma i piedi, non le spalle.
          const raggio = bit & 2 ? Math.min(corpo, mondo.passo.punta) : corpo;
          const [ax, ay, bx, by, nx, ny] = [ostacoli[i], ostacoli[i + 1], ostacoli[i + 2], ostacoli[i + 3], ostacoli[i + 4], ostacoli[i + 5]];
          const [dx, dy] = [bx - ax, by - ay];
          const lungo = dx * dx + dy * dy;
          const t = lungo > 0 ? Math.min(1, Math.max(0, ((x - ax) * dx + (y - ay) * dy) / lungo)) : 0;
          const [px, py] = [ax + dx * t, ay + dy * t];
          const [gx, gy] = [x - px, y - py];
          const distanza = Math.hypot(gx, gy);
          const lato = (x - ax) * nx + (y - ay) * ny;
          const accanto = (px - ax) ** 2 + (py - ay) ** 2 > 1e-8 && (px - bx) ** 2 + (py - by) ** 2 > 1e-8;
          if (!(bit & 1) && accanto) {
            // Davanti al muro ma troppo vicino, o appena dietro.
            if (lato < raggio && lato > -soccorso) {
              x += nx * (raggio - lato);
              y += ny * (raggio - lato);
              mosso = true;
            }
          } else if (distanza < raggio) {
            let [vx, vy] = [nx, ny];
            if (distanza > 1e-5) [vx, vy] = [gx / distanza, gy / distanza];
            else if (lato < 0) [vx, vy] = [-nx, -ny];
            x += vx * (raggio - distanza);
            y += vy * (raggio - distanza);
            mosso = true;
          }
        }
      }
    }
    if (!mosso) break;
  }
  return [x, y];
}

// Dove si può stare in piedi: la mappa a celle che la città ha compilato.
function libero(mondo, x, y) {
  const l = mondo.liberi;
  const [c, r] = [Math.floor((x - l.x) / l.lato), Math.floor((y - l.y) / l.lato)];
  if (c < 0 || r < 0 || c >= l.colonne || r >= l.righe) return false;
  const cella = r * l.colonne + c;
  return ((mondo.celleLibere[cella >> 3] >> (cella & 7)) & 1) === 1;
}

// Il punto libero più vicino a quello voluto, cercando sempre più in là.
function puntoLibero(mondo, x, y) {
  const l = mondo.liberi;
  const centro = (px, py) => [l.x + (Math.floor((px - l.x) / l.lato) + 0.5) * l.lato, l.y + (Math.floor((py - l.y) / l.lato) + 0.5) * l.lato];
  if (libero(mondo, x, y)) {
    const [sx, sy] = spingi(mondo, x, y, mondo.passo.raggio, inPiedi(mondo, x, y).quota - mondo.suolo(x, y));
    return libero(mondo, sx, sy) ? [sx, sy] : centro(x, y);
  }
  for (let giro = 1; giro <= 80; giro++) {
    for (let k = 0; k < 16; k++) {
      const angolo = (k * Math.PI) / 8;
      const [px, py] = [x + Math.cos(angolo) * giro * l.lato, y + Math.sin(angolo) * giro * l.lato];
      if (libero(mondo, px, py)) return centro(px, py);
    }
  }
  return [x, y];
}

function avvicina(vx, vy, tx, ty, quanto) {
  const [dx, dy] = [tx - vx, ty - vy];
  const distanza = Math.hypot(dx, dy);
  if (distanza <= quanto || distanza === 0) return [tx, ty];
  return [vx + (dx / distanza) * quanto, vy + (dy / distanza) * quanto];
}

// Mette l'occhio su ciò che lo regge in quel punto (dopo uno spostamento a mano): in volo la quota
// è sopra il suolo, a piedi si sta sul pavimento pieno più alto.
function posa(mondo) {
  const sotto = occhio.volo ? { quota: mondo.suolo(occhio.x, occhio.y), pavimento: false } : inPiedi(mondo, occhio.x, occhio.y);
  [occhio.terra, occhio.pavimento, occhio.ritardo] = [sotto.quota, sotto.pavimento, 0];
}

// Come `Walker::stand`: i piedi su ciò che li regge dove il corpo è arrivato: su di un gradino, giù di
// un gradino, o in aria dove il pavimento finisce più in alto di un passo.
function appoggia(mondo, a_terra) {
  const p = mondo.passo;
  const piedi = occhio.terra + occhio.quota;
  // Chi cade forte non passa attraverso ciò che era sotto di lui un passo prima.
  const sotto = sostegno(mondo, occhio.x, occhio.y, piedi + Math.max(0, -occhio.salita) / p.al_secondo);
  const era = occhio.pavimento;
  occhio.pavimento = sotto.pavimento;
  // Staccarsi con un salto non è scendere un gradino.
  const camminando = a_terra && occhio.salita <= 0;
  if (sotto.quota >= piedi || (camminando && piedi - sotto.quota <= p.alzata)) {
    // Un pendio si segue piede per piede; un gradino si fa d'un colpo, e gli occhi seguono in un attimo.
    if (era || occhio.pavimento) occhio.ritardo += piedi - sotto.quota;
    occhio.quota = 0;
    occhio.salita = Math.max(occhio.salita, 0);
  } else {
    occhio.quota = piedi - sotto.quota;
  }
  occhio.terra = sotto.quota;
  occhio.ritardo -= occhio.ritardo * Math.min(p.assesto / p.al_secondo, 1);
  if (Math.abs(occhio.ritardo) < 1e-4) occhio.ritardo = 0;
}

// Un passo della simulazione, come `Walker::step`.
function passo(mondo) {
  const p = mondo.passo;
  const dt = 1 / p.al_secondo;
  const [fx, fy] = [-Math.sin(occhio.direzione), Math.cos(occhio.direzione)];
  let [wx, wy] = [fx * comandi.avanti + fy * comandi.lato, fy * comandi.avanti - fx * comandi.lato];
  const voglia = Math.hypot(wx, wy);
  if (voglia > 1) [wx, wy] = [wx / voglia, wy / voglia];
  const a_terra = !occhio.volo && occhio.quota <= 0 && occhio.salita <= 0;

  if (occhio.volo) {
    const andatura = comandi.veloce ? p.volo_veloce : p.volo;
    [occhio.vx, occhio.vy] = avvicina(occhio.vx, occhio.vy, wx * andatura, wy * andatura, p.spinta * 4 * dt);
    // Volando in avanti si segue lo sguardo: guardare in su fa salire.
    occhio.salita = andatura * (comandi.su * 0.6 + comandi.avanti * Math.sin(occhio.sguardo));
    occhio.quota = Math.min(p.soffitto, Math.max(0, occhio.quota + occhio.salita * dt));
  } else {
    const andatura = comandi.veloce ? p.corsa : p.cammino;
    const presa = a_terra ? p.spinta : p.spinta * 0.2;
    [occhio.vx, occhio.vy] = avvicina(occhio.vx, occhio.vy, wx * andatura, wy * andatura, presa * dt);
    if (a_terra && comandi.su > 0) occhio.salita = p.salto;
    if (occhio.quota > 0 || occhio.salita > 0) {
      occhio.salita -= p.peso * dt;
      occhio.quota += occhio.salita * dt;
      if (occhio.quota <= 0) [occhio.quota, occhio.salita] = [0, 0];
    }
  }

  const [x0, y0, x1, y1] = mondo.confini;
  const [vx, vy] = [occhio.x + occhio.vx * dt, occhio.y + occhio.vy * dt];
  // Le altezze degli ostacoli si misurano dal suolo, non dal pavimento su cui magari si sta.
  const sopra = occhio.terra + occhio.quota - mondo.suolo(vx, vy);
  // In volo l'anteprima non ferma nessuno: si attraversano muri e tetti e ci si mette dove si vuole
  // (nel gioco `Walker` continua a fermare chi vola contro un muro).
  let [rx, ry] = occhio.volo ? [vx, vy] : spingi(mondo, vx, vy, p.raggio, sopra);
  [rx, ry] = [Math.min(x1, Math.max(x0, rx)), Math.min(y1, Math.max(y0, ry))];
  if ((rx - vx) ** 2 + (ry - vy) ** 2 > 1e-10) {
    // Qualcosa era in mezzo: resta solo la velocità non persa, così si scivola lungo i muri.
    let [kx, ky] = [(rx - occhio.x) / dt, (ry - occhio.y) / dt];
    const [tenuta, massima] = [Math.hypot(kx, ky), Math.hypot(occhio.vx, occhio.vy)];
    if (tenuta > massima && tenuta > 0) [kx, ky] = [(kx / tenuta) * massima, (ky / tenuta) * massima];
    [occhio.vx, occhio.vy] = [kx, ky];
  }
  // Da un tetto non si entra in ciò che sale accanto (un corpo più alto, un abbaino): lì sotto non regge niente.
  const piedi = occhio.terra + occhio.quota;
  if (!occhio.volo && piedi > mondo.suolo(rx, ry) + SUL_TETTO) {
    const dentro = (x, y) => {
      const { quota, coperto } = mondo.tetti.sopra(x, y, piedi + p.alzata);
      return coperto && quota === -Infinity && !libero(mondo, x, y);
    };
    if (dentro(rx, ry) && !dentro(occhio.x, occhio.y)) {
      if (!dentro(rx, occhio.y)) [ry, occhio.vy] = [occhio.y, 0];
      else if (!dentro(occhio.x, ry)) [rx, occhio.vx] = [occhio.x, 0];
      else [rx, ry, occhio.vx, occhio.vy] = [occhio.x, occhio.y, 0, 0];
    }
  }
  [occhio.x, occhio.y] = [rx, ry];
  if (occhio.volo) {
    // In volo la quota è sopra il suolo, qualunque cosa ci sia costruita sopra.
    [occhio.terra, occhio.ritardo] = [mondo.suolo(rx, ry), 0];
  } else {
    appoggia(mondo, a_terra);
  }
}

function guarda(giro, alza, mondo) {
  occhio.direzione = Math.atan2(Math.sin(occhio.direzione + giro), Math.cos(occhio.direzione + giro));
  occhio.sguardo = Math.min(mondo.passo.sguardo, Math.max(-mondo.passo.sguardo, occhio.sguardo + alza));
}

// --------------------------------------------------------------- la pianta

function disegnaPianta(indice, scala) {
  const [x0, y0, x1, y1] = indice.confini;
  const p = indice.pianta;
  const tela = document.createElement('canvas');
  tela.width = Math.ceil((x1 - x0) * scala);
  tela.height = Math.ceil((y1 - y0) * scala);
  const c = tela.getContext('2d');
  c.fillStyle = '#e9e4d8';
  c.fillRect(0, 0, tela.width, tela.height);
  // I punti della pianta sono in decimetri, col nord in alto.
  c.setTransform(scala / 10, 0, 0, -scala / 10, -x0 * scala, y1 * scala);
  c.lineJoin = c.lineCap = 'round';
  const traccia = (punti, chiusa) => {
    c.moveTo(punti[0], punti[1]);
    for (let i = 2; i < punti.length; i += 2) c.lineTo(punti[i], punti[i + 1]);
    if (chiusa) c.closePath();
  };
  const riempi = (liste, colore) => {
    c.fillStyle = colore;
    for (const punti of liste) {
      c.beginPath();
      traccia(punti, true);
      c.fill();
    }
  };
  riempi(p.verde, '#cddbb1');
  riempi(p.piazze, '#f6f1e6');
  riempi(p.acqua, '#a8c7e6');
  for (const [colore, bordo] of [['#cdc3b0', 12], ['#fdfcf8', 0]]) {
    c.strokeStyle = colore;
    for (const strada of p.strade) {
      c.lineWidth = Math.max(strada.l, 28) + bordo;
      c.beginPath();
      traccia(strada.p, false);
      c.stroke();
    }
  }
  riempi(p.edifici, '#d9c6ae');
  c.strokeStyle = '#b29d83';
  c.lineWidth = 5;
  for (const punti of p.edifici) {
    c.beginPath();
    traccia(punti, true);
    c.stroke();
  }
  riempi(p.cortili, '#ece7db');
  c.strokeStyle = '#7b5943';
  c.lineWidth = 26;
  for (const punti of p.mura) {
    c.beginPath();
    traccia(punti, false);
    c.stroke();
  }
  return tela;
}

function segnaposto(c, x, y, direzione, misura) {
  c.save();
  c.translate(x, y);
  c.rotate(-direzione);
  // Il campo visivo, poi la freccia.
  c.fillStyle = 'rgba(181, 101, 63, .22)';
  c.beginPath();
  c.moveTo(0, 0);
  c.arc(0, 0, misura * 5.2, -Math.PI / 2 - 0.6, -Math.PI / 2 + 0.6);
  c.closePath();
  c.fill();
  c.fillStyle = '#b5653f';
  c.strokeStyle = '#fffaf0';
  c.lineWidth = misura * 0.3;
  c.beginPath();
  c.moveTo(0, -misura * 1.5);
  c.lineTo(misura, misura * 1.1);
  c.lineTo(0, misura * 0.55);
  c.lineTo(-misura, misura * 1.1);
  c.closePath();
  c.fill();
  c.stroke();
  c.restore();
}

function disegnaMinimappa(pianta, indice, scala) {
  const tela = $('minimappa');
  const c = tela.getContext('2d');
  const lato = tela.width;
  const [x0, , , y1] = indice.confini;
  c.setTransform(1, 0, 0, 1, 0, 0);
  c.fillStyle = '#ddd6c6';
  c.fillRect(0, 0, lato, lato);
  // Il riquadro di pianta intorno a chi cammina, tagliato dove la pianta finisce.
  const perMetro = lato / (2 * RAGGIO_MAPPA);
  const [sx, sy] = [(occhio.x - RAGGIO_MAPPA - x0) * scala, (y1 - occhio.y - RAGGIO_MAPPA) * scala];
  const sl = 2 * RAGGIO_MAPPA * scala;
  const [ax, ay] = [Math.max(sx, 0), Math.max(sy, 0)];
  const [bx, by] = [Math.min(sx + sl, pianta.width), Math.min(sy + sl, pianta.height)];
  if (bx > ax && by > ay) {
    const k = lato / sl;
    c.drawImage(pianta, ax, ay, bx - ax, by - ay, (ax - sx) * k, (ay - sy) * k, (bx - ax) * k, (by - ay) * k);
  }
  segnaposto(c, lato / 2, lato / 2, occhio.direzione, Math.max(5, perMetro * 4.2));
  c.fillStyle = '#29241f';
  c.font = `700 ${Math.round(lato * 0.075)}px Lato, "Segoe UI", system-ui, sans-serif`;
  c.textAlign = 'center';
  c.fillText('N', lato / 2, lato * 0.105);
}

function disegnaPiantaGrande(pianta, indice) {
  const tela = $('pianta').firstElementChild;
  const densita = Math.min(devicePixelRatio || 1, 2);
  tela.width = Math.round(tela.clientWidth * densita);
  tela.height = Math.round(tela.clientHeight * densita);
  const c = tela.getContext('2d');
  const [x0, y0, x1, y1] = indice.confini;
  const k = Math.min(tela.width / (x1 - x0), tela.height / (y1 - y0)) * 0.94;
  const [ox, oy] = [(tela.width - (x1 - x0) * k) / 2, (tela.height - (y1 - y0) * k) / 2];
  c.clearRect(0, 0, tela.width, tela.height);
  c.imageSmoothingQuality = 'high';
  c.drawImage(pianta, ox, oy, (x1 - x0) * k, (y1 - y0) * k);
  // I nomi dei luoghi, saltando quelli che finirebbero uno sopra l'altro.
  const corpo = Math.round(12 * densita);
  c.font = `${corpo}px Lato, "Segoe UI", system-ui, sans-serif`;
  c.textBaseline = 'middle';
  c.lineJoin = 'round';
  const occupati = [];
  for (const luogo of indice.luoghi) {
    const [px, py] = [ox + (luogo.verso[0] - x0) * k, oy + (y1 - luogo.verso[1]) * k];
    const larghezza = c.measureText(luogo.nome).width;
    const riquadro = [px - 4 * densita, py - corpo * 0.7, px + 8 * densita + larghezza, py + corpo * 0.7];
    c.fillStyle = '#8a3f25';
    c.beginPath();
    c.arc(px, py, 2.6 * densita, 0, Math.PI * 2);
    c.fill();
    if (occupati.some((o) => riquadro[0] < o[2] && riquadro[2] > o[0] && riquadro[1] < o[3] && riquadro[3] > o[1])) continue;
    occupati.push(riquadro);
    c.strokeStyle = 'rgba(250, 245, 235, .92)';
    c.lineWidth = 3.2 * densita;
    c.strokeText(luogo.nome, px + 6 * densita, py);
    c.fillStyle = '#29241f';
    c.fillText(luogo.nome, px + 6 * densita, py);
  }
  segnaposto(c, ox + (occhio.x - x0) * k, oy + (y1 - occhio.y) * k, occhio.direzione, 6 * densita);
  // Da un punto dello schermo a un punto della pianta; niente, se il punto è fuori dalla pianta.
  return (sx, sy) => {
    const [x, y] = [x0 + (sx * densita - ox) / k, y1 - (sy * densita - oy) / k];
    return x >= x0 && x <= x1 && y >= y0 && y <= y1 ? [x, y] : null;
  };
}

// La strada con un nome più vicina, entro pochi metri dal suo bordo.
function stradaVicina(indice) {
  const [x, y] = [occhio.x * 10, occhio.y * 10];
  let [migliore, nome] = [Infinity, ''];
  for (const strada of indice.pianta.strade) {
    if (strada.n === null) continue;
    const p = strada.p;
    for (let i = 0; i + 3 < p.length; i += 2) {
      const [dx, dy] = [p[i + 2] - p[i], p[i + 3] - p[i + 1]];
      const lungo = dx * dx + dy * dy;
      const t = lungo > 0 ? Math.min(1, Math.max(0, ((x - p[i]) * dx + (y - p[i + 1]) * dy) / lungo)) : 0;
      const distanza = Math.hypot(x - p[i] - dx * t, y - p[i + 1] - dy * t) - strada.l / 2;
      if (distanza < migliore) [migliore, nome] = [distanza, indice.pianta.nomi[strada.n]];
    }
  }
  return migliore < 60 ? nome : '';
}

function luogoVicino(indice) {
  let [migliore, nome] = [35, ''];
  for (const luogo of indice.luoghi) {
    const distanza = Math.hypot(luogo.verso[0] - occhio.x, luogo.verso[1] - occhio.y);
    if (distanza < migliore) [migliore, nome] = [distanza, luogo.nome];
  }
  return nome;
}

// ------------------------------------------------------------------ avvio

async function avvia() {
  const tela = $('scena');
  let pittore;
  try {
    pittore = new THREE.WebGLRenderer({ canvas: tela, antialias: !leggera, powerPreference: 'high-performance', preserveDrawingBuffer: prova });
  } catch {
    throw new Error('questo browser non riesce a disegnare in 3D (WebGL)');
  }
  const densita = Math.min(devicePixelRatio || 1, leggera ? 1.5 : 2);
  pittore.setPixelRatio(densita);
  pittore.toneMapping = THREE.ACESFilmicToneMapping;
  pittore.toneMappingExposure = 0.86;
  pittore.shadowMap.enabled = true;
  tela.addEventListener('webglcontextlost', (evento) => {
    evento.preventDefault();
    guasto(new Error('la scheda video ha perso la scena: ricarica la pagina'));
  });
  tela.addEventListener('webglcontextrestored', () => location.reload());

  stato('Leggo la mappa…', 0.02);
  const risposta = await fetch(qui('dati/citta.json'));
  if (!risposta.ok) throw new Error(`la mappa non si scarica (${risposta.status})`);
  const indice = await risposta.json();
  $('crediti').textContent = indice.crediti;
  document.title = indice.nome;

  // Le immagini intanto che arriva la città.
  const finezza = Math.min(leggera ? 4 : 8, pittore.capabilities.getMaxAnisotropy());
  const cartella = leggera ? 'dati/tex512' : 'dati/tex';
  const chieste = new Map();
  const chiedi = (nome) => {
    if (!chieste.has(nome)) chieste.set(nome, scaricaFigure(nome, indice.superfici[nome]));
    return chieste.get(nome);
  };
  const scaricaFigure = async (nome, fatti) => {
    const [colori, rilievo, fori, velo] = await Promise.all([
      immagine(`${cartella}/${nome}_c.jpg`, true, finezza),
      fatti.rilievo && !leggera ? immagine(`${cartella}/${nome}_n.jpg`, false, finezza) : null,
      fatti.soglia ? ritaglio(`${cartella}/${nome}_a.png`, finezza) : null,
      fatti.velo ? immagine(`${cartella}/${nome}_v.jpg`, false, finezza) : null,
    ]);
    for (const figura of [colori, rilievo, fori, velo]) figura?.repeat.set(fatti.ripetizioni, fatti.ripetizioni);
    return { colori, rilievo, fori, velo };
  };
  // `figura`: la superficie si disegna con le immagini di un'altra (un'insegna luminosa con quelle di una spenta).
  const figure = Promise.all(Object.entries(indice.superfici).map(async ([nome, fatti]) => [nome, await chiedi(fatti.figura ?? nome)]));
  const dati = await scarica('dati', indice.blocco, (parte) => stato('Scarico la città…', 0.05 + parte * 0.75));
  stato('Preparo la città…', 0.86);
  // Ciò che gli shader chiedono di notte: riempito la prima volta che qualcuno l'accende.
  const uniformi = {
    uPianta: { value: null },
    uRiquadro: { value: new THREE.Vector4(0, 0, 1, 1) },
    uQuote: { value: new THREE.Vector2(0, 1) },
    uLampada: { value: new THREE.Color(0) },
    uQuanti: { value: 0 },
    uVicino: { value: new THREE.Vector4(0, 0, 0, 0) },
    uPosto: { value: Array.from({ length: FARI }, () => new THREE.Vector4(0, 0, 0, 1)) },
    uVerso: { value: Array.from({ length: FARI }, () => new THREE.Vector4(0, 1, 0, 1)) },
    uColore: { value: Array.from({ length: FARI }, () => new THREE.Color(0)) },
    uAltezza: { value: 1 },
    uSpecchiata: { value: null },
    uDaSotto: { value: new THREE.Matrix4() },
    uPelo: { value: new THREE.Vector2(0, 0) },
  };
  const delGiorno = await preparaGiorno(indice, dati, (parte) => scarica('dati', parte, () => {}));
  const materiali = Object.fromEntries((await figure).map(([nome, f]) => [nome, senzaRipetersi(alGiorno(allaNotte(materiale(nome, indice.superfici[nome], f), nome, uniformi), SPECCHI.has(nome), delGiorno), nome)]));
  // Fanno ombra tutte le facce, non solo quelle di dietro (il modo di three.js): così il sole lo fermano il tetto e il
  // muro che guarda il sole, e non l'anta di una porta a un palmo dalla sua spalletta.
  for (const fatto of Object.values(materiali)) fatto.shadowSide = THREE.DoubleSide;
  if (materiali.water) chiSpecchia(materiali.water, uniformi);

  // --- il mondo: scena, luce, cielo
  const scena = new THREE.Scene();
  const colori = { zenit: new THREE.Color(0x2f6fc0), orizzonte: new THREE.Color(0xb9d6f2), terra: new THREE.Color(0x9a9082) };
  scena.fog = new THREE.Fog(foschia(colori.orizzonte, pittore), ...VISTA.nebbia);
  const versoSole = new THREE.Vector3(...indice.sole).normalize();
  const nubi = nuvole(pittore);
  const volta = cielo(versoSole, colori, 1, nubi);
  scena.add(volta);
  const sole = new THREE.DirectionalLight(GIORNO.sole, GIORNO.forza);
  scena.add(sole, sole.target);
  // Di giorno la luce dell'ombra la danno gli shader (`LUCE_DIURNA`); l'emisfero serve alla notte e a ciò che non li ha.
  const volto = new THREE.HemisphereLight(GIORNO.cielo, GIORNO.suolo, GIORNO.volta);
  scena.add(volto);
  // Il cielo nei riflessi di vetri e acqua (non come luce: vedi `cieloSoloNeiRiflessi`).
  const riflesso = (tinte) => {
    const intorno = new THREE.Scene();
    intorno.add(cielo(versoSole, tinte, 0, nubi));
    const lente = new THREE.PMREMGenerator(pittore);
    const fatto = lente.fromScene(intorno, 0, 1, 1000).texture;
    lente.dispose();
    return fatto;
  };
  if (!leggera) {
    scena.environment = riflesso(colori);
    scena.environmentIntensity = 0.8;
  }
  const ombre = sole.shadow;
  ombre.mapSize.set(leggera ? 2048 : 4096, leggera ? 2048 : 4096);
  ombre.radius = 1.4; // il bordo, in punti della mappa: il sole non è un punto, e a scalini si vedrebbe la griglia
  sole.castShadow = richieste.get('ombre') !== 'no';
  // Il sole sta fermo: la mappa d'ombra si rifà solo quando ci si è spostati, non a ogni fotogramma.
  pittore.shadowMap.autoUpdate = false;

  const camera = new THREE.PerspectiveCamera(68, 1, 0.25, 9000);
  camera.rotation.order = 'YXZ';
  const pezzi = costruisci(indice, dati, materiali, scena);
  const fronde = chiome(indice, dati, materiali, scena);

  // --- giorno e notte
  const giorno = { sole: sole.intensity, volto: [volto.color.clone(), volto.groundColor.clone(), volto.intensity], nebbia: scena.fog.color.clone(), riflesso: scena.environment, forzaRiflesso: scena.environmentIntensity };
  let [notte, ombreVolute, pronta] = [false, sole.castShadow, null];

  // Ciò che la notte ha in più si scarica e si prepara solo a chi l'accende.
  async function preparaNotte() {
    const luci = leggiLuci(indice);
    const p = indice.luci?.pianta;
    if (p) {
      const punti = rimettiInsieme(new Uint8Array(await scarica('dati', p, () => {})), p);
      const pianta = new THREE.DataTexture(punti, p.colonne, p.righe, THREE.RGBAFormat);
      pianta.magFilter = THREE.LinearFilter;
      // Le copie sempre più piccole servono al bagliore.
      pianta.minFilter = THREE.LinearMipmapLinearFilter;
      pianta.generateMipmaps = true;
      pianta.needsUpdate = true;
      uniformi.uPianta.value = pianta;
      uniformi.uRiquadro.value.set(p.x, p.y, p.colonne * p.lato, p.righe * p.lato);
      uniformi.uQuote.value.set(p.basso, p.alto - p.basso);
    }
    const lampione = luci.find((l) => l.tipo === 'lampione' || l.tipo === 'lanterna');
    if (lampione) uniformi.uLampada.value.copy(lampione.colore).multiplyScalar(NOTTE.lampioni);
    for (const { pezzo, m } of pezzi) {
      const quante = { window: NOTTE.finestre[0], glass: NOTTE.finestre[1] }[m.superficie];
      if (quante) pezzo.geometry.setAttribute('accesa', finestreAccese(m, dati, quante));
    }
    const soloDiNotte = new THREE.Group();
    // Un'insegna è già grande e accesa: un alone tondo in mezzo la coprirebbe.
    soloDiNotte.add(aloni(luci.filter((l) => l.tipo !== 'insegna'), uniformi), paliDiNotte(luci));
    scena.add(soloDiNotte);
    const tinte = { zenit: new THREE.Color(NOTTE.zenit), orizzonte: new THREE.Color(NOTTE.orizzonte), terra: new THREE.Color(NOTTE.terra) };
    return { soloDiNotte, tinte, riflesso: leggera ? null : riflesso(tinte), fari: luci.filter((l) => l.tipo === 'faro'), scelti: null };
  }

  // I fari più vicini a chi guarda, e il cerchio fuori dal quale non serve nemmeno chiederselo.
  function scegliFari(dove) {
    if (!pronta || (pronta.scelti && pronta.scelti.distanceTo(dove) < 12)) return;
    pronta.scelti = dove.clone();
    const lontano = (f) => Math.hypot(f.posto[0] - dove.x, f.posto[2] - dove.z);
    const vicini = pronta.fari.toSorted((a, b) => lontano(a) - lontano(b)).slice(0, FARI);
    const riquadro = new THREE.Box3();
    vicini.forEach((faro, i) => {
      const posto = new THREE.Vector3(...faro.posto);
      riquadro.union(new THREE.Box3().setFromCenterAndSize(posto, new THREE.Vector3(1, 1, 1).multiplyScalar(faro.portata * 2)));
      uniformi.uPosto.value[i].set(...faro.posto, faro.portata);
      uniformi.uVerso.value[i].set(...faro.verso, faro.cono);
      uniformi.uColore.value[i].copy(faro.colore).multiplyScalar(NOTTE.fari);
    });
    uniformi.uQuanti.value = vicini.length;
    const cerchio = riquadro.getBoundingSphere(new THREE.Sphere());
    uniformi.uVicino.value.set(...cerchio.center.toArray(), vicini.length > 0 ? cerchio.radius : 0);
  }

  async function accendi(si) {
    if (si && !pronta) pronta = await preparaNotte();
    notte = si;
    for (const fatto of Object.values(materiali)) {
      if (si) fatto.defines.NOTTE = 1;
      else delete fatto.defines.NOTTE;
      if (fatto.isMeshLambertMaterial && fatto === materiali.water) fatto.emissiveIntensity = si ? 0.04 : 1;
      fatto.needsUpdate = true;
    }
    const tinte = si ? pronta.tinte : colori;
    volta.material.uniforms.uZenit.value = tinte.zenit;
    volta.material.uniforms.uOrizzonte.value = tinte.orizzonte;
    volta.material.uniforms.uTerra.value = tinte.terra;
    volta.material.uniforms.uDisco.value = si ? 0 : 1;
    volta.material.uniforms.uAlone.value = si ? 0 : 1;
    volta.material.uniforms.uVelo.value = si ? 0 : 1;
    ombreDaRifare();
    scena.fog.color.copy(si ? foschia(tinte.orizzonte, pittore) : giorno.nebbia);
    sole.intensity = si ? 0 : giorno.sole;
    sole.castShadow = !si && ombreVolute;
    volto.color.copy(si ? new THREE.Color(0x586698) : giorno.volto[0]);
    volto.groundColor.copy(si ? new THREE.Color(0x14161f) : giorno.volto[1]);
    volto.intensity = si ? NOTTE.ambiente : giorno.volto[2];
    scena.environment = si ? pronta.riflesso : giorno.riflesso;
    scena.environmentIntensity = si ? 1 : giorno.forzaRiflesso;
    if (pronta) pronta.soloDiNotte.visible = si;
    segna();
  }

  // --- chi cammina
  const numeri = indice.ostacoli.numeri;
  const ostacoli = new Float32Array(dati, indice.ostacoli.da, indice.ostacoli.quanti * numeri);
  const suolo = terreno(indice, dati);
  const mondo = {
    passo: indice.passo,
    confini: indice.confini,
    ostacoli,
    griglia: griglia(ostacoli, indice.ostacoli.quanti, numeri),
    pavimenti: pavimenti(indice.pavimenti),
    soccorso: indice.ostacoli.soccorso,
    suolo,
    tetti: tetti(pezzi, dati, suolo),
    liberi: indice.liberi,
    celleLibere: new Uint8Array(dati, indice.liberi.da, Math.ceil((indice.liberi.colonne * indice.liberi.righe) / 8)),
  };
  [occhio.x, occhio.y] = indice.partenza;
  posa(mondo);

  function vai(x, y, verso) {
    [occhio.x, occhio.y] = puntoLibero(mondo, x, y);
    [occhio.vx, occhio.vy, occhio.salita, occhio.quota, occhio.volo] = [0, 0, 0, 0, false];
    posa(mondo);
    occhio.sguardo = 0;
    if (verso && Math.hypot(verso[0] - occhio.x, verso[1] - occhio.y) > 1.5) {
      occhio.direzione = Math.atan2(-(verso[0] - occhio.x), verso[1] - occhio.y);
      // Davanti a un monumento si alza un poco lo sguardo.
      occhio.sguardo = 0.12;
    }
    segna();
  }

  // Il salto: si va dove si guarda (o dove punta il mouse, se il browser non lo cattura). A piedi si
  // arriva in piedi su ciò che regge lì, un metro e mezzo fuori dal muro che si è colpito; in volo si arriva
  // con gli occhi sul punto. Il cielo non porta da nessuna parte.
  const mira = new THREE.Raycaster();
  function salta(nx, ny) {
    camera.updateMatrixWorld();
    mira.setFromCamera(new THREE.Vector2(nx, ny), camera);
    const colpo = primoColpo(pezzi, dati, mira.ray.origin.toArray(), mira.ray.direction.toArray());
    if (!colpo) return false;
    const [punto, fuori] = [colpo.punto, colpo.faccia];
    const piano = Math.abs(fuori[1]) > 0.7;
    const scarto = piano ? 0 : 1.5;
    let [x, y] = [punto[0] + fuori[0] * scarto, -(punto[2] + fuori[2] * scarto)];
    [occhio.vx, occhio.vy, occhio.salita, occhio.ritardo] = [0, 0, 0, 0];
    if (occhio.volo) {
      const suolo = mondo.suolo(x, y);
      const quota = punto[1] - suolo - (piano ? 0 : mondo.passo.occhi);
      [occhio.x, occhio.y, occhio.terra, occhio.pavimento] = [x, y, suolo, false];
      occhio.quota = Math.min(mondo.passo.soffitto, Math.max(0, quota));
    } else {
      // Su un tetto si arriva dove si è puntato; altrove, nel punto libero più vicino.
      const sulTetto = piano && punto[1] > mondo.suolo(x, y) + SUL_TETTO && mondo.tetti.sopra(x, y, punto[1] + 0.05).quota > punto[1] - 0.1;
      if (!sulTetto) [x, y] = puntoLibero(mondo, x, y);
      const sotto = sostegno(mondo, x, y, punto[1] + 0.05);
      [occhio.x, occhio.y, occhio.quota, occhio.terra, occhio.pavimento] = [x, y, 0, sotto.quota, sotto.pavimento];
    }
    segna();
    return true;
  }

  function volo() {
    // Come `Walker::toggle_flight`: scendendo sull'acqua o dentro una casa si atterra sul libero più vicino. Sopra un
    // tetto si scende sul tetto.
    const piedi = occhio.terra + occhio.quota;
    const sulTetto = piedi > mondo.suolo(occhio.x, occhio.y) + SUL_TETTO && mondo.tetti.sopra(occhio.x, occhio.y, piedi + 0.3).quota > -Infinity;
    if (occhio.volo && !sulTetto && !libero(mondo, occhio.x, occhio.y)) {
      [occhio.x, occhio.y] = puntoLibero(mondo, occhio.x, occhio.y);
      [occhio.vx, occhio.vy] = [0, 0];
      occhio.terra = mondo.suolo(occhio.x, occhio.y);
    }
    occhio.volo = !occhio.volo;
    occhio.salita = 0;
    if (occhio.volo) {
      // Da un pavimento si decolla all'altezza di quel pavimento.
      const suolo = mondo.suolo(occhio.x, occhio.y);
      [occhio.quota, occhio.terra, occhio.ritardo, occhio.pavimento] = [occhio.terra + occhio.quota - suolo, suolo, 0, false];
    }
    segna();
  }

  function segna() {
    document.body.classList.toggle('volo', occhio.volo);
    $('t-volo').classList.toggle('attivo', occhio.volo);
    $('t-ombre').classList.toggle('attivo', ombreVolute);
    $('t-notte').classList.toggle('attivo', notte);
  }

  // --- disegno
  const scalaPianta = leggera ? 1 : 1.5;
  const pianta = disegnaPianta(indice, scalaPianta);
  let fotogramma = 0;
  const specchia = specchioDAcqua(pezzi, uniformi);

  function misura() {
    const [largo, altezza] = [innerWidth, innerHeight];
    pittore.setSize(largo, altezza, false);
    camera.aspect = largo / altezza;
    // Su uno schermo stretto (telefono in piedi) l'angolo si allarga, o si vedrebbe un corridoio.
    const mezzo = Math.tan((34 * Math.PI) / 180);
    camera.fov = camera.aspect >= 1.3 ? 68 : Math.min(100, (2 * Math.atan((mezzo * 1.3) / camera.aspect) * 180) / Math.PI);
    camera.updateProjectionMatrix();
    uniformi.uAltezza.value = altezza * densita;
    const mini = $('minimappa');
    mini.width = mini.height = Math.round(mini.clientWidth * Math.min(devicePixelRatio || 1, 2));
  }

  // Le ombre coprono un quadrato attorno a chi guarda, più largo salendo, e lo seguono a scatti di un sesto: fra uno
  // scatto e l'altro la mappa d'ombra è quella di prima e non costa niente. Più in là vale `cielo-1-….bin`.
  const OMBRA = leggera ? 90 : 130;
  const SCOSTO = 1.8;
  let stesa = null;
  function ombreDaRifare() {
    stesa = null;
  }
  function stendiOmbre(suolo) {
    const raggio = Math.min(640, OMBRA + Math.ceil((occhio.quota * 2.2) / 40) * 40);
    const passo = raggio / 6;
    const [cx, cy] = [Math.round(occhio.x / passo) * passo, Math.round(occhio.y / passo) * passo];
    if (!sole.castShadow) {
      delGiorno.uOmbre.value.w = 0;
      sole.position.copy(versoSole);
      sole.target.position.set(0, 0, 0);
      stesa = null;
      return;
    }
    const chiave = `${raggio} ${cx} ${cy}`;
    if (chiave === stesa) return;
    stesa = chiave;
    const lente = ombre.camera;
    [lente.left, lente.right, lente.top, lente.bottom] = [-raggio, raggio, raggio, -raggio];
    [lente.near, lente.far] = [1, 2 * raggio + 500];
    lente.updateProjectionMatrix();
    // Quanto ci si scosta dalla superficie per non farsi ombra da soli: in proporzione al punto della mappa, più un
    // dito verso il sole. Di più, e la luce filtrerebbe al piede dei muri e nelle spallette.
    ombre.normalBias = ((2 * raggio) / ombre.mapSize.x) * SCOSTO;
    ombre.bias = -0.015 / (lente.far - lente.near);
    sole.target.position.set(cx, suolo, -cy);
    sole.position.copy(sole.target.position).addScaledVector(versoSole, raggio + 250);
    delGiorno.uOmbre.value.set(cx, -cy, 0, raggio * 0.95);
    pittore.shadowMap.needsUpdate = true;
  }

  function disegna() {
    // I piedi su ciò che li regge (suolo o pavimento); volando, la quota è sopra il suolo.
    const suolo = mondo.suolo(occhio.x, occhio.y);
    camera.position.set(occhio.x, occhio.terra + occhio.quota + occhio.ritardo + mondo.passo.occhi, -occhio.y);
    camera.rotation.set(occhio.sguardo, occhio.direzione, 0);
    volta.position.copy(camera.position);
    if (notte) scegliFari(camera.position);
    for (const p of pezzi) {
      if (p.limite === Infinity) continue;
      const portata = p.limite + p.raggio + occhio.quota * 0.5;
      p.pezzo.visible = (p.cx - camera.position.x) ** 2 + (p.cz - camera.position.z) ** 2 < portata * portata;
    }
    fronde?.aggiorna(camera.position, VISTA.verde + occhio.quota * 0.5);
    stendiOmbre(suolo);
    if (notte || !leggera) specchia(pittore, scena, camera, volta);
    else uniformi.uPelo.value.y = 0;
    pittore.render(scena, camera);
    if (fotogramma % 3 === 0) disegnaMinimappa(pianta, indice, scalaPianta);
    if (fotogramma % 20 === 0) {
      $('via').textContent = occhio.volo && occhio.quota > 30 ? `${Math.round(occhio.quota)} m sopra ${indice.nome}` : stradaVicina(indice);
      $('luogo').textContent = luogoVicino(indice);
    }
    fotogramma++;
  }

  // --- pannelli
  const elenco = $('elenco');
  const tipi = [['piazza', 'Piazze'], ['monumento', 'Monumenti'], ['chiesa', 'Chiese'], ['altro', 'Altri luoghi']];
  for (const [tipo, titolo] of tipi) {
    const luoghi = indice.luoghi.filter((luogo) => luogo.tipo === tipo).sort((a, b) => a.nome.localeCompare(b.nome, 'it'));
    if (luoghi.length === 0) continue;
    elenco.append(Object.assign(document.createElement('h2'), { textContent: titolo }));
    for (const luogo of luoghi) {
      const voce = Object.assign(document.createElement('button'), { type: 'button', textContent: luogo.nome });
      voce.addEventListener('click', () => {
        vai(luogo.x, luogo.y, luogo.verso);
        pannello(null);
      });
      elenco.append(voce);
    }
  }
  let daSchermo = null;
  // Un pannello alla volta: chiamato di nuovo con lo stesso nome lo chiude.
  const pannelli = { pianta: ['aperta', 't-mappa'], elenco: ['aperto', 't-luoghi'], info: ['aperto', 't-info'] };
  function pannello(quale) {
    const apre = quale in pannelli && !$(quale).classList.contains(pannelli[quale][0]);
    for (const [nome, [classe, tasto]] of Object.entries(pannelli)) {
      $(nome).classList.toggle(classe, apre && nome === quale);
      $(tasto).classList.toggle('attivo', apre && nome === quale);
    }
    if (apre) document.exitPointerLock?.();
    daSchermo = apre && quale === 'pianta' ? disegnaPiantaGrande(pianta, indice) : null;
  }
  $('pianta').addEventListener('click', (evento) => {
    const punto = daSchermo?.(evento.clientX, evento.clientY);
    if (punto) vai(...punto);
    pannello(null);
  });
  $('minimappa').addEventListener('click', () => pannello('pianta'));
  $('t-mappa').addEventListener('click', () => pannello('pianta'));
  $('t-luoghi').addEventListener('click', () => pannello('elenco'));
  $('t-info').addEventListener('click', () => pannello('info'));
  $('info').addEventListener('click', () => pannello(null));
  $('t-volo').addEventListener('click', volo);
  $('t-ombre').addEventListener('click', () => {
    // Di notte non c'è sole: la scelta vale da quando torna giorno.
    ombreVolute = !ombreVolute;
    sole.castShadow = ombreVolute && !notte;
    segna();
  });
  $('t-notte').addEventListener('click', async () => {
    const tasto = $('t-notte');
    if (tasto.disabled) return;
    [tasto.disabled, tasto.textContent] = [true, notte ? 'Giorno…' : 'Accendo…'];
    try {
      // Il tempo di scrivere sul tasto: poi gli shader si rifanno, e su un telefono è un attimo di fermo.
      await new Promise((fatto) => setTimeout(fatto, 40));
      await accendi(!notte);
    } catch (errore) {
      console.error(errore);
    } finally {
      [tasto.disabled, tasto.textContent] = [false, 'Notte'];
    }
  });
  $('t-qualita').textContent = leggera ? 'Qualità: leggera' : 'Qualità: alta';
  $('t-qualita').addEventListener('click', () => {
    ricordo.scrivi('qualita', leggera ? 'alta' : 'leggera');
    if (richieste.has('q')) {
      richieste.delete('q');
      location.search = richieste.toString();
    } else {
      location.reload();
    }
  });

  // --- tastiera
  const leggi = () => {
    const t = comandi.tasti;
    const premuto = (...codici) => (codici.some((codice) => t.has(codice)) ? 1 : 0);
    if (!comandi.levetta) {
      comandi.avanti = premuto('KeyW', 'ArrowUp') - premuto('KeyS', 'ArrowDown');
      comandi.lato = premuto('KeyD') - premuto('KeyA');
      comandi.veloce = premuto('ShiftLeft', 'ShiftRight') === 1;
    }
    comandi.su = premuto('Space', 'tasto-su') - (occhio.volo ? premuto('KeyC', 'ControlLeft', 'tasto-giu') : 0);
    comandi.giro = premuto('ArrowLeft') - premuto('ArrowRight');
  };
  addEventListener('keydown', (evento) => {
    if (evento.repeat) return;
    if (['Space', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(evento.code)) evento.preventDefault();
    comandi.tasti.add(evento.code);
    if (evento.code === 'KeyF') volo();
    if (evento.code === 'KeyM') pannello('pianta');
    if (evento.code === 'KeyL') pannello('elenco');
    if (evento.code === 'KeyI') pannello('info');
    if (evento.code === 'KeyO') $('t-ombre').click();
    if (evento.code === 'KeyN') $('t-notte').click();
    if (evento.code === 'KeyH') document.body.classList.toggle('nascosto');
    if (evento.code === 'Escape') pannello(null);
    leggi();
  });
  addEventListener('keyup', (evento) => {
    comandi.tasti.delete(evento.code);
    leggi();
  });
  addEventListener('blur', () => {
    comandi.tasti.clear();
    leggi();
  });

  // --- mouse e dita: col puntatore catturato si guarda muovendo, altrimenti trascinando
  let trascina = null;
  tela.addEventListener('pointerdown', (evento) => {
    trascina = { dito: evento.pointerId, x: evento.clientX, y: evento.clientY, strada: 0 };
    tela.setPointerCapture?.(evento.pointerId);
  });
  // Un clic vero (senza trascinare) cattura il mouse; a mouse catturato il clic sinistro porta dove si
  // guarda. Dove il browser non concede la cattura si continua trascinando, e il clic porta dove punta.
  let [fermo, catturabile, tocco] = [true, true, 0];
  const saltaSotto = (evento) => {
    const r = tela.getBoundingClientRect();
    salta(((evento.clientX - r.left) / r.width) * 2 - 1, 1 - ((evento.clientY - r.top) / r.height) * 2);
  };
  document.addEventListener('pointerlockerror', () => {
    catturabile = false;
  });
  tela.addEventListener('click', (evento) => {
    if (evento.pointerType === 'touch' || evento.button !== 0 || prova || !fermo) return;
    if (document.pointerLockElement === tela) {
      salta(0, 0);
    } else if (!catturabile || !tela.requestPointerLock) {
      saltaSotto(evento);
    } else {
      try {
        tela.requestPointerLock()?.catch?.(() => {
          catturabile = false;
        });
      } catch {
        catturabile = false;
      }
    }
  });
  tela.addEventListener('pointermove', (evento) => {
    if (document.pointerLockElement === tela) {
      guarda(-evento.movementX * 0.0022, -evento.movementY * 0.0022, mondo);
    } else if (trascina?.dito === evento.pointerId) {
      // Trascinando si sposta la scena sotto il dito: il mondo segue la mano.
      guarda((evento.clientX - trascina.x) * 0.0046, (evento.clientY - trascina.y) * 0.0046, mondo);
      trascina.strada += Math.abs(evento.clientX - trascina.x) + Math.abs(evento.clientY - trascina.y);
      [trascina.x, trascina.y] = [evento.clientX, evento.clientY];
    }
  });
  for (const fine of ['pointerup', 'pointercancel']) {
    tela.addEventListener(fine, (evento) => {
      if (trascina?.dito !== evento.pointerId) return;
      fermo = trascina.strada < 6;
      trascina = null;
      // Con le dita: due tocchi fermi di seguito portano dove si è toccato.
      if (evento.pointerType !== 'touch' || fine !== 'pointerup' || !fermo) return;
      const ora = performance.now();
      if (ora - tocco < 350) saltaSotto(evento);
      tocco = ora - tocco < 350 ? 0 : ora;
    });
  }

  // --- la levetta per chi usa le dita
  const levetta = $('levetta');
  const muovi = (evento) => {
    const r = levetta.getBoundingClientRect();
    let [dx, dy] = [(evento.clientX - r.left - r.width / 2) / (r.width / 2), (evento.clientY - r.top - r.height / 2) / (r.height / 2)];
    const lungo = Math.hypot(dx, dy);
    if (lungo > 1) [dx, dy] = [dx / lungo, dy / lungo];
    [comandi.lato, comandi.avanti, comandi.veloce] = [dx, -dy, lungo > 0.92];
    levetta.firstElementChild.style.transform = `translate(${dx * 36}px, ${dy * 36}px)`;
  };
  levetta.addEventListener('pointerdown', (evento) => {
    comandi.levetta = evento.pointerId;
    levetta.setPointerCapture(evento.pointerId);
    muovi(evento);
  });
  levetta.addEventListener('pointermove', (evento) => {
    if (comandi.levetta === evento.pointerId) muovi(evento);
  });
  for (const fine of ['pointerup', 'pointercancel']) {
    levetta.addEventListener(fine, (evento) => {
      if (comandi.levetta !== evento.pointerId) return;
      comandi.levetta = undefined;
      [comandi.lato, comandi.avanti, comandi.veloce] = [0, 0, false];
      levetta.firstElementChild.style.transform = '';
    });
  }
  for (const [id, codice] of [['t-su', 'tasto-su'], ['t-giu', 'tasto-giu']]) {
    $(id).addEventListener('pointerdown', () => {
      comandi.tasti.add(codice);
      leggi();
    });
    for (const fine of ['pointerup', 'pointercancel', 'pointerleave']) {
      $(id).addEventListener(fine, () => {
        comandi.tasti.delete(codice);
        leggi();
      });
    }
  }

  // --- si parte: il primo fotogramma manda tutto alla scheda video, così dopo non ci sono scatti
  addEventListener('resize', () => {
    misura();
    if (daSchermo) daSchermo = disegnaPiantaGrande(pianta, indice);
    if (prova) disegna();
  });
  misura();
  segna();
  leggi();
  for (const p of pezzi) p.pezzo.frustumCulled = false;
  if (fronde) fronde.tutte.perObjectFrustumCulled = false;
  disegna();
  for (const p of pezzi) p.pezzo.frustumCulled = true;
  if (fronde) fronde.tutte.perObjectFrustumCulled = true;
  stato('Eccoci.', 1);
  $('attesa').style.display = 'none';

  if (prova) {
    // Per i controlli: si sposta l'occhio, si chiede un fotogramma, si guarda.
    window.rimini = {
      occhio,
      indice,
      vai,
      volo,
      salta,
      pannello,
      // Per tarare la luce contro una fotografia senza ricaricare la pagina.
      luce: { sole, volto, scena, pittore, delGiorno, materiali, THREE },
      triangoli: () => pittore.info.render.triangles,
      suolo: mondo.suolo,
      ostacoli,
      sopra: mondo.tetti.sopra,
      notte: accendi,
      tono(quale, esposizione) {
        pittore.toneMapping = THREE[quale];
        pittore.toneMappingExposure = esposizione;
        scena.traverse((cosa) => {
          if (cosa.material) cosa.material.needsUpdate = true;
        });
      },
      metti(x, y, bussola, sguardo, quota) {
        Object.assign(occhio, { x, y, direzione: (-bussola * Math.PI) / 180, sguardo: (sguardo * Math.PI) / 180, quota, volo: quota > 0, vx: 0, vy: 0, salita: 0 });
        posa(mondo);
        segna();
      },
      cammina(secondi, avanti, lato, salta = 0) {
        Object.assign(comandi, { avanti, lato, su: salta });
        for (let i = 0; i < secondi * mondo.passo.al_secondo; i++) passo(mondo);
        Object.assign(comandi, { avanti: 0, lato: 0, su: 0 });
      },
      // A piedi in un punto, come chi ci arriva dalla mappa ma senza spostarlo sul libero più vicino.
      aPiedi(x, y, bussola, sguardo = 0) {
        Object.assign(occhio, { x, y, direzione: (-bussola * Math.PI) / 180, sguardo: (sguardo * Math.PI) / 180, quota: 0, volo: false, vx: 0, vy: 0, salita: 0 });
        posa(mondo);
        segna();
      },
      sostegno: (x, y, piedi) => sostegno(mondo, x, y, piedi),
      libero: (x, y) => libero(mondo, x, y),
      scatta() {
        fotogramma = 0;
        disegna();
      },
    };
    document.body.dataset.pronta = 'si';
    return;
  }

  let [prima, resto] = [performance.now(), 0];
  const dt = 1 / mondo.passo.al_secondo;
  const giro = (ora) => {
    resto += Math.min((ora - prima) / 1000, 0.1);
    prima = ora;
    if (comandi.giro) guarda(comandi.giro * 1.9 * Math.min(resto, 0.1), 0, mondo);
    let passi = 0;
    for (; resto >= dt && passi < 24; passi++, resto -= dt) passo(mondo);
    if (passi === 24) resto = 0;
    mondo.tetti.prepara(occhio.x, occhio.y);
    disegna();
    requestAnimationFrame(giro);
  };
  requestAnimationFrame(giro);
}

avvia().catch(guasto);
