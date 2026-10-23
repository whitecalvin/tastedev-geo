import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
const root = new URL('./', import.meta.url);
const before = JSON.parse(readFileSync(new URL('baseline.json', root), 'utf8'));
const output = { at: new Date().toISOString(), cases: [] };
async function get(path, query) {
  const response = await fetch(`http://127.0.0.1:18941${path}?${new URLSearchParams(query)}`, { signal: AbortSignal.timeout(120000) });
  const bytes = Buffer.from(await response.arrayBuffer());
  const contentType = response.headers.get('content-type');
  return { status: response.status, contentType, sha256: createHash('sha256').update(bytes).digest('hex'), body: bytes.subarray(0, 8).equals(Buffer.from([137,80,78,71,13,10,26,10])) ? bytes.toString('base64') : bytes.toString('utf8') };
}
for (const item of before.cases) {
  const entry = { layer: item.layer, maps: [], info: [] };
  for (const map of item.maps.filter(x => x.kind === 'geoserver')) entry.maps.push({ query: map.query, response: await get('/wms', map.query) });
  for (const info of item.info.filter(x => x.kind === 'geoserver')) entry.info.push({ buffer: info.buffer, query: info.query, response: await get('/wms', info.query) });
  output.cases.push(entry);
  writeFileSync(new URL('after-local.json', root), JSON.stringify(output));
  console.log(item.layer);
}
