import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
const root=new URL('./',import.meta.url);
const output=JSON.parse(readFileSync(new URL('after-local.json',root),'utf8'));
writeFileSync(new URL('after-pre-caps.json',root),JSON.stringify(output));
const unchanged=new Set(['nurc:Arc_Sample','nurc:Img_Sample','nurc:Pk50095','nurc:mosaic','sf:sfdem','ne:populated_places','sf:archsites','sf:bugsites','tiger:poi','topp:tasmania_cities']);
const changed=[];
for(const item of output.cases.filter(c=>!unchanged.has(c.layer))) {
  for(const c of item.maps) {
    const r=await fetch(`http://127.0.0.1:18941/wms?${new URLSearchParams(c.query)}`,{signal:AbortSignal.timeout(120000)});
    const bytes=Buffer.from(await r.arrayBuffer());
    if(!r.headers.get('content-type')?.includes('image/png'))throw Error(`${item.layer}: expected PNG, got ${bytes.toString('utf8').slice(0,250)}`);
    c.response={status:r.status,contentType:r.headers.get('content-type'),sha256:createHash('sha256').update(bytes).digest('hex'),body:bytes.toString('base64')};
    c.verifiedAt=new Date().toISOString();
  }
  changed.push(item.layer);
  console.log(item.layer);
}
output.capsRefresh={at:new Date().toISOString(),changedMaps:changed,reusedMaps:[...unchanged],reusedFeatureInfo:true};
writeFileSync(new URL('after-local.json',root),JSON.stringify(output));
