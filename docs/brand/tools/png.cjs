// node png.cjs in.svg out.png size [transparent]
const { chromium } = require(process.env.PW);
const fs = require("fs");
(async () => {
  const [, , input, out, size] = process.argv; const n = +size;
  const svg = fs.readFileSync(input, "utf8").replace("<svg ", `<svg width="${n}" height="${n}" `);
  const b = await chromium.launch(); const p = await b.newPage({ viewport: { width: n, height: n }, deviceScaleFactor: 1 });
  await p.setContent(`<html><body style="margin:0;background:transparent">${svg}</body></html>`);
  await p.locator("svg").screenshot({ path: out, omitBackground: true }); await b.close();
})().catch(e => { console.error(e.message); process.exit(1); });
