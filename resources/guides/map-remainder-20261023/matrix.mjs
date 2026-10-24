import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { createHash } from 'node:crypto';
const repo = resolve(import.meta.dirname, '../../..');
const out = join(repo, 'resources/verification/map-remainder-20261023');
mkdirSync(join(out, 'responses'), { recursive: true });
const oldPlan = existsSync(join(out,'plan.json')) ? JSON.parse(readFileSync(join(out,'plan.json'))) : [];
const previous = JSON.parse(readFileSync(join(repo, 'resources/guides/render-parity-20261023/responses.json')));
const fixture = JSON.parse(readFileSync(join(repo, 'resources/verification/map-interaction-20261023/state-final/fixture.json')));
const baseline = [...previous.cases.flatMap(c => c.maps.map(m => ({ name: c.layer, ...m }))),
  ...previous.controls.filter(c => c.reference?.pngBase64).map(c => ({ name: c.name, ...c }))];
const entries = [], plan = [];
for (const [i, b] of baseline.entries()) {
  if (!b.reference?.pngBase64) continue;
  const box = b.query.BBOX.split(',').map(Number), cx = (box[0]+box[2])/2, cy = (box[1]+box[3])/2;
  const dx = box[2]-box[0], dy = box[3]-box[1];
  plan.push({ id: `base-${i}`, name: b.name, category: 'reference-environment-control', query: b.query,
    expectedReference: b.reference, referenceOnly: true });
  plan.push({ id: `native-base-${i}`, name: b.name, category: 'baseline', query: b.query });
  for (const [variant, scale, panX, panY, width, height] of [
    ['zoom-in', .5, 0, 0, 320, 240],
    ['pan-wide', 1, .173, -.137, 640, 360],
    ['portrait', 1.5, -.11, .09, 240, 400],
  ]) {
    const x=cx+dx*panX, y=cy+dy*panY;
    plan.push({ id:`${i}-${variant}`,name:b.name,category:variant,query:{...b.query,
      BBOX:[x-dx*scale/2,y-dy*scale/2,x+dx*scale/2,y+dy*scale/2].join(','),WIDTH:String(width),HEIGHT:String(height)} });
  }
}
for (const [label, bbox] of [['antimeridian','19000000,-5000000,21000000,5000000'],
  ['north-limit','-10000000,18000000,10000000,22000000'],['south-limit','-10000000,-22000000,10000000,-18000000']]) {
  for (const layer of ['ne:coastlines','ne:countries','ne:world']) plan.push({id:`edge-${label}-${layer.replace(':','-')}`,
    name:layer,category:label,query:{SERVICE:'WMS',VERSION:'1.3.0',REQUEST:'GetMap',LAYERS:layer,STYLES:'',
      CRS:'EPSG:3857',BBOX:bbox,WIDTH:'480',HEIGHT:'320',FORMAT:'image/png',TRANSPARENT:'true'}});
}
const info = previous.cases.filter(c => c.info?.length).map(c => ({ name:c.layer,query:c.info[0].query }));
const priorInfo = [...previous.cases.flatMap(c => (c.info ?? []).map(i => ({name:c.layer,query:i.query}))),
  ...previous.controls.filter(c => c.query.REQUEST==='GetFeatureInfo').map(c => ({name:c.name,query:c.query}))];
for(const [i,c] of priorInfo.entries()) plan.push({id:`baseline-info-${i}`,name:c.name,category:'baseline-GetFeatureInfo',query:c.query});
for (const [i,c] of info.entries()) for (const [variant,w,h] of [['wide',251,151],['portrait',151,251]])
  plan.push({id:`info-${i}-${variant}`,name:c.name,category:'GetFeatureInfo',query:{...c.query,WIDTH:String(w),HEIGHT:String(h),
    I:String(Math.floor(w/2)),J:String(Math.floor(h/2)),FEATURE_COUNT:'10'}});
writeFileSync(join(out,'plan.json'), JSON.stringify(plan.map(({expectedReference,...p})=>p),null,2));
async function get(p, kind) {
  const file=join(out,'responses',`${p.id}-${kind}.json`);
  const requestSha256=createHash('sha256').update(JSON.stringify(p.query)).digest('hex');
  const refreshReference = kind === 'reference' && process.argv.includes('--refresh-world-reference') && p.name === 'ne:world';
  const namedRefresh=process.argv.filter(a=>a.startsWith('--refresh-native-name=')).map(a=>a.slice('--refresh-native-name='.length));
  const refreshNative = kind==='native' && (namedRefresh.includes(p.name) || process.argv.includes('--refresh-native') || (process.argv.includes('--refresh-native-info') && p.category.endsWith('GetFeatureInfo')) || (process.argv.includes('--refresh-native-map') && !p.category.endsWith('GetFeatureInfo') && !p.referenceOnly));
  if(existsSync(file) && !refreshReference && !refreshNative) {
    const cached=JSON.parse(readFileSync(file));
    const queryMatches=cached.requestSha256 ? cached.requestSha256===requestSha256
      : JSON.stringify(oldPlan.find(row=>row.id===p.id)?.query)===JSON.stringify(p.query);
    if(queryMatches)return cached;
  }
  const url=(kind==='reference'?'http://127.0.0.1:18943/geoserver/wms':'http://127.0.0.1:18942/wms')+'?'+new URLSearchParams(p.query);
  const start=performance.now();
  const r=await fetch(url,{headers:kind==='native'?{authorization:'Bearer '+fixture.nativeToken}:{},signal:AbortSignal.timeout(120000)});
  const bytes=Buffer.from(await r.arrayBuffer()), type=r.headers.get('content-type');
  const result={at:new Date().toISOString(),requestSha256,status:r.status,contentType:type,ms:performance.now()-start,
    sha256:createHash('sha256').update(bytes).digest('hex'),...(type?.includes('image/png')?{pngBase64:bytes.toString('base64')}:{body:bytes.toString('utf8')})};
  writeFileSync(file,JSON.stringify(result));return result;
}
for (const p of plan) {
  const reference=await get(p,'reference');
  const row={...p,reference,...(!p.referenceOnly?{native:await get(p,'native')}:{})};
  entries.push(row);if(entries.length%20===0||entries.length===plan.length)writeFileSync(join(out,'responses.json'),JSON.stringify({at:new Date().toISOString(),entries}));
  console.log(p.id,p.name,reference.status,row.native?.status??'control');
}
