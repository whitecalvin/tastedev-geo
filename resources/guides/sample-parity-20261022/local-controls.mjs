import { readFileSync, writeFileSync } from 'node:fs';
const root = new URL('./', import.meta.url);
const cases = JSON.parse(readFileSync(new URL('geographic-controls-reference.json', root), 'utf8')).map(c => ({ name: c.layer + '-geographic', query: c.query, reference: c.response }));
const original = JSON.parse(readFileSync(new URL('../map-parity-20261022/live-comparison.json', root), 'utf8'));
for (const c of original.cases) {
  const ref = c.responses.find(x => x.kind === 'geoserver');
  cases.push({ name: c.name + '-info', query: c.infoQuery, reference: ref.info });
  cases.push({ name: c.name + '-map', query: c.mapQuery, reference: ref.map });
}
const follow = JSON.parse(readFileSync(new URL('../map-parity-20261022/followup-complete.json', root), 'utf8'));
for (const c of follow.probes) {
  const ref = c.responses.find(x => x.kind === 'geoserver');
  cases.push({ name: c.name, query: c.query, reference: ref.info ?? ref.map });
}
const mapsOnly=process.argv.includes('--maps-only');
const output=mapsOnly?JSON.parse(readFileSync(new URL('controls-after.json',root),'utf8')):cases;
for (const c of output.filter(c=>!mapsOnly||c.reference.pngBase64)) {
  const r = await fetch(`http://127.0.0.1:18941/wms?${new URLSearchParams(c.query)}`, { signal: AbortSignal.timeout(120000) });
  const bytes = Buffer.from(await r.arrayBuffer());
  c.native = { status: r.status, contentType: r.headers.get('content-type'), ...(r.headers.get('content-type')?.includes('image/png') ? { pngBase64: bytes.toString('base64') } : { body: bytes.toString('utf8') }) };
  writeFileSync(new URL('controls-after.json', root), JSON.stringify(output));
  console.log(c.name);
}
