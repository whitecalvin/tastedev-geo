import {createRequire} from 'node:module';
import {randomUUID,createHash} from 'node:crypto';
import {readFileSync,writeFileSync,existsSync,openSync,closeSync} from 'node:fs';
import {spawn,spawnSync} from 'node:child_process';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/restore-consistency-20261017-exact'),base='http://localhost:3297',layer='editqa:points';
const {chromium}=createRequire(join(repo,'apps/admin/package.json'))('@playwright/test');
const browsers=await Promise.all([chromium.launch({headless:true}),chromium.launch({headless:true})]);
const read=p=>JSON.parse(readFileSync(join(root,p),'utf8').replace(/^\uFEFF/,''));
const state=existsSync(join(root,'scenario-state.json'))?read('scenario-state.json'):{};
const results=existsSync(join(root,'browser-results.json'))?read('browser-results.json'):[];
const save=()=>writeFileSync(join(root,'scenario-state.json'),JSON.stringify(state,null,2));
const mark=(name,details={})=>{const p=read('processes.json');results.push({name,pass:true,at:new Date().toISOString(),nativeSha256:p.nativeSha256,adminEntrySha256:p.adminEntrySha256,adminBuildId:readFileSync(join(repo,'apps/admin/.runtime/restore-consistency-20261017-final2/standalone/.runtime/restore-consistency-20261017-final2/BUILD_ID'),'utf8').trim(),lockBackend:p.lockBackend??'disabled',generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),database:readFileSync(join(root,'database.txt'),'utf8').trim(),...details});writeFileSync(join(root,'browser-results.json'),JSON.stringify(results,null,2));console.log(name+'=PASS');};
const done=n=>results.some(r=>r.name===n&&r.pass);
const sleep=ms=>new Promise(ok=>setTimeout(ok,ms));
async function wait(fn,label,ms=45000){const end=Date.now()+ms;while(Date.now()<end){if(await fn())return;await sleep(100);}throw Error('timeout: '+label);}
const sha=p=>createHash('sha256').update(readFileSync(p)).digest('hex');
const pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe');
function sql(q){const r=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5579','-U','geo_consistency_exact_owner','-d',readFileSync(join(root,'database.txt'),'utf8').trim(),'-c',q],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
const count=name=>Number(sql("SELECT count(*) FROM qa_publish.points WHERE name='"+name+"'"));
const receipts=key=>Number(sql("SELECT count(*) FROM tastegeo_edit.operations WHERE key='"+key+"'"));
function control(mode){const token=randomUUID();writeFileSync(join(root,'proxy-control.json'),JSON.stringify({mode,token}));return token;}
function trace(token,phase){return existsSync(join(root,'proxy-trace.jsonl'))&&readFileSync(join(root,'proxy-trace.jsonl'),'utf8').split('\n').filter(Boolean).map(JSON.parse).some(x=>x.token===token&&x.phase===phase);}
function processControl(kind,name){const r=spawnSync(kind==='stop'?'powershell.exe':process.execPath,kind==='stop'?['-NoProfile','-ExecutionPolicy','Bypass','-File',join(import.meta.dirname,'stop-app.ps1'),'-Name',name]:[join(import.meta.dirname,'environment.mjs'),name+'-refresh'],{encoding:'utf8',windowsHide:true,timeout:90000});assert.equal(r.status,0,(r.stdout??'')+(r.stderr??''));}
async function restart(name){processControl('start',name);await wait(async()=>{try{return(await fetch(name==='admin'?base+'/login':'http://127.0.0.1:6898/health/live')).ok;}catch{return false;}},name+' start');}
async function login(role,browser=browsers[0],reuse){const context=reuse??await browser.newContext({viewport:{width:1440,height:1000},locale:'ko-KR'}),page=reuse?context.pages()[0]:await context.newPage();await page.goto(base+'/login');await page.locator('[name=username]').fill('publish-'+role);await page.locator('[name=password]').fill('isolated-publish-password-only-0123456789');await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/**');const list=await(await context.request.get(base+'/api/servers')).json(),serverId=list.servers[0].id;assert.equal((await context.request.post(base+'/api/servers/select',{headers:{Origin:base},data:{id:serverId}})).status(),200);const owner=(await(await context.request.get(base+'/api/auth/identity')).json()).owner;return {context,page,owner,serverId,headers:{Origin:base,'x-tastegeo-server-id':serverId,'x-tastegeo-draft-owner':owner}};}
async function api(user,body){const r=await user.context.request.post(base+'/api/tastegeo/features/transaction',{headers:user.headers,data:body,timeout:60000});return {status:r.status(),body:await r.json().catch(()=>null)};}
async function native(path,body,extra={}){return fetch('http://127.0.0.1:6898'+path,{method:body?'POST':'GET',headers:{authorization:'Bearer isolated-publish-admin-only-0123456789','content-type':'application/json',...extra},...(body?{body:JSON.stringify(body)}:{})});}
function insert(name){return {kind:'insert',id:'new-'+name,properties:{name},geometry:{type:'Point',coordinates:[14137575.33,4439106.79]}};}
function intent(name,changes){if(!state[name]){state[name]={layer,operationKey:randomUUID(),generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),changes,overwrite:false};save();}return state[name];}
async function features(user){const r=await user.context.request.get(base+'/api/tastegeo/features?'+new URLSearchParams({layer,srsName:'EPSG:3857',count:'100'}));assert.equal(r.status(),200);return(await r.json()).features;}
async function bootstrap(){if(state.bootstrapped)return;const config={workspace:'editqa',store:'db',layer:'points',schema:'qa_publish',table:'points',geometry:'point'};for(const step of ['workspace','datastore','featuretype','style','apply']){state.bootstrapKeys??={};state.bootstrapKeys[step]??=randomUUID();save();if(step==='apply'&&!state.bootstrapEtag){state.bootstrapEtag=(await native('/rest/workspaces/editqa/layers/points.json')).headers.get('etag');save();}const etag=step==='apply'?state.bootstrapEtag:undefined;const r=await native('/rest/publication-operations/'+state.bootstrapKeys[step],{step,config,...(etag?{etag}:{})},{'x-tastegeo-publication-owner':'a'.repeat(64)});assert(r.ok,await r.text());}state.bootstrapped=true;save();}
async function ui(user){await user.page.goto(base+'/admin/catalog/layers/view?workspace=editqa&name=points');const button=user.page.getByRole('button',{name:'피처 편집',exact:true});await user.page.getByRole('button',{name:/^(피처 편집|편집 끝내기)$/}).waitFor();if(await button.isVisible())await button.click();await user.page.getByRole('button',{name:/^(저장|저장 결과 확인)$/}).waitFor();}
async function stage(user,changes){await user.page.goto(base+'/admin/catalog/layers/view?workspace=editqa&name=points');await user.page.evaluate(({owner,serverId,changes})=>{const tab=serverId+'|'+location.pathname+location.search;sessionStorage.setItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.edit']),JSON.stringify({changes,undo:[],nextId:2}));},{...user,context:undefined,page:undefined,changes});await ui(user);}
async function clickSave(user,name='저장'){const response=user.page.waitForResponse(r=>r.url().endsWith('/api/tastegeo/features/transaction')&&r.request().method()==='POST');await user.page.getByRole('button',{name,exact:true}).click();const r=await response;return {status:r.status(),body:await r.json()};}

const first='11111111-1111-4111-8111-111111111111',second='22222222-2222-4222-8222-222222222222',third='33333333-3333-4333-8333-333333333333';
const controlBindings=new Map();
async function recovery(user,action,revision,generation,expectedManifest) {
 if(action&&!controlBindings.has(user.owner+':'+revision))await recovery(user);
 const path=base+'/api/tastegeo/features/recovery';
 const r=action?await user.context.request.post(path,{headers:user.headers,data:{layer,action,revision,generation,expectedManifest,binding:controlBindings.get(user.owner+':'+revision)},timeout:60000}):await user.context.request.get(path+'?'+new URLSearchParams({layer}),{headers:user.headers});
 const body=await r.json().catch(()=>null);if(body?.revision&&body?.binding)controlBindings.set(user.owner+':'+body.revision,body.binding);return {status:r.status(),body};
}
function restartOwnedPg() {
 assert(sql('SHOW data_directory').replaceAll('\\','/').includes(join(root,'postgis').replaceAll('\\','/')));
 const ctl=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/pg_ctl.exe');
 for(const [label,args] of [['stop',['-D',join(root,'postgis'),'-m','immediate','-w','stop']],['start',['-D',join(root,'postgis'),'-l',join(root,'postgis.log'),'-o','-h 127.0.0.1 -p 5579','-w','start']]]) {
  const fd=openSync(join(root,'pg-maintenance-'+label+'.log'),'a');const r=spawnSync(ctl,args,{cwd:root,windowsHide:true,stdio:['ignore',fd,fd]});closeSync(fd);assert.equal(r.status,0,'Owned PG '+label);
 }
 writeFileSync(join(root,'pg-maintenance-restart.json'),JSON.stringify({ownershipChecked:true,mode:'immediate',dataDirectory:join(root,'postgis'),at:new Date().toISOString()}));
}
async function rotateRestart(generation){writeFileSync(join(root,'generation.txt'),generation);processControl('stop','server');await restart('server');}

async function checked(user,action,generation,expected) {
 const before=await recovery(user);assert.equal(before.status,200,JSON.stringify(before));
 const result=await recovery(user,action,before.body.revision,generation,expected);assert.equal(result.status,200,JSON.stringify(result));return result.body;
}
async function restore(name,alter='') {
 processControl('stop','server');
 const run=(exe,args)=>{const fd=openSync(join(root,name+'-restore.log'),'a');const p=spawnSync(join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin',exe),args,{windowsHide:true,stdio:['ignore',fd,fd]});closeSync(fd);assert.equal(p.status,0,name+' restore');};
 if(!state.restored?.includes(name)) {
  run('createdb.exe',['-h','127.0.0.1','-p','5579','-U','geo_consistency_exact_owner',name]);
  run('psql.exe',['-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5579','-U','geo_consistency_exact_owner','-d',name,'-f',join(root,'consistent.sql')]);
  state.restored??=[];state.restored.push(name);save();
 }
 writeFileSync(join(root,'database.txt'),name);state.altered??=[];if(alter&&!state.altered.includes(name)){sql('BEGIN;'+alter+';COMMIT;');state.altered.push(name);save();}
 await restart('server');
}
async function prepareRestore(user,name,alter='') {
 await restore(name,alter);const current=await recovery(user);if(['normal','verified'].includes(current.body.phase))await checked(user,'begin');const gen=randomUUID();await checked(user,'rotate',gen);await rotateRestart(gen);
 const s=await recovery(user);assert.equal(s.body.phase,'needs_verification');assert(s.body.externalMatches);return s.body;
}
async function mustBeClosed(user) {
 const gen=readFileSync(join(root,'generation.txt'),'utf8').trim();
 const denied=await api(user,{layer,operationKey:randomUUID(),generation:gen,changes:[insert('must-not-write')],overwrite:false});
 assert(denied.status>=400,JSON.stringify(denied));assert.equal(count('must-not-write'),0);
}
try {
 await wait(async()=>{try{return (await fetch(base+'/login')).ok && (await fetch('http://127.0.0.1:6898/health/live')).ok;}catch{return false;}},'owned apps readiness',60000);
 control('pass');await bootstrap();
 const a=await login('admin'),b=await login('operator',browsers[1]),editor=await login('editor'),viewer=await login('viewer');
 if(!done('minimum-role and control permissions final')) {
  const privileges=sql("SELECT json_build_object('superuser',rolsuper,'bypassrls',rolbypassrls,'createdb',rolcreatedb,'createrole',rolcreaterole,'updateReceipts',has_table_privilege('geo_consistency_exact_app','tastegeo_edit.operations','UPDATE'),'deleteReceipts',has_table_privilege('geo_consistency_exact_app','tastegeo_edit.operations','DELETE'),'changeTargets',has_table_privilege('geo_consistency_exact_app','tastegeo_edit.recovery_targets','UPDATE'),'helper',has_function_privilege('geo_consistency_exact_app','tastegeo_edit.lock_recovery_targets()','EXECUTE')) FROM pg_roles WHERE rolname='geo_consistency_exact_app'");
  const p=JSON.parse(privileges);for(const k of ['superuser','bypassrls','createdb','createrole','updateReceipts','deleteReceipts','changeTargets'])assert.equal(p[k],false);assert(p.helper);
  assert.equal((await fetch(base+'/api/tastegeo/features/recovery?layer='+layer)).status,401);
  for(const u of [editor,viewer])assert.equal((await recovery(u)).status,403);
  const badOwner=await a.context.request.get(base+'/api/tastegeo/features/recovery?layer='+layer,{headers:{...a.headers,'x-tastegeo-draft-owner':editor.owner}});assert.equal(badOwner.status(),409);
  const direct=await fetch('http://127.0.0.1:6898/rest/feature-edit-operations/'+randomUUID(),{method:'POST',headers:{authorization:'Bearer isolated-publish-reader-only-0123456789','x-tastegeo-edit-owner':'a'.repeat(64),'x-tastegeo-edit-digest':'b'.repeat(64),'x-tastegeo-edit-mode':'recovery','x-tastegeo-recovery-action':'capture','content-type':'application/xml'},body:'<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Delete typeName="editqa:points"/></wfs:Transaction>'});assert.equal(direct.status,403);
  mark('minimum-role and control permissions final',{privileges:p});
 }
 if(!done('capture export and real saved edit backup')) {
  await mustBeClosed(editor);
  let s=await checked(a,'capture');assert.equal(s.check,'CAPTURED_KEEP_EXTERNALLY');assert.equal(s.manifest.targets.length,3);
  const digest=s.manifestDigest;assert.match(digest,/^[0-9a-f]{64}$/);
  const gen=randomUUID();await checked(a,'rotate',gen);await rotateRestart(gen);
  s=await checked(a,'verify',undefined,digest);assert.equal(s.check,'MATCH');assert.equal(s.phase,'verified');
  s=await checked(a,'resume',undefined,digest);assert.equal(s.phase,'normal');
  const saved={layer,operationKey:randomUUID(),generation:gen,changes:[insert('before-backup')],overwrite:false};
  assert.equal((await api(viewer,saved)).status,403);assert.equal((await api(editor,saved)).status,200);assert.equal(count('before-backup'),1);assert.equal(receipts(saved.operationKey),1);
  await checked(a,'begin');s=await checked(a,'capture');state.digest=s.manifestDigest;state.saved=saved;save();
  writeFileSync(join(root,'external-manifest.json'),JSON.stringify({sha256:s.manifestDigest,manifest:s.manifest},null,2));
  const dump=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/pg_dump.exe');
  const result=spawnSync(dump,['-h','127.0.0.1','-p','5579','-U','geo_consistency_exact_owner','-d',readFileSync(join(root,'database.txt'),'utf8').trim(),'-f',join(root,'consistent.sql')],{windowsHide:true,encoding:'utf8'});assert.equal(result.status,0,result.stderr);
  assert.equal(Number(sql('SELECT count(*) FROM qa_publish.points')),2);assert.equal(Number(sql('SELECT count(*) FROM tastegeo_edit.operations')),1);
  mark('capture export and real saved edit backup',{manifestDigest:state.digest,backupSha256:sha(join(root,'consistent.sql'))});
 }
 if(!done('consistent actual restore and two-browser concurrent resume')) {
  await prepareRestore(a,'consistent_restore');let s=await checked(a,'verify',undefined,state.digest);assert.equal(s.phase,'verified');assert.equal(s.check,'MATCH');
  const [sa,sb]=await Promise.all([recovery(a),recovery(b)]);assert.equal(sa.body.revision,sb.body.revision);
  const race=await Promise.all([recovery(a,'resume',sa.body.revision,undefined,state.digest),recovery(b,'resume',sb.body.revision,undefined,state.digest)]);
  assert.deepEqual(race.map(r=>r.status).sort(),[200,409]);assert.equal((await recovery(a)).body.phase,'normal');
  const gen=readFileSync(join(root,'generation.txt'),'utf8').trim();assert.equal((await api(editor,{layer,operationKey:randomUUID(),generation:gen,changes:[insert('after-consistent-restore')],overwrite:false})).status,200);
  assert.equal((await api(editor,state.saved)).status>=400,true);assert.equal(count('before-backup'),1);assert.equal(count('after-consistent-restore'),1);
  mark('consistent actual restore and two-browser concurrent resume',{statuses:race.map(r=>r.status)});
 }
 for(const [name,alter,target] of [
  ['measure_restore',"UPDATE qa_publish.measured SET geom=ST_GeomFromEWKT('SRID=4326;POINT M(127 37 2)') WHERE id=1",'qa_publish'],
  ['data_only_restore',"UPDATE qa_publish.points SET name='inconsistent-data' WHERE id=1",'qa_publish'],
  ['results_only_restore','DELETE FROM tastegeo_edit.operations','tastegeo_edit'],
  ['schema_restore',"ALTER TABLE qa_publish.points ALTER COLUMN name SET DEFAULT 'changed-default'",'qa_publish'],
  ['sequence_restore',"SELECT setval('qa_publish.points_id_seq',999,true)",'qa_publish'],
  ['registration_restore',"INSERT INTO tastegeo_edit.recovery_targets VALUES('public','missing_table')",null],
 ]) {
  if(done(name))continue;
  await prepareRestore(a,name,alter);const s=await recovery(a);const checkedResult=await recovery(a,'verify',s.body.revision,undefined,state.digest);
  if(target){assert.equal(checkedResult.status,200,JSON.stringify(checkedResult));assert.equal(checkedResult.body.check,'CONTENT_MISMATCH');assert.equal(checkedResult.body.phase,'needs_verification');const old=checkedResult.body.manifest.targets,newer=checkedResult.body.observedManifest.targets;assert(old.some(t=>t.table.includes(target)&&JSON.stringify(t)!==JSON.stringify(newer.find(n=>n.table===t.table))));}
  else {assert.equal(checkedResult.status,503);assert.equal((await recovery(a)).body.revision,s.body.revision);}
  await mustBeClosed(editor);mark(name,{check:checkedResult.body?.check,status:checkedResult.status});
 }
 if(!done('lost resume response is uncertain; refresh observes committed normal state')) {
  await prepareRestore(a,'lost_resume_restore');let s=await checked(a,'verify',undefined,state.digest);assert.equal(s.phase,'verified');
  writeFileSync(join(root,'proxy-control.json'),JSON.stringify({mode:'drop-after',token:randomUUID(),recovery:true,action:'resume'}));
  const lost=await recovery(a,'resume',s.revision,undefined,state.digest);assert.equal(lost.status,503);assert.match(lost.body.message,/결과를 확인하지 못했습니다/);assert(!lost.body.message.includes('재개하지 않았습니다'));
  s=(await recovery(a)).body;assert.equal(s.phase,'normal');assert.equal(s.check,'MATCH');mark('lost resume response is uncertain; refresh observes committed normal state',{responseStatus:lost.status});
 }
 if(!done('external manifest and missing baseline cannot authorize resume')) {
  await prepareRestore(a,'external_mismatch');let s=await checked(a,'verify',undefined,'f'.repeat(64));assert.equal(s.check,'BASELINE_MISMATCH');assert.equal(s.phase,'needs_verification');await mustBeClosed(editor);
  sql('UPDATE tastegeo_edit.recovery SET manifest=NULL');s=await checked(a,'verify',undefined,state.digest);assert.equal(s.check,'MISSING_MANIFEST');await mustBeClosed(editor);
  mark('external manifest and missing baseline cannot authorize resume');
 }
 if(!done('resume rechecks content modified after successful verification')) {
  await prepareRestore(a,'changed_after_verify');let s=await checked(a,'verify',undefined,state.digest);assert.equal(s.phase,'verified');
  sql("UPDATE qa_publish.points SET name='changed-after-verify' WHERE id=1");
  s=await checked(a,'resume',undefined,state.digest);assert.equal(s.phase,'needs_verification');assert.equal(s.check,'CONTENT_MISMATCH');await mustBeClosed(editor);
  state.uiDatabase='changed_after_verify';save();mark('resume rechecks content modified after successful verification');
 }
 if(!done('missing minimum SELECT privilege fails closed and repair resumes verification')) {
  await prepareRestore(a,'privilege_restore');sql('REVOKE SELECT ON tastegeo_edit.operations FROM geo_consistency_exact_app');
  let s=await recovery(a);const fail=await recovery(a,'verify',s.body.revision,undefined,state.digest);assert.equal(fail.status,503);assert.match(fail.body.message,/DB 권한/);assert(!fail.body.message.startsWith('{'));assert.equal((await recovery(a)).body.revision,s.body.revision);
  sql('GRANT SELECT ON tastegeo_edit.operations TO geo_consistency_exact_app');s=await checked(a,'verify',undefined,state.digest);assert.equal(s.phase,'verified');
  mark('missing minimum SELECT privilege fails closed and repair resumes verification');
 }
 if(!done('interrupted check cannot commit verified state; exact revision retry works')) {
  await prepareRestore(a,'interrupted_restore');const s=await recovery(a);
  const output=openSync(join(root,'blocking-writer.log'),'a');const blocker=spawn(pg,['-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5579','-U','geo_consistency_exact_owner','-d','interrupted_restore','-c',"BEGIN; LOCK TABLE qa_publish.points IN ACCESS EXCLUSIVE MODE; SELECT pg_sleep(30) /* consistency-owned-blocker */; COMMIT;"],{windowsHide:true,stdio:['ignore',output,output]});closeSync(output);
  await wait(()=>Number(sql("SELECT count(*) FROM pg_stat_activity WHERE datname='interrupted_restore' AND query LIKE '%consistency-owned-blocker%' AND pid<>pg_backend_pid() AND wait_event='PgSleep'"))===1,'owned blocker');
  const request=recovery(a,'verify',s.body.revision,undefined,state.digest);
  await wait(()=>Number(sql("SELECT count(*) FROM pg_stat_activity WHERE usename='geo_consistency_exact_app' AND datname='interrupted_restore' AND wait_event_type='Lock'"))>=1,'actual check lock wait');
  processControl('stop','server');const interrupted=await request;assert(interrupted.status>=400);
  sql("SELECT pg_cancel_backend(pid) FROM pg_stat_activity WHERE datname='interrupted_restore' AND usename='geo_consistency_exact_owner' AND query LIKE '%consistency-owned-blocker%' AND pid<>pg_backend_pid()");
  await new Promise(ok=>blocker.exitCode!==null?ok():blocker.once('exit',ok));await restart('server');
  const after=await recovery(a);assert.equal(after.body.revision,s.body.revision);assert.equal(after.body.phase,'needs_verification');
  const retried=await recovery(a,'verify',s.body.revision,undefined,state.digest);assert.equal(retried.status,200);assert.equal(retried.body.phase,'verified');
  mark('interrupted check cannot commit verified state; exact revision retry works',{interruptedStatus:interrupted.status});
 }
 if(!done('bounded row scan refuses oversized registered table')) {
  await prepareRestore(a,'bounded_restore',"CREATE TABLE qa_publish.too_many AS SELECT generate_series(1,100001) AS id; GRANT SELECT ON qa_publish.too_many TO geo_consistency_exact_app; INSERT INTO tastegeo_edit.recovery_targets VALUES('qa_publish','too_many')");
  const s=await recovery(a);assert.equal((await recovery(a,'verify',s.body.revision,undefined,state.digest)).status,409);assert.equal((await recovery(a)).body.phase,'needs_verification');await mustBeClosed(editor);
  mark('bounded row scan refuses oversized registered table');
 }
 if(!done('Admin displays mismatch and actions; external digest is explicit')) {
  processControl('stop','server');writeFileSync(join(root,'database.txt'),'changed_after_verify');writeFileSync(join(root,'generation.txt'),sql('SELECT generation FROM tastegeo_edit.recovery WHERE singleton'));await restart('server');await ui(a);
  const panel=a.page.locator('details').filter({has:a.page.getByText('운영자 복구 점검',{exact:true})});await panel.locator('summary').click();
  await panel.getByRole('button',{name:'복구 상태 조회',exact:true}).click();await panel.getByText(/불일치 대상/).waitFor();assert(await panel.getByText(/같은 백업의 전체 대상/).isVisible());
  assert(await panel.getByRole('button',{name:'복구 점검',exact:true}).isDisabled());assert.equal(await panel.getByRole('button',{name:'쓰기 재개',exact:true}).count(),0);
  await panel.getByLabel('외부에 보관한 점검 명세 SHA-256').fill(state.digest);assert(await panel.getByRole('button',{name:'복구 점검',exact:true}).isEnabled());
  const download=a.page.waitForEvent('download');await panel.getByRole('button',{name:'점검 명세 내려받기'}).click();await(await download).saveAs(join(root,'ui-export.json'));assert.equal(read('ui-export.json').sha256,state.digest);
  for(const theme of ['dark','light']){await a.page.evaluate(theme=>{document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.dataset.theme=theme;},theme);await panel.screenshot({path:join(root,'consistency-'+theme+'.png')});}
  await a.page.setViewportSize({width:390,height:844});await panel.screenshot({path:join(root,'consistency-mobile.png')});assert.equal(await a.page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
  await panel.getByLabel('외부에 보관한 점검 명세 SHA-256').focus();await a.page.keyboard.press('Tab');assert(await panel.getByRole('button',{name:'복구 점검',exact:true}).evaluate(e=>e===document.activeElement));
  mark('Admin displays mismatch and actions; external digest is explicit',{rows:Number(sql('SELECT count(*) FROM qa_publish.points')),receipts:Number(sql('SELECT count(*) FROM tastegeo_edit.operations'))});
 }
 writeFileSync(join(root,'final-database.json'),JSON.stringify({database:readFileSync(join(root,'database.txt'),'utf8').trim(),state:await recovery(a),original:sql('SELECT id,name,ST_AsEWKT(geom) FROM qa_publish.points ORDER BY id'),activeLocks:sql('SELECT (SELECT count(*) FROM edit_locks.qa_tokens)+(SELECT count(*) FROM edit_locks.qa_features)+(SELECT count(*) FROM edit_locks.qa_mutations)')}));
} catch(error){writeFileSync(join(root,'browser-failure-'+Date.now()+'.json'),JSON.stringify({message:error.message,stack:error.stack,at:new Date().toISOString()},null,2));throw error;}
finally {await Promise.all(browsers.map(b=>b.close()));}
