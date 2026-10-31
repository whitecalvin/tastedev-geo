import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createServer} from 'node:net';
import {once} from 'node:events';
import {randomUUID,createHash} from 'node:crypto';
import {join,resolve} from 'node:path';
import {mkdirSync,cpSync,readFileSync,writeFileSync,copyFileSync,openSync,closeSync} from 'node:fs';
const root=import.meta.dirname,repo=resolve(root,'../../..'),run=process.argv[2]??'native-final';const state=join(root,run);mkdirSync(state,{recursive:true});
const binary=resolve(process.env.VISIBILITY_NATIVE_EXE??join(repo,'target/release-gate/release/tastegeo-server.exe'));
const data=join(state,'data');cpSync(join(repo,'packaging/sample-data'),data,{recursive:true,force:false,errorOnExist:true});
const clean=Object.fromEntries(Object.entries(process.env).filter(([k])=>!/^(GEOSERVER|TASTEGEO|POSTGIS|PG|RUST_LOG)/.test(k)));
const children=[],fds=[];const token=randomUUID()+randomUUID(),reader=randomUUID()+randomUUID(),runtime=join(state,'runtime.json');
async function freePort(){const s=createServer();s.listen(0,'127.0.0.1');await once(s,'listening');const p=s.address().port;await new Promise(r=>s.close(r));return p;}
async function start(label,settings,path){const port=await freePort(),fd=openSync(join(state,label+'.log'),'a');fds.push(fd);const p=spawn(binary,[],{cwd:repo,windowsHide:true,stdio:['ignore',fd,fd],env:{...clean,GEOSERVER_DATA_DIR:data,GEOSERVER_RS_STATE_PATH:path,GEOSERVER_RS_LISTEN_ADDRESS:`127.0.0.1:${port}`,GEOSERVER_RS_WATCH_DATA_DIR:'false',...settings}});children.push(p);for(let i=0;i<200;i++){if(p.exitCode!==null)throw Error(label+' exited');try{if((await fetch(`http://127.0.0.1:${port}/health/ready`)).ok)return {p,base:`http://127.0.0.1:${port}`};}catch{}await new Promise(r=>setTimeout(r,100));}throw Error(label+' readiness timeout');}
async function stop(p){if(p.exitCode===null&&p.signalCode===null){p.kill();await once(p,'exit');}}
const reference=JSON.parse(readFileSync(join(root,'reference-normalized.json')));
const cases=[],extra=[],queries=reference.queries,ref=reference.cases;

