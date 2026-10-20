import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {cpSync,mkdirSync,readFileSync,writeFileSync,openSync,existsSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createServer} from 'node:net';
import {createHash,randomBytes,pbkdf2Sync} from 'node:crypto';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
import {decryptSession,encryptSession} from '../../../apps/admin/lib/auth/crypto.ts';
const repo=resolve(import.meta.dirname,'../../..'),root=join(import.meta.dirname,process.argv[2]||'actual-1');mkdirSync(root,{recursive:true});
const nativePort=6980,adminPort=3350,nativeBase=`http://127.0.0.1:${nativePort}`,base=`http://localhost:${adminPort}`,VERSION='x-tastegeo-catalog-version';
for(const port of [nativePort,adminPort])await new Promise((ok,fail)=>{const s=createServer();s.once('error',fail);s.listen(port,'127.0.0.1',()=>s.close(ok));});
const state=join(root,'state'),catalog=join(root,'catalog'),payload=join(root,'payload');for(const dir of [state,catalog,payload,join(catalog,'workspaces/alpha')])mkdirSync(dir,{recursive:true});
writeFileSync(join(catalog,'global.xml'),'<global/>',{flag:'wx'});writeFileSync(join(catalog,'workspaces/alpha/workspace.xml'),'<workspace><name>alpha</name></workspace>',{flag:'wx'});writeFileSync(join(catalog,'workspaces/alpha/namespace.xml'),'<namespace><prefix>alpha</prefix><uri>https://example.invalid/alpha</uri></namespace>',{flag:'wx'});
const native=join(payload,'tastegeo-server.exe');cpSync(join(repo,'target/release/tastegeo-server.exe'),native,{errorOnExist:true,force:false});
const sha=p=>createHash('sha256').update(readFileSync(p)).digest('hex');
const env={...process.env};for(const key of Object.keys(env))if(/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|KC_|NEXT_PUBLIC|NODE_OPTIONS)/i.test(key))delete env[key];
Object.assign(env,{TEMP:join(root,'temp'),TMP:join(root,'temp')});mkdirSync(env.TEMP,{recursive:true});
const nativeAdmin=randomBytes(36).toString('base64url'),nativeReader=randomBytes(36).toString('base64url'),sessionSecret=randomBytes(48).toString('base64url'),password=randomBytes(24).toString('base64url');
const salt=randomBytes(16),hash=['pbkdf2-sha256','100000',salt.toString('base64url'),pbkdf2Sync(password,salt,100000,32,'sha256').toString('base64url')].join(':');
const stamp=new Date().toISOString();writeFileSync(join(state,'users.json'),JSON.stringify({users:[['bob','editor'],['viewer','viewer']].map(([name,role])=>({id:'catalog-'+name,username:'catalog-'+name,displayName:'Catalog '+name,role,passwordHash:hash,disabled:false,createdAt:stamp,updatedAt:stamp}))}),{flag:'wx'});
const nativeEnv={...env,GEOSERVER_DATA_DIR:catalog,GEOSERVER_RS_STATE_PATH:join(state,'native.json'),GEOSERVER_RS_LISTEN_ADDRESS:'127.0.0.1:'+nativePort,GEOSERVER_RS_BEARER_TOKEN:nativeReader,GEOSERVER_RS_ADMIN_BEARER_TOKEN:nativeAdmin};
const app=join(repo,'apps/admin'),dist='.runtime/workspace-drafts-final-20261020',build=join(app,dist),standalone=join(build,'standalone');cpSync(join(build,'static'),join(standalone,dist,'static'),{recursive:true});cpSync(join(app,'public'),join(standalone,'public'),{recursive:true});cpSync(join(standalone,'server.js'),join(standalone,'server.cjs'));
const adminEnv={...env,NODE_ENV:'production',HOSTNAME:'127.0.0.1',PORT:String(adminPort),NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_TRUST_PROXY:'true',TASTEGEO_ADMIN_USERNAME:'catalog-alice',TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:sessionSecret,TASTEGEO_ADMIN_CREDENTIALS_FILE:join(state,'credentials'),TASTEGEO_ADMIN_USERS_FILE:join(state,'users.json'),TASTEGEO_ADMIN_SERVERS_FILE:join(state,'servers.json'),TASTEGEO_ADMIN_SNAPSHOTS_DIR:join(state,'snapshots'),TASTEGEO_AUDIT_FILE:join(state,'audit.jsonl'),TASTEGEO_BASE_URL:nativeBase,TASTEGEO_SERVER_NAME:'Isolated draft Native',TASTEGEO_AUTH_MODE:'bearer',TASTEGEO_BEARER_TOKEN:nativeAdmin,TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0',TASTEGEO_OIDC_ISSUER:'',TASTEGEO_OIDC_CLIENT_ID:''};
const owned=[];let nativeChild,adminChild,browser,restarts=0;
function launch(file,args,cwd,environment,name){const p=spawn(file,args,{cwd,env:environment,windowsHide:true,stdio:['ignore',openSync(join(root,name+'.log'),'wx'),openSync(join(root,name+'-error.log'),'wx')]});owned.push(p);return p;}
async function stop(p){if(!p||p.exitCode!==null||p.signalCode!==null)return;p.kill();await new Promise(ok=>{const timer=setTimeout(ok,5000);p.once('exit',()=>{clearTimeout(timer);ok();});});assert(p.exitCode!==null||p.signalCode!==null,'Owned process must stop');}
async function waitReady(url,p){for(let i=0;i<200;i++){assert.equal(p.exitCode,null,'Owned service exited');try{if((await fetch(url)).ok)return;}catch{}await new Promise(ok=>setTimeout(ok,100));}throw Error('Owned service readiness timeout');}
async function startNative(){nativeChild=launch(native,[],root,nativeEnv,'native-'+restarts++);await waitReady(nativeBase+'/health/live',nativeChild);}
const data=[];function record(name,extra={}){data.push({name,pass:true,...extra});writeFileSync(join(root,'progress.json'),JSON.stringify(data,null,2));}
async function direct(path,method='GET',body,version){return fetch(nativeBase+path,{method,headers:{authorization:'Bearer '+nativeAdmin,'content-type':'application/json',...(version?{[VERSION]:version}:{})},...(body?{body:JSON.stringify(body)}:{})});}
async function seed(name){const result=await direct('/rest/namespaces.json','POST',{namespace:{prefix:name,uri:'https://example.invalid/original-'+name}});assert.equal(result.status,201);}
async function current(name){const response=await direct('/rest/namespaces/'+name+'.json');return{status:response.status,version:response.headers.get(VERSION),body:response.ok?await response.json():null};}
const uri=label=>'https://example.invalid/'+label;
async function login(page,username){await page.goto(base+'/login?returnTo='+encodeURIComponent('/admin/catalog/namespaces'));await page.locator('[name=username]').fill(username);await page.locator('[name=password]').fill(password);await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/catalog/namespaces');}
async function choose(context){const response=await context.request.post(base+'/api/servers/select',{headers:{Origin:base},data:{id:'default'}});assert.equal(response.status(),200);}
const editor=page=>page.getByRole('dialog',{name:'네임스페이스 수정',exact:true});
async function open(page,name){await page.goto(base+'/admin/catalog/namespaces');await page.getByRole('button',{name:name+' 수정',exact:true}).click();await editor(page).waitFor();}
async function save(page){const response=page.waitForResponse(r=>r.request().method()==='PUT'&&new URL(r.url()).pathname.startsWith('/api/tastegeo/catalog/'));await editor(page).getByRole('button',{name:'저장',exact:true}).click();return(await response).status();}
async function discard(page){page.once('dialog',dialog=>dialog.accept());await editor(page).getByRole('button',{name:'취소',exact:true}).click();await editor(page).waitFor({state:'hidden'});}
async function compare(page){await editor(page).getByRole('button',{name:'현재 데이터 비교',exact:true}).click();await editor(page).getByRole('button',{name:'현재 기준으로 초안 다시 준비',exact:true}).click();}

let inspectedPage;
async function loginAt(page,username,target='/admin/workspace'){
 await page.goto(base+'/login?returnTo='+encodeURIComponent(target));await page.locator('[name=username]').fill(username);await page.locator('[name=password]').fill(password);await page.locator('button[type=submit]').click();await page.waitForURL(u=>u.pathname===target.split('?')[0]);
}
async function hide(page){await editor(page).getByRole('button',{name:'닫기 (초안 보존)',exact:true}).click();await editor(page).waitFor({state:'hidden'});}
async function confirmAction(page, action, accept){const shown=page.waitForEvent('dialog');const clicked=action();const dialog=await shown;if(accept)await dialog.accept();else await dialog.dismiss();await clicked;}
async function closeAll(page){
 const handler=dialog=>dialog.accept();page.on('dialog',handler);
 try{await page.getByRole('tab').first().click({button:'right'});await page.getByRole('menuitem',{name:'모두 닫기',exact:true}).click();await page.waitForURL('**/admin/workspace');await page.waitForFunction(()=>document.querySelectorAll('[role=tab]').length===0);}finally{page.off('dialog',handler);}
}
const rows=page=>page.locator('[data-draft]');
async function restoreCatalog(page,name){const row=rows(page).filter({hasText:'네임스페이스 · '+name});await row.waitFor();await row.getByRole('button',{name:'복원',exact:true}).click();await editor(page).waitFor();}
try{
 assert.equal(sha(native),'138e22d55bfc196979be646303a27261f927d57dc7adfd1af52f95c3d1bb0d2c');
 await startNative();adminChild=launch(process.execPath,[join(standalone,'server.cjs')],standalone,adminEnv,'admin');await waitReady(base+'/login',adminChild);
 for(const name of ['expire','deleted'])await seed(name);
 browser=await chromium.launch({headless:true});const alice=await browser.newContext({viewport:{width:1440,height:1100},locale:'ko-KR'});const ap=await alice.newPage();inspectedPage=ap;const errors=[];ap.on('pageerror',e=>errors.push(e.message));
 await loginAt(ap,'catalog-alice','/admin/catalog/namespaces');await choose(alice);await ap.reload();
 await open(ap,'expire');await editor(ap).getByRole('textbox',{name:/^URI/}).fill(uri('expiry-draft'));await hide(ap);await closeAll(ap);await rows(ap).filter({hasText:'네임스페이스 · expire'}).waitFor();
 const expireRow=rows(ap).filter({hasText:'네임스페이스 · expire'});await confirmAction(ap,()=>expireRow.getByRole('button',{name:'초안 삭제',exact:true}).click(),false);await expireRow.waitFor();await confirmAction(ap,()=>expireRow.getByRole('button',{name:'초안 삭제',exact:true}).click(),true);await expireRow.waitFor({state:'hidden'});await ap.goto(base+'/admin/catalog/namespaces');await ap.getByRole('button',{name:'expire 수정',exact:true}).waitFor();assert.equal(await editor(ap).count(),0);await ap.getByRole('button',{name:'expire 수정',exact:true}).click();assert.equal(await editor(ap).getByRole('textbox',{name:/^URI/}).inputValue(),uri('original-expire'));record('explicit-discard-cancel-accept-clears-storage-and-live-cache');
 await editor(ap).getByRole('button',{name:'닫기 (초안 보존)',exact:true}).click();await closeAll(ap);const cleanRow=rows(ap).filter({hasText:'네임스페이스 · expire'});await cleanRow.waitFor();await confirmAction(ap,()=>cleanRow.getByRole('button',{name:'초안 삭제',exact:true}).click(),true);await cleanRow.waitFor({state:'hidden'});
 await open(ap,'deleted');await editor(ap).getByRole('textbox',{name:/^URI/}).fill(uri('deleted-draft'));await hide(ap);await closeAll(ap);assert((await direct('/rest/namespaces/deleted.json','DELETE')).ok);await restoreCatalog(ap,'deleted');assert.equal(await save(ap),404);assert.equal((await current('deleted')).status,404);record('restored-deleted-resource-not-recreated404');await hide(ap);await closeAll(ap);
 const sld='<StyledLayerDescriptor version="1.0.0"><NamedLayer><Name>test</Name><UserStyle><FeatureTypeStyle><Rule><PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName></Mark><Size>3</Size></Graphic></PointSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>';
 assert.equal((await alice.request.post(base+'/api/tastegeo/catalog/global-styles',{headers:{Origin:base},data:{name:'alice_private_style',payload:sld}})).status(),201);
 await ap.goto(base+'/admin/catalog/styles/edit?name=alice_private_style');const code=ap.getByRole('textbox',{name:'SLD 코드',exact:true});await code.waitFor();await ap.waitForFunction(()=>!document.querySelector('textarea[aria-label="SLD 코드"]')?.disabled);await code.fill(sld.replace('<Size>3</Size>','<Size>17</Size>'));await closeAll(ap);await rows(ap).filter({hasText:'SLD 스타일 · alice_private_style'}).waitFor();record('sld-last-tab-close-preserves-and-indexes-original-route');
 await rows(ap).filter({hasText:'SLD 스타일'}).getByRole('button',{name:'복원',exact:true}).click();await code.waitFor();assert((await code.inputValue()).includes('<Size>17</Size>'));await alice.request.post(base+'/api/auth/logout',{headers:{Origin:base}});await loginAt(ap,'catalog-bob');assert(!(await ap.locator('body').innerText()).includes('alice_private_style'));assert(!(await ap.locator('.tabs').count()));record('other-account-does-not-see-private-resource-tab-title');
 await alice.request.post(base+'/api/auth/logout',{headers:{Origin:base}});await loginAt(ap,'catalog-alice');await rows(ap).filter({hasText:'SLD 스타일'}).waitFor();assert((await ap.getByRole('tab').allTextContents()).join(' ').includes('alice_private_style'));record('returning-owner-retains-own-tab-list');
 for(const theme of ['light','dark']){await ap.evaluate(theme=>{document.documentElement.dataset.theme=theme;document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.style.colorScheme=theme;},theme);await ap.screenshot({path:join(root,'workspace-'+theme+'.png')});}await ap.setViewportSize({width:390,height:1000});assert(await ap.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await ap.screenshot({path:join(root,'workspace-mobile.png')});assert.deepEqual(errors,[]);record('light-dark-mobile-and-no-runtime-errors');
 writeFileSync(join(root,'results.json'),JSON.stringify({pass:true,cases:data,nativeSha256:sha(native),adminBuildId:readFileSync(join(build,'BUILD_ID'),'utf8').trim(),adminEntrySha256:sha(join(standalone,'server.js')),actualNativeAndAdmin:true,mockedResponses:false,productionTouched:false},null,2));console.log(JSON.stringify(data));
}catch(error){if(inspectedPage){await inspectedPage.screenshot({path:join(root,'failure.png')});writeFileSync(join(root,'failure-body.txt'),await inspectedPage.locator('body').innerText());}writeFileSync(join(root,'failure.json'),JSON.stringify({message:String(error)}));throw error;}finally{await browser?.close();for(const p of owned.reverse())await stop(p);}
