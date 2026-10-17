import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,existsSync,openSync,cpSync,mkdirSync,copyFileSync} from 'node:fs';
import {spawn,spawnSync} from 'node:child_process';
import {resolve,join} from 'node:path';
import {randomUUID,createHash} from 'node:crypto';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/recovery-set-20261017');
const base='http://localhost:3308',layer='editqa:points',nativeBase='http://127.0.0.1:6910';
const pg=join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe');
const results=existsSync(join(root,'browser-results.json'))?JSON.parse(readFileSync(join(root,'browser-results.json'))):[];
const progress=existsSync(join(root,'business-state.json'))?JSON.parse(readFileSync(join(root,'business-state.json'))):{};
const save=()=>writeFileSync(join(root,'business-state.json'),JSON.stringify(progress,null,2));
const sleep=ms=>new Promise(ok=>setTimeout(ok,ms));
async function wait(fn,label){for(let i=0;i<150;i++){if(await fn())return;await sleep(100);}throw Error('timeout: '+label);}
function sql(query,app=false){const r=spawnSync(pg,['-X','-At','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p','5590','-U',app?'geo_set_app':'geo_set_owner','-d','geo_set_owner','-c',query],{encoding:'utf8',windowsHide:true});assert.equal(r.status,0,r.stderr);return r.stdout.trim();}
async function record(name,fn){if(results.some(r=>r.name===name&&r.pass))return;const details=await fn();results.push({name,pass:true,details,at:new Date().toISOString()});writeFileSync(join(root,'browser-results.json'),JSON.stringify(results,null,2));console.log(name+'=PASS');}
async function native(path,body,method=body?'POST':'GET',token='isolated-publish-admin-only-0123456789') {return fetch(nativeBase+path,{method,headers:{authorization:'Bearer '+token,'content-type':'application/json',...(path.startsWith('/rest/publication-operations/')?{'x-tastegeo-publication-owner':'a'.repeat(64)}:{})},...(body?{body:JSON.stringify(body)}:{})});}
async function expectNative(path,body,method,status=200){const r=await native(path,body,method);assert.equal(r.status,status,await r.text());}
async function login(role,browser){const context=await browser.newContext({viewport:{width:1440,height:1000},locale:'ko-KR'}),page=await context.newPage();await page.goto(base+'/login');await page.locator('[name=username]').fill('publish-'+role);await page.locator('[name=password]').fill('isolated-publish-password-only-0123456789');await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/**');const list=await(await context.request.get(base+'/api/servers')).json();const id=list.servers[0].id;assert.equal((await context.request.post(base+'/api/servers/select',{headers:{Origin:base},data:{id}})).status(),200);return{context,page,owner:(await(await context.request.get(base+'/api/auth/identity')).json()).owner,headers:{Origin:base,'x-tastegeo-server-id':id}};}
async function recovery(user,action,extra={}){const headers={...user.headers,'x-tastegeo-draft-owner':user.owner};const current=await user.context.request.get(base+'/api/tastegeo/features/recovery?'+new URLSearchParams({layer}),{headers});const state=await current.json();if(!action)return{status:current.status(),body:state};const r=await user.context.request.post(base+'/api/tastegeo/features/recovery',{headers,data:{layer,action,revision:state.revision,binding:state.binding,...extra},timeout:45000});return{status:r.status(),body:await r.json()};}
async function closed(user){const r=await user.context.request.post(base+'/api/tastegeo/features/transaction',{headers:{...user.headers,'x-tastegeo-draft-owner':user.owner},data:{layer,operationKey:randomUUID(),generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),changes:[{kind:'insert',id:'coverage-denied',properties:{name:'must-not-write'},geometry:{type:'Point',coordinates:[14137575.33,4439106.79]}}],overwrite:false},timeout:45000});assert(!r.ok(),'closed recovery must reject feature save');assert.equal(sql("SELECT count(*) FROM qa_publish.points WHERE name='must-not-write'",true),'0');return r.status();}
async function checked(user,action,extra={}){const r=await recovery(user,action,extra);assert.equal(r.status,200,JSON.stringify(r));return r.body;}
function ownProcess(file,args){const r=spawnSync(file,args,{encoding:'utf8',windowsHide:true,timeout:60000});assert.equal(r.status,0,(r.stdout??'')+(r.stderr??''));}
async function recoveryUi(user){await user.page.goto(base+'/admin/catalog/layers/view?workspace=editqa&name=points');const edit=user.page.getByRole('button',{name:'피처 편집',exact:true});await user.page.getByRole('button',{name:/^(피처 편집|편집 끝내기)$/}).waitFor();if(await edit.isVisible())await edit.click();await user.page.getByText('운영자 복구 점검',{exact:true}).click();await user.page.getByRole('button',{name:'복구 상태 조회',exact:true}).click();await user.page.getByRole('button',{name:'복구 상태 조회',exact:true}).isEnabled();}
const sha=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
const backup=join(root,'source-backup.sql'),setPath=join(root,'source-set.json');
const set=()=>readFileSync(setPath,'utf8');
function pgCommand(name,args){ownProcess(join(repo,'resources/verification/windows-integrated-20261014/vendor/pgsql/bin',name+'.exe'),args);}
function stopServer(){ownProcess('powershell.exe',['-NoProfile','-ExecutionPolicy','Bypass','-File',join(import.meta.dirname,'stop-app.ps1'),'-Name','server']);}
async function startServer(){ownProcess(process.execPath,[join(import.meta.dirname,'environment.mjs'),'server-refresh']);await wait(async()=>{try{return(await fetch(nativeBase+'/health/live')).ok;}catch{return false;}},'owned Native restart');}
async function reset(){
  stopServer();
  assert.equal(sql('SHOW data_directory').replaceAll('\\','/'),join(root,'postgis').replaceAll('\\','/'));
  pgCommand('psql',['-X','-v','ON_ERROR_STOP=1','--single-transaction','-h','127.0.0.1','-p','5590','-U','geo_set_owner','-d','geo_set_owner','-f',backup]);
  copyFileSync(join(root,'original/native.json'),join(root,'state/native.json'));
  cpSync(join(root,'original/catalog'),join(root,'catalog'),{recursive:true});
  writeFileSync(join(root,'anchor.txt'),sha(setPath));
  await startServer();
}
async function confirm(user,extra={}){return checked(user,'confirm_restore',{recoverySet:set(),observedBackupDigest:JSON.parse(set()).backupSha256,restoreCompleted:true,...extra});}
async function rotateSet(user){const generation=randomUUID(),s=await checked(user,'rotate',{generation});assert.equal(s.phase,'needs_verification');writeFileSync(join(root,'generation.txt'),generation);stopServer();await startServer();return generation;}
async function ready(user){await confirm(user);await rotateSet(user);const s=await checked(user,'verify',{expectedManifest:progress.digest});assert.equal(s.check,'MATCH');assert.equal(s.phase,'verified');return s;}
const browsers=[await chromium.launch({headless:true})];
try {const admin=await login('admin',browsers[0]);await reset();await confirm(admin);await recoveryUi(admin);await admin.page.getByText('운영자 복구 점검',{exact:true}).scrollIntoViewIfNeeded();for(const theme of ['light','dark']){await admin.page.emulateMedia({colorScheme:theme});await admin.page.evaluate(theme=>{document.documentElement.dataset.theme=theme;document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.style.colorScheme=theme;},theme);await admin.page.getByLabel('실제 백업 SHA-256',{exact:true}).scrollIntoViewIfNeeded();await admin.page.screenshot({path:join(root,'recovery-set-controls-'+theme+'.png')});}writeFileSync(join(root,'ui-controls-result.json'),JSON.stringify({pass:true,phase:(await recovery(admin)).body.phase,at:new Date().toISOString()}));}finally{await Promise.all(browsers.map(b=>b.close()));}
