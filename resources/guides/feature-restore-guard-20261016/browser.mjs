import {createRequire} from 'node:module';
import {randomUUID,createHash} from 'node:crypto';
import {readFileSync,writeFileSync,existsSync} from 'node:fs';
import {spawn,spawnSync} from 'node:child_process';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/feature-restore-guard-20261016'),base='http://localhost:3267',layer='editqa:points';
const {chromium}=createRequire(join(repo,'apps/admin/package.json'))('@playwright/test');
const browsers=await Promise.all([chromium.launch({headless:true}),chromium.launch({headless:true})]);
const read=p=>JSON.parse(readFileSync(join(root,p),'utf8').replace(/^\uFEFF/,''));
const state=existsSync(join(root,'scenario-state.json'))?read('scenario-state.json'):{};
const results=existsSync(join(root,'browser-results.json'))?read('browser-results.json'):[];
const save=()=>writeFileSync(join(root,'scenario-state.json'),JSON.stringify(state,null,2));
const mark=(name,details={})=>{const p=read('processes.json');results.push({name,pass:true,at:new Date().toISOString(),nativeSha256:p.nativeSha256,adminEntrySha256:p.adminEntrySha256,adminBuildId:readFileSync(join(repo,'apps/admin/.runtime/feature-restore-guard-20261016/standalone/.runtime/feature-restore-guard-20261016/BUILD_ID'),'utf8').trim(),lockBackend:p.lockBackend??'disabled',generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),database:readFileSync(join(root,'database.txt'),'utf8').trim(),...details});writeFileSync(join(root,'browser-results.json'),JSON.stringify(results,null,2));console.log(name+'=PASS');};
const done=n=>results.some(r=>r.name===n&&r.pass);
const sleep=ms=>new Promise(ok=>setTimeout(ok,ms));
async function wait(fn,label,ms=45000){const end=Date.now()+ms;while(Date.now()<end){if(await fn())return;await sleep(100);}throw Error('timeout: '+label);}
const sha=p=>createHash('sha256').update(readFileSync(p)).digest('hex');
const pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe');
function sql(q){const r=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5567','-U','geo_edit_recovery','-d',readFileSync(join(root,'database.txt'),'utf8').trim(),'-c',q],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
const count=name=>Number(sql("SELECT count(*) FROM qa_publish.points WHERE name='"+name+"'"));
const receipts=key=>Number(sql("SELECT count(*) FROM tastegeo_edit.operations WHERE key='"+key+"'"));
function control(mode){const token=randomUUID();writeFileSync(join(root,'proxy-control.json'),JSON.stringify({mode,token}));return token;}
function trace(token,phase){return existsSync(join(root,'proxy-trace.jsonl'))&&readFileSync(join(root,'proxy-trace.jsonl'),'utf8').split('\n').filter(Boolean).map(JSON.parse).some(x=>x.token===token&&x.phase===phase);}
function processControl(kind,name){const r=spawnSync(kind==='stop'?'powershell.exe':process.execPath,kind==='stop'?['-NoProfile','-ExecutionPolicy','Bypass','-File',join(import.meta.dirname,'stop-app.ps1'),'-Name',name]:[join(import.meta.dirname,'environment.mjs'),name+'-refresh'],{encoding:'utf8',windowsHide:true,timeout:90000});assert.equal(r.status,0,(r.stdout??'')+(r.stderr??''));}
async function restart(name){processControl('start',name);await wait(async()=>{try{return(await fetch(name==='admin'?base+'/login':'http://127.0.0.1:6868/health/live')).ok;}catch{return false;}},name+' start');}
async function login(role,browser=browsers[0],reuse){const context=reuse??await browser.newContext({viewport:{width:1440,height:1000},locale:'ko-KR'}),page=reuse?context.pages()[0]:await context.newPage();await page.goto(base+'/login');await page.locator('[name=username]').fill('publish-'+role);await page.locator('[name=password]').fill('isolated-publish-password-only-0123456789');await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/**');const list=await(await context.request.get(base+'/api/servers')).json(),serverId=list.servers[0].id;assert.equal((await context.request.post(base+'/api/servers/select',{headers:{Origin:base},data:{id:serverId}})).status(),200);const owner=(await(await context.request.get(base+'/api/auth/identity')).json()).owner;return {context,page,owner,serverId,headers:{Origin:base,'x-tastegeo-server-id':serverId,'x-tastegeo-draft-owner':owner}};}
async function api(user,body){const r=await user.context.request.post(base+'/api/tastegeo/features/transaction',{headers:user.headers,data:body,timeout:60000});return {status:r.status(),body:await r.json().catch(()=>null)};}
async function native(path,body,extra={}){return fetch('http://127.0.0.1:6868'+path,{method:body?'POST':'GET',headers:{authorization:'Bearer isolated-publish-admin-only-0123456789','content-type':'application/json',...extra},...(body?{body:JSON.stringify(body)}:{})});}
function insert(name){return {kind:'insert',id:'new-'+name,properties:{name},geometry:{type:'Point',coordinates:[14137575.33,4439106.79]}};}
function intent(name,changes){if(!state[name]){state[name]={layer,operationKey:randomUUID(),generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),changes,overwrite:false};save();}return state[name];}
async function features(user){const r=await user.context.request.get(base+'/api/tastegeo/features?'+new URLSearchParams({layer,srsName:'EPSG:3857',count:'100'}));assert.equal(r.status(),200);return(await r.json()).features;}
async function bootstrap(){if(state.bootstrapped)return;const config={workspace:'editqa',store:'db',layer:'points',schema:'qa_publish',table:'points',geometry:'point'};for(const step of ['workspace','datastore','featuretype','style','apply']){state.bootstrapKeys??={};state.bootstrapKeys[step]??=randomUUID();save();if(step==='apply'&&!state.bootstrapEtag){state.bootstrapEtag=(await native('/rest/workspaces/editqa/layers/points.json')).headers.get('etag');save();}const etag=step==='apply'?state.bootstrapEtag:undefined;const r=await native('/rest/publication-operations/'+state.bootstrapKeys[step],{step,config,...(etag?{etag}:{})},{'x-tastegeo-publication-owner':'a'.repeat(64)});assert(r.ok,await r.text());}state.bootstrapped=true;save();}
async function ui(user){await user.page.goto(base+'/admin/catalog/layers/view?workspace=editqa&name=points');const button=user.page.getByRole('button',{name:'피처 편집',exact:true});await user.page.getByRole('button',{name:/^(피처 편집|편집 끝내기)$/}).waitFor();if(await button.isVisible())await button.click();await user.page.getByRole('button',{name:/^(저장|저장 결과 확인)$/}).waitFor();}
async function stage(user,changes){await user.page.goto(base+'/admin/catalog/layers/view?workspace=editqa&name=points');await user.page.evaluate(({owner,serverId,changes})=>{const tab=serverId+'|'+location.pathname+location.search;sessionStorage.setItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.edit']),JSON.stringify({changes,undo:[],nextId:2}));},{...user,context:undefined,page:undefined,changes});await ui(user);}
async function clickSave(user,name='저장'){const response=user.page.waitForResponse(r=>r.url().endsWith('/api/tastegeo/features/transaction')&&r.request().method()==='POST');await user.page.getByRole('button',{name,exact:true}).click();const r=await response;return {status:r.status(),body:await r.json()};}
try {
 control('pass');await bootstrap();const a=await login('editor'),b=await login('other',browsers[1]),viewer=await login('viewer');
 const stage=process.argv[2]??'baseline';
 async function inspect(user,key){const r=await user.context.request.get(base+'/api/tastegeo/features/operations?'+new URLSearchParams({key}),{headers:user.headers});return {status:r.status(),body:await r.json()};}
 if(stage==='baseline') {
  if(!done('generation preparation validates configured fence and database')) {
   const r=await a.context.request.get(base+'/api/tastegeo/features/operations?'+new URLSearchParams({prepare:'true',layer}),{headers:a.headers});assert.equal(r.status(),200,await r.text());assert.equal((await r.json()).generation,readFileSync(join(root,'generation.txt'),'utf8').trim());mark('generation preparation validates configured fence and database');
  }
  if(!done('lost committed reply is recoverable read-only and duplicate execute commits once')) {
   const body=intent('lost',[insert('restore_lost')]);control('drop-after');const r=await api(a,body);assert.notEqual(r.status,200);assert.equal(count('restore_lost'),1);control('pass');const before=sql('SELECT count(*) FROM tastegeo_edit.operations');const found=await inspect(a,body.operationKey);assert.equal(found.status,200,JSON.stringify(found));assert.equal(found.body.state,'completed');assert.equal(sql('SELECT count(*) FROM tastegeo_edit.operations'),before);const again=await api(a,body);assert.equal(again.status,200,JSON.stringify(again));assert.equal(count('restore_lost'),1);state.lostResult=again.body;save();mark('lost committed reply is recoverable read-only and duplicate execute commits once');
  }
  if(!done('own list and detail are account isolated and viewer cannot write')) {
   const list=await a.context.request.get(base+'/api/tastegeo/features/operations',{headers:a.headers});assert.equal(list.status(),200);const items=(await list.json()).operations;assert(items.some(x=>x.key===state.lost.operationKey));assert(!JSON.stringify(items).includes('restore_lost'));assert.equal((await inspect(b,state.lost.operationKey)).status,404);assert.equal((await api(viewer,intent('viewer',[insert('viewer_denied')]))).status,403);assert.equal((await b.context.request.get(base+'/api/tastegeo/features/operations',{headers:b.headers})).status(),200);assert.equal(count('viewer_denied'),0);mark('own list and detail are account isolated and viewer cannot write');
  }
  if(!done('uncommitted task lookup and missing metadata never execute a write')) {
   const body=intent('pending',[insert('not_executed')]);sql("CREATE OR REPLACE FUNCTION qa_publish.reject_pending() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.name='not_executed' THEN RAISE EXCEPTION 'fixture'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_pending BEFORE INSERT ON qa_publish.points FOR EACH ROW EXECUTE FUNCTION qa_publish.reject_pending();");const r=await api(a,body);assert.notEqual(r.status,200);sql('DROP TRIGGER reject_pending ON qa_publish.points');const found=await inspect(a,body.operationKey);assert.equal(found.body.state,'unconfirmed');assert.equal(count('not_executed'),0);assert.equal((await inspect(a,randomUUID())).status,404);mark('uncommitted task lookup and missing metadata never execute a write');
  }
  if(!done('operator generation transition waits for in-flight feature transaction')) {
   sql("CREATE OR REPLACE FUNCTION qa_publish.slow_fence() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.name='fence_inflight' THEN PERFORM pg_sleep(4); END IF; RETURN NEW; END $$; CREATE TRIGGER slow_fence BEFORE INSERT ON qa_publish.points FOR EACH ROW EXECUTE FUNCTION qa_publish.slow_fence();");
   const task=api(a,intent('inflight',[insert('fence_inflight')]));
   await wait(()=>Number(sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event='PgSleep'"))>0,'native feature transaction in trigger');
   const blocked=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5567','-U','geo_edit_recovery','-d',readFileSync(join(root,'database.txt'),'utf8').trim(),'-c',"SET lock_timeout='200ms'; UPDATE tastegeo_edit.recovery SET generation='99999999-9999-4999-8999-999999999999' WHERE singleton"],{encoding:'utf8',windowsHide:true});
   assert.notEqual(blocked.status,0);assert.match(blocked.stderr,/lock timeout/);assert.equal((await task).status,200);sql('DROP TRIGGER slow_fence ON qa_publish.points');assert.equal(sql('SELECT generation FROM tastegeo_edit.recovery'),readFileSync(join(root,'generation.txt'),'utf8').trim());mark('operator generation transition waits for in-flight feature transaction');
  }
  if(!done('legacy and changed generation requests are refused without writes')) {
   const body=intent('legacy',[insert('legacy_denied')]);const legacy={...body};delete legacy.generation;assert.equal((await api(a,legacy)).status,409);assert.equal((await api(a,{...state.lost,generation:randomUUID()})).status,409);assert.equal(count('legacy_denied'),0);mark('legacy and changed generation requests are refused without writes');
  }
 }
 if(stage==='restart') {
  if(!done('PostGIS immediate stop and restart preserves committed result once')){const found=await inspect(a,state.lost.operationKey);assert.equal(found.body.state,'completed',JSON.stringify(found));assert.equal((await api(a,state.lost)).status,200);assert.equal(count('restore_lost'),1);assert.equal(sql("SELECT name||':'||ST_AsEWKT(geom) FROM qa_publish.points WHERE id=1"),'preserved:SRID=4326;POINT(127 37)');mark('PostGIS immediate stop and restart preserves committed result once');}
 }
 if(stage==='mismatch') {
  const before=sql('SELECT count(*) FROM qa_publish.points'),r=await api(a,state.lost);assert.notEqual(r.status,200);assert.equal(sql('SELECT count(*) FROM qa_publish.points'),before);const prepared=await a.context.request.get(base+'/api/tastegeo/features/operations?'+new URLSearchParams({prepare:'true',layer}),{headers:a.headers});assert.equal(prepared.status(),503);mark('mismatched DB and external generation block preparation and old execution');
 }
 if(stage==='consistent') {
  if(!done('consistent restore rotates fence and blocks historical intent')) {const found=await inspect(a,state.lost.operationKey);assert.equal(found.body.state,'blocked',JSON.stringify(found));assert.equal((await api(a,state.lost)).status,409);assert.equal(count('restore_lost'),1);const body=intent('fresh',[insert('after_restore')]);const r=await api(a,body);assert.equal(r.status,200,JSON.stringify(r));assert.equal(count('after_restore'),1);mark('consistent restore rotates fence and blocks historical intent');}
 }
 if(stage==='missing-receipts') {
  const before=sql('SELECT count(*) FROM qa_publish.points');assert.equal((await api(a,state.lost)).status,409);const body=intent('missing_receipts',[insert('missing_receipt_denied')]);const r=await api(a,body);assert.notEqual(r.status,200);assert.equal(sql('SELECT count(*) FROM qa_publish.points'),before);assert.equal(count('missing_receipt_denied'),0);mark('incomplete restore with missing results fails closed and old request stays blocked');
 }
 if(stage==='ui') {
  await ui(a);const summary=a.page.locator('summary').filter({hasText:'내 저장 작업'});await summary.click();
  const section=a.page.locator('details').filter({has:summary});await section.getByRole('button',{name:'새로 고침',exact:true}).click();await section.getByText(state.lost.operationKey,{exact:false}).waitFor();
  const row=section.getByText(state.lost.operationKey,{exact:false}).locator('..');await row.getByRole('button',{name:'결과 조회',exact:true}).click();await section.getByRole('status').waitFor();
  await a.page.screenshot({path:join(root,'own-operations-dark.png'),fullPage:true});
  const theme=a.page.getByRole('button',{name:'밝은 테마로',exact:true});await theme.click();assert.equal(await a.page.evaluate(()=>document.documentElement.dataset.theme),'light');await a.page.screenshot({path:join(root,'own-operations-light.png'),fullPage:true});
  await a.page.setViewportSize({width:390,height:844});await a.page.screenshot({path:join(root,'own-operations-mobile.png'),fullPage:true});assert(await a.page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  // Same browser context signs in as a different account; private list must not survive.
  await a.context.clearCookies();await login('other',browsers[0],a.context);await ui(a);await a.page.locator('summary').filter({hasText:'내 저장 작업'}).click();await a.page.locator('details').getByRole('button',{name:'새로 고침',exact:true}).click();await a.page.waitForTimeout(300);assert.equal(await a.page.getByText(state.lost.operationKey,{exact:false}).count(),0);
  mark('own operation UI light dark mobile and same-context account change isolation');
 }
 if(stage==='admin-mismatch') {
  const before=sql('SELECT count(*) FROM qa_publish.points');
  assert.equal((await inspect(a,state.fresh.operationKey)).status,404);
  assert.equal((await api(a,state.fresh)).status,200);
  assert.equal(sql('SELECT count(*) FROM qa_publish.points'),before);assert.equal(count('after_restore'),1);
  mark('older Admin admission snapshot recovers committed result without duplicate writes');
 }
 if(stage==='blocked-ui') {
  const before=sql('SELECT count(*) FROM qa_publish.points');await ui(a);const summary=a.page.locator('summary').filter({hasText:'내 저장 작업'});await summary.click();const section=a.page.locator('details').filter({has:summary});await section.getByRole('button',{name:'새로 고침',exact:true}).click();const row=section.getByText(state.lost.operationKey,{exact:false}).locator('..');await row.getByRole('button',{name:'결과 조회',exact:true}).click();await section.getByRole('status').filter({hasText:'복구 세대'}).waitFor();assert.equal(sql('SELECT count(*) FROM qa_publish.points'),before);await a.page.screenshot({path:join(root,'own-operations-blocked.png'),fullPage:true});mark('final Admin displays restored-generation blocked state without executing writes');
 }
 if(stage==='repaired-results') {
  const body=state.missing_receipts;assert.equal(count('missing_receipt_denied'),0);const r=await api(a,body);assert.equal(r.status,200,JSON.stringify(r));assert.equal(count('missing_receipt_denied'),1);const found=await inspect(a,body.operationKey);assert.equal(found.body.state,'completed');assert.equal((await api(a,body)).status,200);assert.equal(count('missing_receipt_denied'),1);mark('restored result table permits explicit same-intent retry and read-only completion');
 }
 if(stage==='crash-before') {const body=intent('crash',[insert('crash_before_commit')]);save();const r=await api(a,body);assert.notEqual(r.status,200);writeFileSync(join(root,'crash-request-ended.json'),JSON.stringify({status:r.status}));}
 if(stage==='crash-retry') {assert.equal(count('crash_before_commit'),0);assert.equal(receipts(state.crash.operationKey),0);const r=await api(a,state.crash);assert.equal(r.status,200,JSON.stringify(r));assert.equal(count('crash_before_commit'),1);mark('PostGIS crash during feature SQL rolls back data and result and releases claim');}
} finally {await Promise.all(browsers.map(b=>b.close()));}
