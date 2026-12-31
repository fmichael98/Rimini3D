// Prova che sopra le cose disegnate si sta in piedi: per un ostacolo su nove, alto meno di tre metri, guarda se la sua cima
// regge i piedi. Dice, per materia, quanti sì e quanti no. Uso: node sali.js <indirizzo, con ?prova>
const { chromium } = require('playwright');
const CHROME = process.env.CHROME || undefined; // il Chrome da usare; senza, quello di Playwright
(async () => {
  const [url] = process.argv.slice(2);
  const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-background-networking', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const page = await (await browser.newContext({ viewport: { width: 640, height: 360 } })).newPage();
  page.on('pageerror', (e) => console.log('ERRORE', e.message));
  await page.goto(url);
  await page.waitForFunction(() => document.body.dataset.pronta === 'si', null, { timeout: 200000 });
  const r = await page.evaluate(async () => {
    const i = rimini.indice, o = rimini.occhio, n = i.ostacoli.numeri;
    const ost = rimini.ostacoli; const out = {}; const no = [];
    if (!ost) return Object.keys(rimini);
    const materie = i.materie; let k = 0;
    for (let q = 0; q < ost.length; q += n) {
      const [ax, ay, bx, by, nx, ny, piede, cima, bit, mat] = ost.slice(q, q + n);
      if (!isFinite(cima) || bit & 2) continue;
      const lungo = Math.hypot(bx - ax, by - ay);
      const dentro = bit & 1 && lungo > 0.5 ? 0 : 0.06;
      const [x, y] = [(ax + bx) / 2 - nx * dentro, (ay + by) / 2 - ny * dentro];
      const suolo = rimini.suolo(x, y); const alto = bit & 4 ? cima - suolo : cima;
      if (alto < 0.35 || alto > 3 || isFinite(piede) && piede > (bit & 4 ? suolo + 1 : 1)) continue;
      if (k++ % 9) continue;
      const nome = (materie[mat] && (materie[mat].nome || materie[mat])) + '';
      const s = rimini.sopra(x, y, suolo + alto + 0.3).quota - suolo;
      const ok = s >= alto - 0.3; const c = (out[nome] ??= [0, 0]); c[ok ? 0 : 1]++;
      if (!ok && no.filter((v) => v.startsWith(nome)).length < 6) no.push([nome, x.toFixed(1), y.toFixed(1), 'alto', alto.toFixed(2), 'regge', s.toFixed(2)].join(' '));
    }
    return [out, no];
  });
  console.log(JSON.stringify(r[0] ?? r, null, 1)); (r[1] ?? []).forEach?.((v) => console.log(v)); if (!r[1]?.forEach) console.log(r);
  await browser.close();
})();
