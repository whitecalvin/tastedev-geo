import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
const root = new URL('./', import.meta.url);
const output = JSON.parse(readFileSync(new URL('after-local.json', root), 'utf8'));
writeFileSync(new URL('after-pre-marker.json', root), JSON.stringify(output));
const affected = new Set(['ne:populated_places', 'ne:world', 'sf:archsites', 'sf:bugsites', 'spearfish', 'tasmania', 'tiger:poi', 'topp:tasmania_cities']);
for (const item of output.cases.filter(x => affected.has(x.layer))) {
  for (const c of item.info) {
    const r = await fetch(`http://127.0.0.1:18941/wms?${new URLSearchParams(c.query)}`, { signal: AbortSignal.timeout(120000) });
    const bytes = Buffer.from(await r.arrayBuffer());
    c.response = { status: r.status, contentType: r.headers.get('content-type'), sha256: createHash('sha256').update(bytes).digest('hex'), body: bytes.toString('utf8') };
    c.verifiedAt = new Date().toISOString();
  }
  console.log(item.layer);
}
output.markerRefresh = { at: new Date().toISOString(), affectedLayers: [...affected], reusedMaps: true, reusedOtherInfo: true };
writeFileSync(new URL('after-local.json', root), JSON.stringify(output));
