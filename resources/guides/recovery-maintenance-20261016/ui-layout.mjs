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


try {
 await wait(async()=>{try{return (await fetch(base+'/login')).ok&&(await fetch('http://127.0.0.1:6878/health/live')).ok;}catch{return false;}},'owned apps ready');
 const editor=await login('editor'),a=await login('admin',browsers[1]);
 await stage(editor,state.oldUpdate.changes);
 await editor.page.evaluate(({owner,serverId,intent})=>{const tab=serverId+'|'+location.pathname+location.search;sessionStorage.setItem('tastegeo-admin.edit:'+JSON.stringify([owner,tab,'layerDetail.editSave']),JSON.stringify({key:intent.operationKey,generation:intent.generation,changes:intent.changes,overwrite:false}));},{owner:editor.owner,serverId:editor.serverId,intent:state.oldUpdate});await editor.page.reload();await ui(editor);
 const panel=editor.page.locator('details').filter({has:editor.page.locator('summary',{hasText:'차단된 초안과 현재 데이터 비교'})});await panel.locator('summary').click();await panel.getByRole('button',{name:'현재 데이터 비교',exact:true}).click();await panel.getByRole('checkbox').waitFor();
 assert.deepEqual(await panel.locator('dt').allTextContents(),['원본','요청 변경','현재']);
 assert((await panel.locator('dd').nth(0).innerText()).includes('old-generation-save'));assert((await panel.locator('dd').nth(1).innerText()).includes('reviewed-draft'));assert((await panel.locator('dd').nth(2).innerText()).includes('concurrent-after-review'));
 const checkbox=panel.getByRole('checkbox');assert.equal(await checkbox.isChecked(),false);await checkbox.focus();await checkbox.press('Space');assert.equal(await checkbox.isChecked(),true);await checkbox.press('Space');assert.equal(await checkbox.isChecked(),false);
 await panel.screenshot({path:join(root,'comparison-dark-final.png')});
 await editor.page.getByRole('button',{name:'밝은 테마로',exact:true}).click();assert.equal(await editor.page.evaluate(()=>document.documentElement.dataset.theme),'light');await panel.screenshot({path:join(root,'comparison-light-final.png')});
 await editor.page.setViewportSize({width:390,height:844});await panel.screenshot({path:join(root,'comparison-mobile-final.png')});assert((await panel.boundingBox()).width<=390);
 await ui(a);const operator=a.page.locator('details').filter({has:a.page.locator('summary',{hasText:'운영자 복구 점검'})});await operator.locator('summary').click();await operator.getByRole('button',{name:'복구 상태 조회',exact:true}).click();await operator.getByRole('button',{name:'쓰기 중단',exact:true}).waitFor();await a.page.setViewportSize({width:390,height:844});await operator.screenshot({path:join(root,'maintenance-mobile-panel-final.png')});assert((await operator.boundingBox()).width<=390);
 assert.equal(count('reviewed-draft'),0);assert.equal(sql('SELECT count(*) FROM qa_publish.points'),'4');
 mark('comparison layout displays original requested current attributes in both themes and narrow width');
} finally {for(const b of browsers)await b.close();}
