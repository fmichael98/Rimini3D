// Prova che sui tetti si cammina: si lascia cadere da 40 m e si va avanti fino a scendere.
// Uso: node tetti.js <indirizzo, con ?prova> <cartella>
const { chromium } = require('playwright');
const CHROME = process.env.CHROME || undefined; // il Chrome da usare; senza, quello di Playwright
(async () => {
  const [url, out] = process.argv.slice(2);
  const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-background-networking', '--disable-sync', '--disable-component-update', '--no-first-run', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 } })).newPage();
  page.on('pageerror', (e) => console.log('ERR', e.message));
  await page.goto(url);
  await page.waitForFunction(() => document.body.dataset.pronta === 'si', null, { timeout: 200000 });
  for (const [nome, x, y, b] of [['garampi', -118, 30, 50], ['casa', 60, -205, 120], ['casa2', 45, -165, 30], ['duomo', 195, -120, 40], ['castello', -330, -110, 90]]) {
    const r = await page.evaluate(([x, y, b]) => {
      const o = rimini.occhio; const q = () => [o.x.toFixed(1), o.y.toFixed(1), (o.terra + o.quota - rimini.suolo(o.x, o.y)).toFixed(2)].join(' ');
      rimini.metti(x, y, b, -10, 40); const t = performance.now(); rimini.volo(); rimini.cammina(0.02, 0, 0); const ms = performance.now() - t;
      rimini.cammina(5, 0, 0); const giu = q(); const passi = [];
      for (let i = 0; i < 14; i++) { rimini.cammina(1, 1, 0); passi.push(q()); }
      return { ms: ms.toFixed(0), giu, passi };
    }, [x, y, b]);
    console.log(nome, r.ms, 'ms | atterra', r.giu, '|', r.passi.join(' > '));
    await page.evaluate(([x, y, b]) => { rimini.metti(x, y, b, -12, 40); rimini.volo(); rimini.cammina(6, 0, 0); rimini.cammina(1, 1, 0); rimini.scatta(); }, [x, y, b]);
    await page.screenshot({ path: `${out}/tetto-${nome}.png` });
  }
  await browser.close();
})();