try{
 let main=await start('admin-reader',{GEOSERVER_RS_ADMIN_BEARER_TOKEN:token,GEOSERVER_RS_BEARER_TOKEN:reader},runtime);
 const adminHeaders={authorization:'Bearer '+token,'content-type':'application/json'};
 async function admin(path,method='GET',body){return fetch(main.base+path,{method,headers:adminHeaders,...(body===undefined?{}:{body:JSON.stringify(body)})});}
 assert.equal((await admin('/rest/security/acl/catalog.json')).status,200);
 assert.equal((await (await admin('/rest/security/acl/catalog.json')).json()).mode,'HIDE');extra.push('new-runtime-default-HIDE');
 assert.equal((await admin('/rest/security/acl/layers.json','POST',{'ne.countries.r':'ROLE_LOCKED','nurc.Img_Sample.r':'ROLE_LOCKED'})).status,200);
 for(const mode of ['HIDE','CHALLENGE','MIXED']){
  const response=await admin('/rest/security/acl/catalog.json','PUT',{mode});assert.equal(response.status,200);assert.equal((await (await admin('/rest/security/acl/catalog.json')).json()).mode,mode);
  const anonymousState=join(state,mode+'-anonymous.json');copyFileSync(runtime,anonymousState);const anon=await start(mode+'-anonymous',{GEOSERVER_RS_ALLOW_ANONYMOUS_READ:'true'},anonymousState);
  for(const actor of ['anonymous','reader','admin'])for(const[name,path]of Object.entries(queries)){
   const base=actor==='anonymous'?anon.base:main.base,headers=actor==='anonymous'?{}:{authorization:'Bearer '+(actor==='admin'?token:reader)};
   const v=await fetch(base+path,{headers}),body=Buffer.from(await v.arrayBuffer()),text=body.toString('utf8');const item={mode,actor,case:name,status:v.status,challenge:v.headers.get('www-authenticate'),privateListed:text.includes(name==='wcsCapabilities'?'nurc__Img_Sample':'ne:countries'),exceptionCodes:[...text.matchAll(/<(?:\w+:)?(?:ServiceException|Exception)\b[^>]*\b(?:exceptionCode|code)="([^"]+)"/g)].map(m=>m[1]),sha256:createHash('sha256').update(body).digest('hex')};
   const target=join(state,'responses',mode,actor);mkdirSync(target,{recursive:true});writeFileSync(join(target,name+'.bin'),body);const expected=ref.find(c=>c.mode===mode&&c.actor===actor&&c.case===name);item.expectedStatus=expected.status;item.pass=item.status===expected.status&&item.exceptionCodes.join(',')===expected.exceptionCodes.join(',')&&(!name.endsWith('Capabilities')||item.privateListed===expected.privateListed)&&Boolean(item.challenge)===Boolean(expected.challenge);
   if(expected.contentKind){item.contentKind=body.subarray(0,4).equals(Buffer.from([137,80,78,71]))?'PNG':(body.subarray(0,4).equals(Buffer.from([73,73,42,0]))||body.subarray(0,4).equals(Buffer.from([77,77,0,42])))?'TIFF':'other';item.pass&&=item.contentKind===expected.contentKind;}
   if(expected.restNames){try{item.restNames=JSON.parse(text).layers.layer.map(i=>i.name).sort();item.pass&&=JSON.stringify(item.restNames)===JSON.stringify(expected.restNames);}catch{item.pass=false;}}
   if(expected.restLayer){try{const q=JSON.parse(text).layer;item.restLayer={name:q.name,resource:q.resource.name,defaultStyle:q.defaultStyle?.name??null,queryable:q.queryable??true};item.pass&&=JSON.stringify(item.restLayer)===JSON.stringify(expected.restLayer);}catch{item.pass=false;}}
   if(expected.featureIds){try{item.featureIds=JSON.parse(text).features.map(f=>String(f.id));item.pass&&=JSON.stringify(item.featureIds)===JSON.stringify(expected.featureIds);}catch{item.pass=false;}}
   item.exceptionLocators=[...text.matchAll(/<(?:\w+:)?(?:ServiceException|Exception)\b[^>]*>/g)].map(m=>/\blocator="([^"]*)"/.exec(m[0])?.[1]??null);item.pass&&=JSON.stringify(item.exceptionLocators)===JSON.stringify(expected.exceptionLocators);
   cases.push(item);
  }
  await stop(anon.p);
 }
 // Strict input, insufficient role and persistence across restart.
 for(const mode of ['WRONG','hide','HIDE '])assert.equal((await admin('/rest/security/acl/catalog.json','PUT',{mode})).status,400);extra.push('invalid-modes-refused');
 assert.equal((await fetch(main.base+'/rest/security/acl/catalog.json',{method:'PUT',headers:{authorization:'Bearer '+reader,'content-type':'application/json'},body:'{"mode":"HIDE"}'})).status,403);extra.push('reader-mode-write-denied');
 await stop(main.p);main=await start('restart',{GEOSERVER_RS_ADMIN_BEARER_TOKEN:token,GEOSERVER_RS_BEARER_TOKEN:reader},runtime);assert.equal((await (await admin('/rest/security/acl/catalog.json')).json()).mode,'MIXED');extra.push('restart-retains-MIXED');
 const xml=await fetch(main.base+'/rest/security/acl/catalog.xml',{method:'PUT',headers:{authorization:'Bearer '+token,'content-type':'application/xml'},body:'<catalog><mode>HIDE</mode></catalog>'});assert.equal(xml.status,200);assert.ok((await (await fetch(main.base+'/rest/security/acl/catalog.xml',{headers:adminHeaders})).text()).includes('<mode>HIDE</mode>'));extra.push('XML-mode-write-and-read');
 const legacy=await (await admin('/admin/state')).json();delete legacy.security.catalog_mode;assert.equal((await admin('/admin/state','POST',legacy)).status,200);assert.equal((await (await admin('/rest/security/acl/catalog.json')).json()).mode,'CHALLENGE');extra.push('legacy-backup-without-mode-retains-CHALLENGE');

 const result={binarySha256:createHash('sha256').update(readFileSync(binary)).digest('hex'),cases,extra,pass:cases.every(c=>c.pass)};writeFileSync(join(root,run+'-results.json'),JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify({cases:cases.length,extra,failed:cases.filter(c=>!c.pass),pass:result.pass}));if(!result.pass)process.exitCode=1;
}finally{for(const p of children.reverse())await stop(p);for(const fd of fds)closeSync(fd);writeFileSync(join(root,run+'-shutdown.json'),JSON.stringify({ownedProcessesExited:children.every(p=>p.exitCode!==null||p.signalCode!==null),stateRetained:true})+'\n');}
