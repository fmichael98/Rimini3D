// Apre la pagina senza schermo, mette l'occhio dove si chiede e salva una immagine per vista.
// Uso: node viste.js <indirizzo, con ?prova> <cartella> <nome:est,nord,bussola,sguardo,altezza> …
const { chromium } = require('playwright');
const CHROME = process.env.CHROME || undefined; // il Chrome da usare; senza, quello di Playwright
(async () => {
  const [url, out, ...views] = process.argv.slice(2);
  const browser = await chromium.launch({
    executablePath: CHROME,
    args: ['--no-sandbox', '--disable-background-networking', '--disable-sync', '--disable-component-update', '--no-first-run', '--disable-default-apps', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist', '--enable-webgl'],
  });
  const size = (process.env.SIZE || '1280x720').split('x').map(Number);
  const context = await browser.newContext({
    viewport: { width: size[0], height: size[1] },
    deviceScaleFactor: 1,
    hasTouch: process.env.TOUCH === '1',
    isMobile: process.env.TOUCH === '1',
  });
  const page = await context.newPage();
  const errors = [];
  page.on('console', (m) => { if (['error', 'warning'].includes(m.type())) errors.push(`${m.type()}: ${m.text()}`); });
  page.on('pageerror', (e) => errors.push(`pageerror: ${e.message}`));
  page.on('requestfailed', (r) => errors.push(`failed: ${r.url()} ${r.failure()?.errorText}`));
  const statuses = {};
  page.on('response', (r) => { const k = r.status(); statuses[k] = (statuses[k] || 0) + 1; if (k >= 400 && process.env.SHOW) console.log('  ', k, r.url().replace(/^https?:\/\/[^/]+/, '')); });
  const waitMs = Number(process.env.WAIT || 420) * 1000;
  const t0 = Date.now();
  await page.goto(url);
  try {
    await page.waitForFunction(() => document.body.dataset.pronta === 'si' || document.getElementById('attesa').classList.contains('errore'), null, { timeout: waitMs });
  } catch (e) {
    console.log('TIMEOUT waiting for the page');
  }
  console.log('statuses', JSON.stringify(statuses)); console.log('ready after', ((Date.now() - t0) / 1000).toFixed(1), 's; state:', await page.evaluate(() => document.getElementById('stato').textContent));
  const ok = await page.evaluate(() => !!window.rimini);
  if (ok) {
    if (process.env.TONE) { const [which, exposure] = process.env.TONE.split(','); await page.evaluate(([w, e]) => rimini.tono(w, Number(e)), [which, exposure]); }
    for (const view of views) {
      const [name, numbers] = view.split(':');
      const t1 = Date.now();
      if (name.includes('@')) {
        const found = await page.evaluate((wanted) => {
          const place = rimini.indice.luoghi.find((l) => l.nome.toLowerCase().includes(wanted.toLowerCase()));
          if (!place) return null;
          rimini.vai(place.x, place.y, place.verso); rimini.scatta();
          return [place.nome, rimini.occhio.x.toFixed(1), rimini.occhio.y.toFixed(1), (-rimini.occhio.direzione * 180 / Math.PI).toFixed(0)].join(' ');
        }, name.split('@')[1]);
        console.log('  place:', found);
      } else if (numbers) {
        const [x, y, bearing, pitch, height] = numbers.split(',').map(Number);
        await page.evaluate(([x, y, b, p, h]) => { rimini.metti(x, y, b, p, h); rimini.scatta(); }, [x, y, bearing, pitch, height]);
      } else if (name === 'mappa') {
        await page.evaluate(() => { rimini.pannello('pianta'); });
      } else if (name === 'luoghi') {
        await page.evaluate(() => { rimini.pannello('pianta'); rimini.pannello('elenco'); });
      } else if (name === 'info') {
        await page.evaluate(() => { rimini.pannello('info'); });
      } else if (name === 'chiudi') {
        await page.evaluate(() => { rimini.pannello(null); rimini.scatta(); });
      }
      await page.screenshot({ path: `${out}/${name.replace('@', '-')}.png` });
      console.log(name, 'in', ((Date.now() - t1) / 1000).toFixed(1), 's; triangles drawn:', await page.evaluate(() => rimini.triangoli()), 'via:', await page.evaluate(() => document.getElementById('via').textContent), '| luogo:', await page.evaluate(() => document.getElementById('luogo').textContent));
    }
    if (process.env.GROUND) {
      // The ground the page computes under some open places against what is drawn there.
      const report = await page.evaluate(() => {
        const places = [[70.4, -164.0], [-133.2, -9.4], [282, -470], [-600, 280], [-322.6, 345.1], rimini.indice.partenza];
        return places.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}: ${rimini.suolo(x, y).toFixed(3)}`);
      });
      console.log('ground:\n  ' + report.join('\n  '));
    }
    if (process.env.WALK) {
      // Walk against things for a while: the eye must never end inside a wall.
      const report = await page.evaluate(() => {
        const o = rimini.occhio; const out = [];
        rimini.vai(...rimini.indice.partenza);
        const start = [o.x, o.y];
        for (const [f, s, yaw] of [[1, 0, 0], [1, 0, 1.2], [1, 0.5, 2.4], [1, 0, 3.6], [1, -0.5, 4.8]]) {
          o.direzione = yaw; rimini.cammina(12, f, s);
          out.push([o.x.toFixed(1), o.y.toFixed(1), o.quota.toFixed(2)].join(','));
        }
        return { start: start.map((v) => v.toFixed(1)).join(','), stops: out };
      });
      console.log('walk:', JSON.stringify(report));
    }
  }
  console.log(errors.length ? `messages (${errors.length}):\n  ` + errors.slice(0, 12).join('\n  ') : 'no console errors');
  await browser.close();
})();
