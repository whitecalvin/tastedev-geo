import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {cpSync,mkdirSync,readFileSync,writeFileSync,openSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createServer} from 'node:net';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
import {pbkdf2Sync,randomBytes,createHash} from 'node:crypto';
const repo=resolve(import.meta.dirname,'../../..'),root=join(import.meta.dirname,'final');
mkdirSync(root,{recursive:true});
const app=join(repo,'apps/admin'),dist='.runtime/server-selection-20261020',build=join(app,dist),standalone=join(build,'standalone');
const port=3318,base=`http://localhost:${port}`,domain='https://geo.tastedev.net';
await new Promise((ok,fail)=>{const s=createServer();s.once('error',fail);s.listen(port,'127.0.0.1',()=>s.close(ok));});
mkdirSync(join(root,'state'),{recursive:true});
cpSync(join(build,'static'),join(standalone,dist,'static'),{recursive:true});cpSync(join(app,'public'),join(standalone,'public'),{recursive:true});cpSync(join(standalone,'server.js'),join(standalone,'server.cjs'));
const password=randomBytes(24).toString('base64url'),salt=randomBytes(16),hash=['pbkdf2-sha256','100000',salt.toString('base64url'),pbkdf2Sync(password,salt,100000,32,'sha256').toString('base64url')].join(':');
const env={...process.env};for(const key of Object.keys(env))if(/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|KC_|NEXT_PUBLIC|NODE_OPTIONS)/i.test(key))delete env[key];
Object.assign(env,{NODE_ENV:'production',HOSTNAME:'127.0.0.1',PORT:String(port),NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_TRUST_PROXY:'true',TASTEGEO_ADMIN_USERNAME:'redirect-admin',TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:randomBytes(48).toString('base64url'),TASTEGEO_ADMIN_CREDENTIALS_FILE:join(root,'state/credentials'),TASTEGEO_ADMIN_USERS_FILE:join(root,'state/users.json'),TASTEGEO_ADMIN_SERVERS_FILE:join(root,'state/servers.json'),TASTEGEO_AUDIT_FILE:join(root,'state/audit.jsonl'),TASTEGEO_BASE_URL:'http://127.0.0.1:1',TASTEGEO_SERVER_NAME:'이 PC 의 TASTEGEO',TASTEGEO_AUTH_MODE:'bearer',TASTEGEO_BEARER_TOKEN:'summary-builtin-private-token-only',TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0',TASTEGEO_OIDC_ISSUER:'',TASTEGEO_OIDC_CLIENT_ID:''});
const stamp=new Date().toISOString();writeFileSync(join(root,'state/users.json'),JSON.stringify({users:[{id:'summary-viewer',username:'summary-viewer',displayName:'Readonly fixture',role:'viewer',passwordHash:hash,disabled:false,createdAt:stamp,updatedAt:stamp}]}),{flag:'wx'});
const child=spawn(process.execPath,[join(standalone,'server.cjs')],{cwd:standalone,env,windowsHide:true,stdio:['ignore',openSync(join(root,'http-server.log'),'wx'),openSync(join(root,'http-server-error.log'),'wx')]});
let browser;
const privateValues=['summary-builtin-private-token-only','summary-second-private-token-only'];
const data=[];
const append=data.push.bind(data);data.push=(...items)=>{const n=append(...items);writeFileSync(join(root,'browser-progress.json'),JSON.stringify({cases:data},null,2));return n;};
const digest=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
function publicOnly(text){for(const value of privateValues)assert.equal(text.includes(value),false,'Private connection canary must not be serialized');}
try{
 let ready=false;for(let n=0;n<120;n++){if(child.exitCode!==null)throw Error('Owned server exited');try{if((await fetch(base+'/login')).ok){ready=true;break;}}catch{}await new Promise(ok=>setTimeout(ok,250));}assert(ready);
 const anonymous=await fetch(base+'/admin/servers/view?id=default',{redirect:'manual'});assert.equal(anonymous.status,307);publicOnly(await anonymous.text());data.push({name:'anonymous-summary-requires-login',status:307});
 browser=await chromium.launch({headless:true});const context=await browser.newContext({viewport:{width:1440,height:1100},locale:'ko-KR'});const page=await context.newPage();
 await page.route('**/api/servers/test',route=>{const id=route.request().postDataJSON().id;return route.fulfill({json:{ok:true,message:'isolated probe',version:id==='default'?'fixture-default':'fixture-other',ms:id==='default'?4:8}});});
 await page.goto(base+'/login');await page.locator('[name=username]').fill('redirect-admin');await page.locator('[name=password]').fill(password);await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/dashboard');
 const api=page.context().request,headers={Origin:base};
 const added=await api.post(base+'/api/servers',{headers,data:{name:'Second fixture server',kind:'geoserver',baseUrl:'http://127.0.0.1:2/geoserver',authMode:'basic',username:'summary-user',secret:'summary-second-private-token-only',timeoutMs:5000}});assert.equal(added.status(),201);const otherId=(await added.json()).server.id;
 await api.post(base+'/api/servers/select',{headers,data:{id:'default'}});
 await page.goto(base+'/admin/servers/view?id=default');
 const server=id=>page.locator(`[data-server="${id}"][data-tree-row]`);
 const selected=id=>server(id).locator('xpath=ancestor::li[@role="treeitem"][1]');
 async function settled(id){await page.waitForURL('**/admin/servers/view?id='+id);await page.locator(`[data-server-summary="${id}"]`).waitFor({state:'visible'});await page.waitForFunction(()=>![...document.querySelectorAll('[role=status]')].some(n=>n.textContent==='연결을 바꾸는 중…'));assert.equal((await api.get(base+'/api/servers')).ok(),true);assert.equal((await (await api.get(base+'/api/servers')).json()).activeId,id);assert.equal(await selected(id).getAttribute('aria-selected'),'true');}
 await settled('default');data.push({name:'initial-summary-cookie-selection',pass:true});
 let release,started;const start=new Promise(ok=>started=ok),hold=new Promise(ok=>release=ok);const ids=[];let concurrent=0,maxConcurrent=0;
 const delayed=async route=>{concurrent++;maxConcurrent=Math.max(maxConcurrent,concurrent);const id=route.request().postDataJSON().id;ids.push(id);const response=await route.fetch();if(ids.length===1){started();await hold;}await route.fulfill({response});concurrent--;};
 await page.route('**/api/servers/select',delayed);
 await server(otherId).click();await start;assert.equal(await selected('default').getAttribute('aria-selected'),'true');assert.equal(await page.locator('[data-server-summary=default]').isVisible(),false);
 await server('default').click();await new Promise(ok=>setTimeout(ok,150));assert.deepEqual(ids,[otherId]);release();await settled('default');assert.deepEqual(ids,[otherId,'default']);assert.equal(maxConcurrent,1);await page.unroute('**/api/servers/select',delayed);data.push({name:'delayed-A-B-A-serial-cookie-last-choice-no-intermediate-selection',pass:true});
 const failure=route=>route.request().postDataJSON().id===otherId?route.fulfill({status:503,json:{message:'fixture unavailable'}}):route.continue();
 await page.route('**/api/servers/select',failure);await server(otherId).click();await page.getByRole('alert').filter({hasText:'연결을 바꾸지 못했습니다.'}).first().waitFor();await settled('default');await page.unroute('**/api/servers/select',failure);data.push({name:'failed-selection-preserves-page-and-root-cookie',pass:true});
 let lost=false;const lostResponse=async route=>{if(!lost&&route.request().postDataJSON().id===otherId){lost=true;await route.fetch();await route.abort('failed');}else await route.continue();};
 await page.route('**/api/servers/select',lostResponse);await server(otherId).click();await page.getByRole('alert').first().waitFor();await settled('default');await page.unroute('**/api/servers/select',lostResponse);data.push({name:'real-cookie-write-response-loss-restores-baseline',pass:true});
 await server(otherId).click();await settled(otherId);await page.reload();await settled(otherId);data.push({name:'successful-switch-reload',pass:true});
 const fresh=await page.context().newPage();await fresh.goto(base+'/admin/servers/view?id='+otherId);await fresh.locator(`[data-server-summary="${otherId}"]`).waitFor();assert.equal((await (await fresh.request.get(base+'/api/servers')).json()).activeId,otherId);await fresh.close();data.push({name:'new-tab-reads-confirmed-cookie',pass:true});
 await server('default').click();await settled('default');await page.goBack();writeFileSync(join(root,'history-debug.json'),JSON.stringify({url:page.url(),status:await page.locator('[role=status]').allTextContents()}));await page.locator(`[data-server-summary="${otherId}"]`).waitFor({state:'visible'});assert.equal((await (await api.get(base+'/api/servers')).json()).activeId,'default');await page.getByRole('button',{name:'이 연결 사용',exact:true}).click();await settled(otherId);data.push({name:'history-summary-keeps-explicit-target-activation',pass:true});
 // A previously selected summary tab must validate its target again, not silently fall back to the active connection.
 await server('default').click();await settled('default');
 const tabs=page.getByRole('tab');const otherTab=tabs.filter({hasText:'Second fixture server'});await otherTab.first().click();await settled(otherId);data.push({name:'workspace-tab-switches-cookie-before-page',pass:true});
 // Delete a target while its tree row is still cached. The real route returns 404.
 await server('default').click();await settled('default');assert.equal((await api.delete(base+'/api/servers/'+otherId,{headers})).status(),204);await server(otherId).click();await page.getByRole('alert').filter({hasText:'그 연결이 없습니다.'}).first().waitFor();await settled('default');data.push({name:'deleted-target-real-404-retains-baseline',pass:true});
 const denied=await api.post(base+'/api/servers/select',{headers:{Origin:'https://invalid.example'},data:{id:null}});assert.equal(denied.status(),403);const cleared=await api.post(base+'/api/servers/select',{headers,data:{id:null}});assert.equal(cleared.status(),200);assert.equal((await cleared.json()).activeId,null);assert.equal((await (await api.get(base+'/api/servers')).json()).activeId,null);await api.post(base+'/api/servers/select',{headers,data:{id:'default'}});data.push({name:'clear-selection-validates-origin-and-expires-cookie',pass:true});
 // Expired login denies both the selection and rollback. Existing data stays hidden.
 await page.context().clearCookies({name:'tastegeo_admin_session'});await server('default').click();await page.getByRole('alert').filter({hasText:'연결 상태를 확인하지 못했습니다.'}).waitFor();assert.equal(await page.locator('[data-server-summary=default]').isVisible(),false);data.push({name:'session-expiry-blocks-content-and-offers-login',pass:true});
 await page.goto(base+'/login');await page.locator('[name=username]').fill('redirect-admin');await page.locator('[name=password]').fill(password);await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/**');await page.goto(base+'/admin/servers/view?id=default');await settled('default');data.push({name:'relogin-recovers-confirmed-summary',pass:true});
 const viewer=await browser.newContext(),vp=await viewer.newPage();await vp.goto(base+'/login');await vp.locator('[name=username]').fill('summary-viewer');await vp.locator('[name=password]').fill(password);await vp.locator('button[type=submit]').click();await vp.waitForURL('**/admin/**');const choose=await viewer.request.post(base+'/api/servers/select',{headers,data:{id:'default'}});assert.equal(choose.status(),200);assert.equal((await viewer.request.post(base+'/api/servers/select',{headers,data:{id:null}})).status(),200);assert.equal((await viewer.request.post(base+'/api/servers',{headers,data:{}})).status(),403);await viewer.close();data.push({name:'viewer-can-select-clear-but-cannot-edit-connections',pass:true});
 for(const theme of ['light','dark']){await page.emulateMedia({colorScheme:theme});await page.evaluate(theme=>{document.documentElement.dataset.theme=theme;document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.style.colorScheme=theme;},theme);await page.screenshot({path:join(root,'selection-'+theme+'.png')});}
 await page.setViewportSize({width:390,height:1000});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'selection-mobile.png')});publicOnly(await page.content());data.push({name:'themes-mobile-and-private-canaries',pass:true});
 writeFileSync(join(root,'browser-results.json'),JSON.stringify({pass:true,buildId:readFileSync(join(build,'BUILD_ID'),'utf8').trim(),cases:data,scope:'real isolated Admin routes and cookies; status probe fixture; no Native/PostGIS/operations',productionTouched:false},null,2));console.log(JSON.stringify(data));
}catch(error){writeFileSync(join(root,'failure.json'),JSON.stringify({message:String(error)}));throw error;}finally{await browser?.close();child.kill();if(child.exitCode===null)await new Promise(ok=>{const timer=setTimeout(ok,5000);child.once('exit',()=>{clearTimeout(timer);ok();});});if(child.exitCode===null)child.kill('SIGKILL');}
