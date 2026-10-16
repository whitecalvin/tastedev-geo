import {createRequire} from 'node:module';
import {randomUUID,createHash} from 'node:crypto';
import {readFileSync,writeFileSync,existsSync,openSync,closeSync} from 'node:fs';
import {spawn,spawnSync} from 'node:child_process';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/recovery-maintenance-20261016'),base='http://localhost:3277',layer='editqa:points';
const {chromium}=createRequire(join(repo,'apps/admin/package.json'))('@playwright/test');
const browsers=await Promise.all([chromium.launch({headless:true}),chromium.launch({headless:true})]);
const read=p=>JSON.parse(readFileSync(join(root,p),'utf8').replace(/^\uFEFF/,''));
const state=existsSync(join(root,'scenario-state.json'))?read('scenario-state.json'):{};
const results=existsSync(join(root,'browser-results.json'))?read('browser-results.json'):[];
const save=()=>writeFileSync(join(root,'scenario-state.json'),JSON.stringify(state,null,2));
const mark=(name,details={})=>{const p=read('processes.json');results.push({name,pass:true,at:new Date().toISOString(),nativeSha256:p.nativeSha256,adminEntrySha256:p.adminEntrySha256,adminBuildId:readFileSync(join(repo,'apps/admin/.runtime/recovery-maintenance-20261016/standalone/.runtime/recovery-maintenance-20261016/BUILD_ID'),'utf8').trim(),lockBackend:p.lockBackend??'disabled',generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),database:readFileSync(join(root,'database.txt'),'utf8').trim(),...details});writeFileSync(join(root,'browser-results.json'),JSON.stringify(results,null,2));console.log(name+'=PASS');};
const done=n=>results.some(r=>r.name===n&&r.pass);
const sleep=ms=>new Promise(ok=>setTimeout(ok,ms));
async function wait(fn,label,ms=45000){const end=Date.now()+ms;while(Date.now()<end){if(await fn())return;await sleep(100);}throw Error('timeout: '+label);}
const sha=p=>createHash('sha256').update(readFileSync(p)).digest('hex');
const pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe');
function sql(q){const r=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5568','-U','geo_maintenance','-d',readFileSync(join(root,'database.txt'),'utf8').trim(),'-c',q],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
const count=name=>Number(sql("SELECT count(*) FROM qa_publish.points WHERE name='"+name+"'"));
const receipts=key=>Number(sql("SELECT count(*) FROM tastegeo_edit.operations WHERE key='"+key+"'"));
function control(mode){const token=randomUUID();writeFileSync(join(root,'proxy-control.json'),JSON.stringify({mode,token}));return token;}
function trace(token,phase){return existsSync(join(root,'proxy-trace.jsonl'))&&readFileSync(join(root,'proxy-trace.jsonl'),'utf8').split('\n').filter(Boolean).map(JSON.parse).some(x=>x.token===token&&x.phase===phase);}
function processControl(kind,name){const r=spawnSync(kind==='stop'?'powershell.exe':process.execPath,kind==='stop'?['-NoProfile','-ExecutionPolicy','Bypass','-File',join(import.meta.dirname,'stop-app.ps1'),'-Name',name]:[join(import.meta.dirname,'environment.mjs'),name+'-refresh'],{encoding:'utf8',windowsHide:true,timeout:90000});assert.equal(r.status,0,(r.stdout??'')+(r.stderr??''));}
async function restart(name){processControl('start',name);await wait(async()=>{try{return(await fetch(name==='admin'?base+'/login':'http://127.0.0.1:6878/health/live')).ok;}catch{return false;}},name+' start');}
async function login(role,browser=browsers[0],reuse){const context=reuse??await browser.newContext({viewport:{width:1440,height:1000},locale:'ko-KR'}),page=reuse?context.pages()[0]:await context.newPage();await page.goto(base+'/login');await page.locator('[name=username]').fill('publish-'+role);await page.locator('[name=password]').fill('isolated-publish-password-only-0123456789');await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/**');const list=await(await context.request.get(base+'/api/servers')).json(),serverId=list.servers[0].id;assert.equal((await context.request.post(base+'/api/servers/select',{headers:{Origin:base},data:{id:serverId}})).status(),200);const owner=(await(await context.request.get(base+'/api/auth/identity')).json()).owner;return {context,page,owner,serverId,headers:{Origin:base,'x-tastegeo-server-id':serverId,'x-tastegeo-draft-owner':owner}};}
async function api(user,body){const r=await user.context.request.post(base+'/api/tastegeo/features/transaction',{headers:user.headers,data:body,timeout:60000});return {status:r.status(),body:await r.json().catch(()=>null)};}
async function native(path,body,extra={}){return fetch('http://127.0.0.1:6878'+path,{method:body?'POST':'GET',headers:{authorization:'Bearer isolated-publish-admin-only-0123456789','content-type':'application/json',...extra},...(body?{body:JSON.stringify(body)}:{})});}
function insert(name){return {kind:'insert',id:'new-'+name,properties:{name},geometry:{type:'Point',coordinates:[14137575.33,4439106.79]}};}
function intent(name,changes){if(!state[name]){state[name]={layer,operationKey:randomUUID(),generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),changes,overwrite:false};save();}return state[name];}
async function features(user){const r=await user.context.request.get(base+'/api/tastegeo/features?'+new URLSearchParams({layer,srsName:'EPSG:3857',count:'100'}));assert.equal(r.status(),200);return(await r.json()).features;}
async function bootstrap(){if(state.bootstrapped)return;const config={workspace:'editqa',store:'db',layer:'points',schema:'qa_publish',table:'points',geometry:'point'};for(const step of ['workspace','datastore','featuretype','style','apply']){state.bootstrapKeys??={};state.bootstrapKeys[step]??=randomUUID();save();if(step==='apply'&&!state.bootstrapEtag){state.bootstrapEtag=(await native('/rest/workspaces/editqa/layers/points.json')).headers.get('etag');save();}const etag=step==='apply'?state.bootstrapEtag:undefined;const r=await native('/rest/publication-operations/'+state.bootstrapKeys[step],{step,config,...(etag?{etag}:{})},{'x-tastegeo-publication-owner':'a'.repeat(64)});assert(r.ok,await r.text());}state.bootstrapped=true;save();}
async function ui(user){await user.page.goto(base+'/admin/catalog/layers/view?workspace=editqa&name=points');const button=user.page.getByRole('button',{name:'피처 편집',exact:true});await user.page.getByRole('button',{name:/^(피처 편집|편집 끝내기)$/}).waitFor();if(await button.isVisible())await button.click();await user.page.getByRole('button',{name:/^(저장|저장 결과 확인)$/}).waitFor();}
async function stage(user,changes){await user.page.goto(base+'/admin/catalog/layers/view?workspace=editqa&name=points');await user.page.evaluate(({owner,serverId,changes})=>{const tab=serverId+'|'+location.pathname+location.search;sessionStorage.setItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.edit']),JSON.stringify({changes,undo:[],nextId:2}));},{...user,context:undefined,page:undefined,changes});await ui(user);}
async function clickSave(user,name='저장'){const response=user.page.waitForResponse(r=>r.url().endsWith('/api/tastegeo/features/transaction')&&r.request().method()==='POST');await user.page.getByRole('button',{name,exact:true}).click();const r=await response;return {status:r.status(),body:await r.json()};}

const first='11111111-1111-4111-8111-111111111111',second='22222222-2222-4222-8222-222222222222',third='33333333-3333-4333-8333-333333333333';
const controlBindings=new Map();
async function recovery(user,action,revision,generation) {
 if(action&&!controlBindings.has(user.owner+':'+revision))await recovery(user);
 const path=base+'/api/tastegeo/features/recovery';
 const r=action?await user.context.request.post(path,{headers:user.headers,data:{layer,action,revision,generation,binding:controlBindings.get(user.owner+':'+revision)},timeout:60000}):await user.context.request.get(path+'?'+new URLSearchParams({layer}),{headers:user.headers});
 const body=await r.json().catch(()=>null);if(body?.revision&&body?.binding)controlBindings.set(user.owner+':'+body.revision,body.binding);return {status:r.status(),body};
}
function restartOwnedPg() {
 assert(sql('SHOW data_directory').replaceAll('\\','/').includes(join(root,'postgis').replaceAll('\\','/')));
 const ctl=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/pg_ctl.exe');
 for(const [label,args] of [['stop',['-D',join(root,'postgis'),'-m','immediate','-w','stop']],['start',['-D',join(root,'postgis'),'-l',join(root,'postgis.log'),'-o','-h 127.0.0.1 -p 5568','-w','start']]]) {
  const fd=openSync(join(root,'pg-maintenance-'+label+'.log'),'a');const r=spawnSync(ctl,args,{cwd:root,windowsHide:true,stdio:['ignore',fd,fd]});closeSync(fd);assert.equal(r.status,0,'Owned PG '+label);
 }
 writeFileSync(join(root,'pg-maintenance-restart.json'),JSON.stringify({ownershipChecked:true,mode:'immediate',dataDirectory:join(root,'postgis'),at:new Date().toISOString()}));
}
async function rotateRestart(generation){writeFileSync(join(root,'generation.txt'),generation);processControl('stop','server');await restart('server');}
try {
 control('pass');await bootstrap();
 const a=await login('admin'),b=await login('operator',browsers[1]),editor=await login('editor'),viewer=await login('viewer');
 if(!done('permissions: anonymous viewer editor and native reader cannot control recovery')) {
  assert.equal((await fetch(base+'/api/tastegeo/features/recovery?layer='+layer)).status,401);
  for(const u of [editor,viewer]) {assert.equal((await recovery(u)).status,403);assert.equal((await recovery(u,'begin',first)).status,403);}
  const xml='<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Delete typeName="editqa:points"/></wfs:Transaction>';
  const r=await fetch('http://127.0.0.1:6878/rest/feature-edit-operations/'+randomUUID(),{method:'POST',headers:{authorization:'Bearer isolated-publish-reader-only-0123456789','x-tastegeo-edit-owner':'a'.repeat(64),'x-tastegeo-edit-digest':'b'.repeat(64),'x-tastegeo-edit-mode':'recovery','content-type':'application/xml'},body:xml});assert.equal(r.status,403);
  mark('permissions: anonymous viewer editor and native reader cannot control recovery');
 }
 if(!done('initial maintenance blocks saves and requires matching external generation')) {
  const s=await recovery(a);assert.equal(s.status,200,JSON.stringify(s));assert.equal(s.body.phase,'maintenance');
  const denied=await api(editor,intent('initialDenied',[insert('initial-denied')]));assert(denied.status>=400);assert.equal(count('initial-denied'),0);
  const r=await recovery(a,'rotate',s.body.revision,second);assert.equal(r.status,200,JSON.stringify(r));assert.equal(r.body.phase,'needs_verification');assert.equal(r.body.externalMatches,false);
  assert.equal((await recovery(a,'verify',r.body.revision)).status,409);assert.equal((await recovery(a,'resume',r.body.revision)).status,409);
  mark('initial maintenance blocks saves and requires matching external generation');
 }
 if(!done('restart retains closed state; missing receipt table prevents verification')) {
  await rotateRestart(second);const s=await recovery(a);assert.equal(s.body.phase,'needs_verification');assert.equal(s.body.externalMatches,true);
  sql('ALTER TABLE tastegeo_edit.operations RENAME TO operations_preserved');
  try {assert.equal((await recovery(a,'verify',s.body.revision)).status,503);assert.equal((await recovery(a)).body.revision,s.body.revision);} finally {sql('ALTER TABLE tastegeo_edit.operations_preserved RENAME TO operations');}
  const verified=await recovery(a,'verify',s.body.revision);assert.equal(verified.status,200,JSON.stringify(verified));assert.equal(verified.body.phase,'verified');
  assert.equal((await recovery(b,'verify',s.body.revision)).status,409);
  assert.equal((await recovery(a,'resume',verified.body.revision)).status,200);
  mark('restart retains closed state; missing receipt table prevents verification');
 }
 if(!done('lost maintenance response and Native restart preserve durable closure')) {
  const description=await native('/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES=editqa:points');const schemaText=await description.text();const namespace=schemaText.match(/targetNamespace="([^"]+)"/)?.[1];assert(namespace);
  const directXml='<wfs:Transaction service="WFS" version="2.0.0" xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:editqa="'+namespace+'" xmlns:gml="http://www.opengis.net/gml/3.2"><wfs:Insert><editqa:points><editqa:name>direct-baseline</editqa:name><editqa:geom><gml:Point srsName="EPSG:3857"><gml:pos>14137575.33 4439106.79</gml:pos></gml:Point></editqa:geom></editqa:points></wfs:Insert></wfs:Transaction>';
  const directNormal=await fetch('http://127.0.0.1:6878/wfs',{method:'POST',headers:{authorization:'Bearer isolated-publish-admin-only-0123456789','content-type':'application/xml'},body:directXml});assert.equal(directNormal.status,200,await directNormal.text());assert.equal(count('direct-baseline'),1);state.directXml=directXml.replace('direct-baseline','direct-denied');save();
  state.old=intent('old',[insert('old-generation-save')]);state.old.generation=second;save();assert.equal((await api(editor,state.old)).status,200);
  const s=await recovery(a);writeFileSync(join(root,'proxy-control.json'),JSON.stringify({mode:'drop-after',token:randomUUID(),recovery:true}));
  const lost=await recovery(a,'begin',s.body.revision);assert(lost.status>=400);assert.equal((await recovery(a)).body.phase,'maintenance');
  processControl('stop','server');await restart('server');assert.equal((await recovery(a)).body.phase,'maintenance');
  restartOwnedPg();assert.equal((await recovery(a)).body.phase,'maintenance');
  const write=await api(editor,{...intent('closed',[insert('must-stay-closed')]),generation:second});assert(write.status>=400);assert.equal(count('must-stay-closed'),0);
  const existing=(await features(editor)).find(f=>f.properties.name==='old-generation-save');assert(existing);
  state.oldUpdate={layer,operationKey:randomUUID(),generation:second,changes:[{kind:'update',id:existing.id,original:{id:existing.id,geometry:existing.geometry,properties:existing.properties},properties:{name:'reviewed-draft'}}],overwrite:false};save();assert((await api(editor,state.oldUpdate)).status>=400);
  // Also exercise the direct WFS path with no broker headers.
  const direct=await fetch('http://127.0.0.1:6878/wfs',{method:'POST',headers:{authorization:'Bearer isolated-publish-admin-only-0123456789','content-type':'application/xml'},body:state.directXml});
  assert(direct.status>=400 || /Exception/i.test(await direct.text()));assert.equal(count('direct-denied'),0);
  mark('lost maintenance response and Native restart preserve durable closure');
 }
 if(!done('two operators rotate with CAS; old generations and reused generations stay blocked')) {
  const s=await recovery(a);await recovery(b);const both=await Promise.all([recovery(a,'rotate',s.body.revision,third),recovery(b,'rotate',s.body.revision,'44444444-4444-4444-8444-444444444444')]);assert.deepEqual(both.map(r=>r.status).sort(),[200,409]);
  const winner=both.find(r=>r.status===200).body;state.finalGeneration=winner.generation;save();
  assert.equal((await recovery(a,'rotate',winner.revision,first)).status,409);
  await rotateRestart(winner.generation);const resumed=await recovery(a);const verified=await recovery(a,'verify',resumed.body.revision);assert.equal(verified.status,200,JSON.stringify(verified));assert.equal((await recovery(a,'resume',verified.body.revision)).status,200);
  assert.equal((await api(editor,state.old)).status,409);assert.equal(count('old-generation-save'),1);
  assert.equal((await api(editor,{...state.old,generation:winner.generation})).status,409);
  assert.equal((await api(editor,{...state.old,operationKey:randomUUID()})).status,409);
  mark('two operators rotate with CAS; old generations and reused generations stay blocked');
 }
 if(!done('status token rejects changed connection layer revision and account before mutation')) {
  const before=await recovery(a);const target=base+'/api/tastegeo/features/recovery';
  for(const patch of [{layer:'editqa:different'},{revision:randomUUID()},{binding:'0'.repeat(64)}]) {
   const r=await a.context.request.post(target,{headers:a.headers,data:{layer,action:'begin',revision:before.body.revision,binding:before.body.binding,...patch}});assert.equal(r.status(),409);
  }
  const foreign=await b.context.request.post(target,{headers:b.headers,data:{layer,action:'begin',revision:before.body.revision,binding:before.body.binding}});assert.equal(foreign.status(),409);
  const added=await a.context.request.post(base+'/api/servers',{headers:a.headers,data:{name:'Recovery binding alternate target',kind:'tastegeo',baseUrl:'http://127.0.0.1:6879',authMode:'bearer',secret:'isolated-publish-admin-only-0123456789'}});assert.equal(added.status(),201,await added.text());const alternate=(await added.json()).server.id;
  assert.equal((await a.context.request.post(base+'/api/servers/select',{headers:{Origin:base},data:{id:alternate}})).status(),200);
  try {
   const wrong=await a.context.request.post(target,{headers:a.headers,data:{layer,action:'begin',revision:before.body.revision,binding:before.body.binding}});assert.equal(wrong.status(),409);
   const prior=await a.context.request.get(base+'/api/tastegeo/features/operations?'+new URLSearchParams({prepare:'true',layer,previous:state.old.operationKey}),{headers:a.headers});assert.equal(prior.status(),404);
  } finally {assert.equal((await a.context.request.post(base+'/api/servers/select',{headers:{Origin:base},data:{id:a.serverId}})).status(),200);}
  assert.deepEqual((await recovery(a)).body,before.body);mark('status token rejects changed connection layer revision and account before mutation');
 }
 if(!done('audit failure rolls back maintenance state and revision atomically')) {
  const before=await recovery(a);sql('ALTER TABLE tastegeo_edit.recovery_events RENAME TO recovery_events_preserved');
  try {assert.equal((await recovery(a,'begin',before.body.revision)).status,503);assert.deepEqual((await recovery(a)).body,before.body);} finally {sql('ALTER TABLE tastegeo_edit.recovery_events_preserved RENAME TO recovery_events');}
  mark('audit failure rolls back maintenance state and revision atomically');
 }
 if(!done('comparison is read-only and prior operation scope prevents account/connection adoption')) {
  const before=sql('SELECT count(*) FROM qa_publish.points');
  const prep=base+'/api/tastegeo/features/operations?'+new URLSearchParams({prepare:'true',layer,previous:state.old.operationKey});
  const foreign=await viewer.context.request.get(prep,{headers:viewer.headers});assert.equal(foreign.status(),404);
  const own=await editor.context.request.get(prep,{headers:editor.headers});assert.equal(own.status(),200,await own.text());assert.equal((await own.json()).generation,state.finalGeneration);
  assert.equal(sql('SELECT count(*) FROM qa_publish.points'),before);mark('comparison is read-only and prior operation scope prevents account/connection adoption');
 }
 if(!done('actual browser compares blocked draft and prepares explicit new request without writing')) {
  await stage(editor,state.old.changes);
  await editor.page.evaluate(({owner,serverId,intent})=>{const tab=serverId+'|'+location.pathname+location.search;sessionStorage.setItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.editSave']),JSON.stringify({key:intent.operationKey,generation:intent.generation,changes:intent.changes,overwrite:false}));},{owner:editor.owner,serverId:editor.serverId,intent:state.old});await editor.page.reload();await ui(editor);
  const panel=editor.page.locator('details').filter({has:editor.page.locator('summary',{hasText:'차단된 초안과 현재 데이터 비교'})});await panel.locator('summary').click();
  await panel.getByRole('button',{name:'현재 데이터 비교',exact:true}).click();await panel.getByRole('checkbox').waitFor();
  const before=sql('SELECT count(*) FROM qa_publish.points');await panel.getByRole('checkbox').check();await panel.getByRole('button',{name:'선택한 변경을 새 요청으로 준비'}).click();
  const snapshot=await editor.page.evaluate(({owner,serverId})=>{const tab=serverId+'|'+location.pathname+location.search;return {pending:JSON.parse(sessionStorage.getItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.editSave']))),archive:JSON.parse(sessionStorage.getItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.editSaveArchive'])))};},{owner:editor.owner,serverId:editor.serverId});
  assert.notEqual(snapshot.pending.key,state.old.operationKey);assert.equal(snapshot.pending.generation,state.finalGeneration);assert.equal(snapshot.archive.at(-1).key,state.old.operationKey);assert.equal(sql('SELECT count(*) FROM qa_publish.points'),before);
  state.prepared=snapshot.pending;save();mark('actual browser compares blocked draft and prepares explicit new request without writing');
 }
 if(!done('rebased update is checked against later concurrent edits and old draft stays archived')) {
  sql("UPDATE qa_publish.points SET name='restored-current' WHERE name='old-generation-save'");
  await stage(editor,state.oldUpdate.changes);
  await editor.page.evaluate(({owner,serverId,intent})=>{const tab=serverId+'|'+location.pathname+location.search;sessionStorage.setItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.editSave']),JSON.stringify({key:intent.operationKey,generation:intent.generation,changes:intent.changes,overwrite:false}));},{owner:editor.owner,serverId:editor.serverId,intent:state.oldUpdate});await editor.page.reload();await ui(editor);
  const panel=editor.page.locator('details').filter({has:editor.page.locator('summary',{hasText:'차단된 초안과 현재 데이터 비교'})});await panel.locator('summary').click();await panel.getByRole('button',{name:'현재 데이터 비교',exact:true}).click();await panel.getByRole('checkbox').waitFor();assert((await panel.innerText()).includes('restored-current'));
  await panel.getByRole('checkbox').check();await panel.getByRole('button',{name:'선택한 변경을 새 요청으로 준비'}).click();
  sql("UPDATE qa_publish.points SET name='concurrent-after-review' WHERE name='restored-current'");
  const result=await clickSave(editor,'저장 결과 확인');assert.equal(result.status,409,JSON.stringify(result));assert.equal(result.body.code,'FEATURE_CONFLICT');assert.equal(count('concurrent-after-review'),1);assert.equal(count('reviewed-draft'),0);
  const saved=await editor.page.evaluate(({owner,serverId})=>{const tab=serverId+'|'+location.pathname+location.search;return JSON.parse(sessionStorage.getItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.edit'])));},{owner:editor.owner,serverId:editor.serverId});assert.equal(saved.changes[0].original.properties.name,'restored-current');
  mark('rebased update is checked against later concurrent edits and old draft stays archived');
 }
 if(!done('operator UI dark light narrow and keyboard; editor control stays denied')) {
  await ui(a);const panel=a.page.locator('details').filter({has:a.page.locator('summary',{hasText:'운영자 복구 점검'})});await panel.locator('summary').click();await panel.getByRole('button',{name:'복구 상태 조회',exact:true}).click();await panel.getByRole('button',{name:'쓰기 중단',exact:true}).waitFor();
  await a.page.screenshot({path:join(root,'maintenance-dark.png')});
  await a.page.getByRole('button',{name:'밝은 테마로',exact:true}).click();assert.equal(await a.page.evaluate(()=>document.documentElement.dataset.theme),'light');
  await a.page.screenshot({path:join(root,'maintenance-light.png')});await a.page.setViewportSize({width:390,height:844});await a.page.screenshot({path:join(root,'maintenance-mobile.png')});await a.page.setViewportSize({width:1440,height:1000});
  await panel.getByRole('button',{name:'복구 상태 조회',exact:true}).focus();assert.equal(await panel.getByRole('button',{name:'복구 상태 조회',exact:true}).evaluate(el=>el===document.activeElement),true);
  assert.equal((await recovery(editor,'begin',(await recovery(a)).body.revision)).status,403);
  mark('operator UI dark light narrow and keyboard; editor control stays denied');
 }
 if(!done('maintenance drains actual in-flight SQL before closing writes')) {
  sql("CREATE FUNCTION qa_publish.slow_maintenance_insert() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.name='inflight-before-maintenance' THEN PERFORM pg_sleep(3); END IF; RETURN NEW; END $$; CREATE TRIGGER maintenance_slow BEFORE INSERT ON qa_publish.points FOR EACH ROW EXECUTE FUNCTION qa_publish.slow_maintenance_insert()");
  const before=await recovery(a);const request={...intent('inflight',[insert('inflight-before-maintenance')]),generation:before.body.generation};
  const saving=api(editor,request);
  await wait(()=>sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() AND state='active' AND query ILIKE '%INSERT INTO%points%'")!=='0','actual in-flight SQL');
  const start=Date.now(),closing=recovery(b,'begin',before.body.revision);const saved=await saving;const closed=await closing;assert.equal(saved.status,200,JSON.stringify(saved));assert.equal(closed.status,200,JSON.stringify(closed));assert(Date.now()-start>500);assert.equal(count('inflight-before-maintenance'),1);
  sql('ALTER TABLE qa_publish.points DISABLE TRIGGER maintenance_slow');
  assert((await api(editor,{...intent('afterFence',[insert('after-fence-denied')]),generation:before.body.generation})).status>=400);assert.equal(count('after-fence-denied'),0);
  processControl('stop','server');await restart('server');assert.equal((await recovery(a)).body.phase,'maintenance');
  const rotated=await recovery(a,'rotate',(await recovery(a)).body.revision,'55555555-5555-4555-8555-555555555555');assert.equal(rotated.status,200);state.finalGeneration=rotated.body.generation;save();await rotateRestart(state.finalGeneration);const verified=await recovery(a,'verify',(await recovery(a)).body.revision);assert.equal(verified.status,200);assert.equal((await recovery(a,'resume',verified.body.revision)).status,200);
  mark('maintenance drains actual in-flight SQL before closing writes',{waitedForCommit:true});
 }
 const storage=await editor.page.evaluate(()=>Object.fromEntries(Object.keys(sessionStorage).filter(k=>k.startsWith('tastegeo-admin.edit:')).map(k=>[k,JSON.parse(sessionStorage.getItem(k))])));writeFileSync(join(root,'browser-draft-storage.json'),JSON.stringify(storage,null,2));
 writeFileSync(join(root,'database-outcomes.json'),JSON.stringify({original:JSON.parse(sql("SELECT row_to_json(t) FROM (SELECT id,name,ST_AsEWKT(geom) geometry FROM qa_publish.points WHERE id=1)t")),rows:Number(sql('SELECT count(*) FROM qa_publish.points')),receipts:Number(sql('SELECT count(*) FROM tastegeo_edit.operations')),activeLocks:JSON.parse(sql("SELECT json_build_object('tokens',(SELECT count(*) FROM edit_locks.qa_tokens WHERE expires_at>now()),'features',(SELECT count(*) FROM edit_locks.qa_features WHERE expires_at>now()),'mutations',(SELECT count(*) FROM edit_locks.qa_mutations WHERE expires_at>now()))")),events:JSON.parse(sql("SELECT json_agg(t) FROM (SELECT revision,actor,action,generation,phase FROM tastegeo_edit.recovery_events ORDER BY at)t")),recovery:(await recovery(a)).body},null,2));
} finally {for(const b of browsers)await b.close();}
