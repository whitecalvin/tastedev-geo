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
const browsers=[await chromium.launch({headless:true}),await chromium.launch({headless:true})];
try {
await wait(async()=>{try{return(await fetch(base+'/login')).ok;}catch{return false;}},'Admin');
try {if(!(await fetch(nativeBase+'/health/live')).ok)await startServer();}catch{await startServer();}
if(!progress.bootstrap){const config={workspace:'editqa',store:'db',layer:'points',schema:'qa_publish',table:'points',geometry:'point'};for(const step of ['workspace','datastore','featuretype','style','apply']){progress.keys??={};progress.keys[step]??=randomUUID();if(step==='apply'&&!progress.etag)progress.etag=(await native('/rest/workspaces/editqa/layers/points.json')).headers.get('etag');save();const r=await native('/rest/publication-operations/'+progress.keys[step],{step,config,...(step==='apply'?{etag:progress.etag}:{})});assert(r.ok,'bootstrap '+step+' '+r.status+' '+await r.text());}progress.bootstrap=true;save();}
const admin=await login('admin',browsers[0]),other=await login('operator',browsers[1]);
await record('authorization-minimum-role-and-closed-missing-anchor',async()=>{
 assert.equal(sql('SELECT rolsuper OR rolbypassrls OR rolcreatedb OR rolcreaterole FROM pg_roles WHERE rolname=current_user',true),'f');
 assert.equal(sql("SELECT has_table_privilege(current_user,'tastegeo_edit.recovery_targets','UPDATE')",true),'f');
 assert.equal((await fetch(base+'/api/tastegeo/features/recovery?layer='+layer)).status,401);
 for(const role of ['viewer','editor']){const u=await login(role,browsers[0]);assert.equal((await recovery(u)).status,403);await u.context.close();}
 const s=await checked(admin,'rotate',{generation:randomUUID()});assert.equal(s.check,'RECOVERY_SET_ANCHOR_REQUIRED');assert.equal(s.phase,'maintenance');await closed(admin);return{check:s.check,minimumRole:true,anonymous:401,viewer:403,editor:403};
});
await record('trusted-source-capture-real-backup-and-read-only-set-tool',async()=>{
 const s=await checked(admin,'capture');assert.equal(s.check,'CAPTURED_KEEP_EXTERNALLY');assert.equal(s.manifest.version,3);
 assert.equal(createHash('sha256').update(s.manifestText).digest('hex'),s.manifestDigest);
 progress.digest=s.manifestDigest;save();writeFileSync(join(root,'source-manifest.json'),JSON.stringify({sha256:s.manifestDigest,manifestText:s.manifestText,manifest:s.manifest}));
 stopServer();mkdirSync(join(root,'original'),{recursive:true});copyFileSync(join(root,'state/native.json'),join(root,'original/native.json'));cpSync(join(root,'catalog'),join(root,'original/catalog'),{recursive:true});
 // Preserve an independent source database before any restore/fault injection.
 pgCommand('createdb',['-h','127.0.0.1','-p','5590','-U','geo_set_owner','-T','geo_set_owner','geo_set_original']);
 pgCommand('pg_dump',['-h','127.0.0.1','-p','5590','-U','geo_set_owner','-d','geo_set_owner','--clean','--if-exists','--no-owner','-f',backup]);
 ownProcess(process.execPath,[join(repo,'apps/admin/scripts/recovery-set.mjs'),'create',backup,join(root,'source-manifest.json'),'isolated-source-backup',setPath]);
 ownProcess(process.execPath,[join(repo,'apps/admin/scripts/recovery-set.mjs'),'verify',backup,setPath]);
 writeFileSync(join(root,'wrong-backup.sql'),'wrong backup bytes');
 const bad=spawnSync(process.execPath,[join(repo,'apps/admin/scripts/recovery-set.mjs'),'verify',join(root,'wrong-backup.sql'),setPath],{encoding:'utf8',windowsHide:true});assert.notEqual(bad.status,0);writeFileSync(join(root,'wrong-backup-tool.log'),bad.stderr);
 writeFileSync(join(root,'anchor.txt'),sha(setPath));await startServer();return{backupSha256:sha(backup),setSha256:sha(setPath),manifest:s.manifestDigest,sourcePreserved:'geo_set_original',wrongBytesRejected:true};
});
await record('actual-consistent-version3-restore-resume-and-save',async()=>{
 await reset();await ready(admin);const resumed=await checked(admin,'resume',{expectedManifest:progress.digest});assert.equal(resumed.phase,'normal');
 const r=await admin.context.request.post(base+'/api/tastegeo/features/transaction',{headers:{...admin.headers,'x-tastegeo-draft-owner':admin.owner},data:{layer,operationKey:randomUUID(),generation:readFileSync(join(root,'generation.txt'),'utf8').trim(),changes:[{kind:'insert',id:'set-saved',properties:{name:'saved-after-set-restore'},geometry:{type:'Point',coordinates:[14137575.33,4439106.79]}}],overwrite:false},timeout:45000});assert(r.ok(),await r.text());
 assert.equal(sql("SELECT count(*) FROM qa_publish.points WHERE name='saved-after-set-restore'",true),'1');assert.equal(sql('SELECT count(*) FROM tastegeo_edit.operations',true),'1');return{phase:resumed.phase,saved:1,receipt:1};
});
await record('tampered-missing-set-wrong-backup-and-recapture-denied',async()=>{
 await reset();let s=await checked(admin,'rotate',{generation:randomUUID()});assert.equal(s.check,'RECOVERY_SET_REQUIRED');
 const tampered={...JSON.parse(set()),backupId:'another-backup'};s=await confirm(admin,{recoverySet:JSON.stringify(tampered)});assert.equal(s.check,'RECOVERY_SET_UNTRUSTED');assert(!s.restoreConfirmed);
 s=await confirm(admin,{observedBackupDigest:'b'.repeat(64)});assert.equal(s.check,'BACKUP_CONFIRMATION_REQUIRED');assert(!s.restoreConfirmed);
 s=await checked(admin,'capture');assert.equal(s.check,'SOURCE_CAPTURE_FORBIDDEN');assert.equal(s.manifestDigest,progress.digest);await closed(admin);return{missing:'RECOVERY_SET_REQUIRED',tampered:'RECOVERY_SET_UNTRUSTED',backup:'BACKUP_CONFIRMATION_REQUIRED',capture:s.check};
});
await record('restored-baseline-does-not-match-trusted-set',async()=>{
 await reset();sql("UPDATE tastegeo_edit.recovery SET manifest_digest=repeat('b',64)");const s=await confirm(admin);assert.equal(s.check,'RECOVERY_SET_BASELINE_MISMATCH');assert(!s.restoreConfirmed);await closed(admin);return{check:s.check};
});
await record('actual-restore-data-and-receipt-inconsistency-refuses-resume',async()=>{
 const found=[];
 for(const kind of ['data','receipt']){await reset();if(kind==='data')sql("UPDATE qa_publish.points SET name='inconsistent-data' WHERE id=1");else sql("INSERT INTO tastegeo_edit.operations(key,scope,digest,result) VALUES('aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',repeat('a',64),repeat('b',64),'{}')");await confirm(admin);await rotateSet(admin);const s=await checked(admin,'verify',{expectedManifest:progress.digest});assert.equal(s.check,'CONTENT_MISMATCH');assert.equal(s.phase,'needs_verification');await closed(admin);found.push({kind,check:s.check});}return found;
});
await record('actual-restore-catalog-inconsistency-refuses-resume',async()=>{
 await reset();await confirm(admin);await rotateSet(admin);await expectNative('/rest/workspaces.json',{workspace:{name:'different_restore_catalog'}},'POST',201);const s=await checked(admin,'verify',{expectedManifest:progress.digest});assert.equal(s.check,'CATALOG_CHANGED');await closed(admin);return{check:s.check};
});
await record('lost-confirmation-response-and-restart-recover-durable-state',async()=>{
 await reset();writeFileSync(join(root,'proxy-control.json'),JSON.stringify({mode:'drop-after',recovery:true,action:'confirm_restore',token:randomUUID()}));const r=await recovery(admin,'confirm_restore',{recoverySet:set(),observedBackupDigest:JSON.parse(set()).backupSha256,restoreCompleted:true});assert(r.status>=500);let s=(await recovery(admin)).body;assert(s.restoreConfirmed&&s.setTrusted);stopServer();await startServer();s=(await recovery(admin)).body;assert(s.restoreConfirmed&&s.setTrusted);assert.equal(s.phase,'maintenance');return{lostResponse:r.status,check:s.check,confirmedAfterRestart:true};
});
await record('process-stop-before-commit-remains-closed-and-can-retry',async()=>{
 await reset();const before=(await recovery(admin)).body;
 const owned=JSON.parse(readFileSync(join(root,'processes.json'))).processes.find(p=>p.name==='server');
 const identity=spawnSync('powershell.exe',['-NoProfile','-Command',`$p=Get-CimInstance Win32_Process -Filter 'ProcessId=${owned.pid}'; if ($p.ExecutablePath -ine '${owned.file.replaceAll("'","''")}') { throw 'foreign executable' }; $l=@(Get-NetTCPConnection -LocalPort 6910 -State Listen); if($l.Count -ne 1 -or $l[0].OwningProcess -ne ${owned.pid}) {throw 'foreign listener'}`],{windowsHide:true,encoding:'utf8'});assert.equal(identity.status,0,identity.stderr);
 const blocker=spawn(pg,['-X','-h','127.0.0.1','-p','5590','-U','geo_set_owner','-d','geo_set_owner','-c',"BEGIN; SELECT revision FROM tastegeo_edit.recovery FOR UPDATE; SELECT pg_sleep(20); COMMIT;"],{stdio:'ignore',windowsHide:true});
 await wait(()=>sql("SELECT count(*) FROM pg_stat_activity WHERE query LIKE 'BEGIN; SELECT revision%' AND wait_event='PgSleep'")!=='0','owned row lock');
 const request=recovery(admin,'confirm_restore',{recoverySet:set(),observedBackupDigest:JSON.parse(set()).backupSha256,restoreCompleted:true});
 await wait(()=>sql("SELECT count(*) FROM pg_stat_activity WHERE usename='geo_set_app' AND wait_event_type='Lock'")!=='0','Native transaction lock wait');
 process.kill(owned.pid);sql("SELECT pg_cancel_backend(pid) FROM pg_stat_activity WHERE datname=current_database() AND usename='geo_set_owner' AND query LIKE 'BEGIN; SELECT revision%'");if(blocker.exitCode===null)await new Promise(ok=>blocker.once('exit',ok));const response=await request;assert(response.status>=500);await startServer();const after=(await recovery(admin)).body;assert.equal(after.revision,before.revision);assert.equal(after.restoreConfirmed,false);await closed(admin);await confirm(admin);return{response:response.status,unchangedRevision:true,retryConfirmed:true};
});
await record('two-browser-concurrent-resume-and-old-generation-refusal',async()=>{
 await reset();await ready(admin);const a=(await recovery(admin)).body,b=(await recovery(other)).body;assert.equal(a.revision,b.revision);
 const posts=await Promise.all([[admin,a],[other,b]].map(async([u,s])=>{const r=await u.context.request.post(base+'/api/tastegeo/features/recovery',{headers:{...u.headers,'x-tastegeo-draft-owner':u.owner},data:{layer,action:'resume',revision:s.revision,binding:s.binding,expectedManifest:progress.digest},timeout:45000});return r.status();}));assert.deepEqual(posts.sort(),[200,409]);
 const r=await admin.context.request.post(base+'/api/tastegeo/features/transaction',{headers:{...admin.headers,'x-tastegeo-draft-owner':admin.owner},data:{layer,operationKey:randomUUID(),generation:'11111111-1111-4111-8111-111111111111',changes:[{kind:'insert',id:'old-request',properties:{name:'old-must-not-write'},geometry:{type:'Point',coordinates:[14137575.33,4439106.79]}}],overwrite:false},timeout:45000});assert(!r.ok());assert.equal(sql("SELECT count(*) FROM qa_publish.points WHERE name='old-must-not-write'"),'0');return{resume:posts,oldGeneration:r.status()};
});
await record('changed-external-anchor-blocks-already-verified-resume',async()=>{
 await reset();await ready(admin);writeFileSync(join(root,'anchor.txt'),'b'.repeat(64));stopServer();await startServer();const before=(await recovery(admin)).body;assert.equal(before.setTrusted,false);const s=await checked(admin,'resume',{expectedManifest:progress.digest});assert.equal(s.check,'RECOVERY_SET_UNTRUSTED');assert.equal(s.phase,'needs_verification');await closed(admin);return{check:s.check,setTrusted:false};
});
await record('admin-file-hash-confirm-progress-and-theme-narrow',async()=>{
 await reset();await recoveryUi(admin);await admin.page.getByLabel('원본 복구 세트 파일',{exact:true}).setInputFiles(setPath);await admin.page.getByLabel('복원에 사용한 백업 파일 · 해시 확인',{exact:true}).setInputFiles(backup);await wait(async()=>await admin.page.getByLabel('실제 백업 SHA-256',{exact:true}).inputValue()===JSON.parse(set()).backupSha256,'browser SHA');await admin.page.getByLabel('해당 백업과 카탈로그의 외부 복원을 완료했습니다.',{exact:true}).check();await admin.page.getByRole('button',{name:'외부 복원 완료 확인',exact:true}).click();await admin.page.getByText('백업 파일과 외부 복원 완료를 확인했습니다.',{exact:false}).waitFor();
 await admin.page.reload();await recoveryUi(admin);assert((await recovery(admin)).body.restoreConfirmed);const captures=[];for(const theme of ['light','dark']){await admin.page.emulateMedia({colorScheme:theme});await admin.page.evaluate(theme=>{document.documentElement.dataset.theme=theme;document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.style.colorScheme=theme;},theme);await sleep(200);const file=join(root,'recovery-set-'+theme+'.png');await admin.page.screenshot({path:file});captures.push({theme,sha256:sha(file)});}await admin.page.setViewportSize({width:390,height:1000});await admin.page.keyboard.press('Tab');assert(await admin.page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await admin.page.screenshot({path:join(root,'recovery-set-mobile.png')});return{browserBackupHash:JSON.parse(set()).backupSha256,durableAfterReload:true,captures,width:390};
});
writeFileSync(join(root,'database-outcomes.json'),JSON.stringify({pointRows:sql('SELECT count(*) FROM qa_publish.points'),original:sql('SELECT name FROM qa_publish.points WHERE id=1'),receiptRows:sql('SELECT count(*) FROM tastegeo_edit.operations'),phase:sql('SELECT phase FROM tastegeo_edit.recovery'),sourceOriginal:sql("SELECT datname FROM pg_database WHERE datname='geo_set_original'"),backupSha256:sha(backup),cases:results.length},null,2));
} finally {await Promise.all(browsers.map(b=>b.close()));}
