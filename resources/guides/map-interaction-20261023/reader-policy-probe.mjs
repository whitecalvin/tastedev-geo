// Diagnostic input A/B only. Restores the two isolated metadata files verbatim.
import { readFileSync, writeFileSync, openSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { spawn } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { createServer } from 'node:net';
const repo=resolve(import.meta.dirname,'../../..'), root=join(repo,'resources/verification/map-interaction-20261023');
const fixture=JSON.parse(readFileSync(join(root,'state-final/fixture.json')));
const data=join(root,'native-data');
const files=['workspaces/nurc/arcGridSample/Arc_Sample/coverage.xml','workspaces/nurc/worldImageSample/Img_Sample/coverage.xml'];
const originals=files.map(f=>readFileSync(join(data,f)));
const sha=b=>createHash('sha256').update(b).digest('hex');
await new Promise((yes,no)=>{const s=createServer();s.once('error',no);s.listen(18944,'127.0.0.1',()=>s.close(yes));});
let child;
try {
  for(const [i,f] of files.entries()) writeFileSync(join(data,f),originals[i].toString('utf8').replace(/<nativeFormat>(WorldImage|ArcGrid)<\/nativeFormat>/,'<nativeFormat>GeoTIFF</nativeFormat>'));
  const env=Object.fromEntries(Object.entries(process.env).filter(([k])=>!/^(TASTEGEO_|GEOSERVER_|POSTGIS)/.test(k)));
  child=spawn(join(root,'native-candidate9.exe'),[],{cwd:repo,windowsHide:true,env:{...env,
    GEOSERVER_DATA_DIR:data,GEOSERVER_RS_STATE_PATH:join(root,'state-reader-policy.json'),
    GEOSERVER_RS_LISTEN_ADDRESS:'127.0.0.1:18944',GEOSERVER_RS_ADMIN_BEARER_TOKEN:fixture.nativeToken,
    GEOSERVER_RS_BEARER_TOKEN:randomBytes(32).toString('base64url'),GEOSERVER_RS_WATCH_DATA_DIR:'false'},
    stdio:['ignore',openSync(join(root,'reader-policy-native.log'),'a'),openSync(join(root,'reader-policy-native-error.log'),'a')]});
  for(let n=0;n<60;n++) {if(child.exitCode!==null)throw Error('Isolated reader process exited '+child.exitCode);try{ const r=await fetch('http://127.0.0.1:18944/health');if(r.ok)break;}catch{} await new Promise(r=>setTimeout(r,250)); }
  const responses=JSON.parse(readFileSync(join(root,'responses-candidate9.json')));
  const entries=[];
  for(const e of responses.entries.filter(e=>/^(?:5|6)-(?:zoom-in|pan-wide|portrait)$/.test(e.id)||/^native-base-[56]$/.test(e.id))) {
    const r=await fetch('http://127.0.0.1:18944/wms?'+new URLSearchParams(e.query),{headers:{authorization:'Bearer '+fixture.nativeToken},signal:AbortSignal.timeout(60000)});
    const bytes=Buffer.from(await r.arrayBuffer());
    entries.push({...e,native:{status:r.status,contentType:r.headers.get('content-type'),pngBase64:bytes.toString('base64'),sha256:sha(bytes)}});
  }
  writeFileSync(join(root,'reader-policy-probe.json'),JSON.stringify({diagnosticOnly:true,policy:'GeoTIFF override of isolated coverage nativeFormat',binarySha256:sha(readFileSync(join(root,'native-candidate9.exe'))),entries},null,2));
  console.log('Reader policy diagnostic responses saved: '+entries.length);
} finally {
  if(child)child.kill();
  for(const [i,f] of files.entries())writeFileSync(join(data,f),originals[i]);
  const restoration=files.map((file,i)=>({file,before:sha(originals[i]),after:sha(readFileSync(join(data,file)))}));
  writeFileSync(join(root,'reader-policy-restoration.json'),JSON.stringify(restoration,null,2));
  if(restoration.some(r=>r.before!==r.after))throw Error('Isolated metadata restoration mismatch');
}
