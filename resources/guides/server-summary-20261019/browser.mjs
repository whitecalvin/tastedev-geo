import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {cpSync,mkdirSync,readFileSync,writeFileSync,openSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createServer} from 'node:net';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
import {pbkdf2Sync,randomBytes,createHash} from 'node:crypto';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/server-summary-20261019',process.argv[2]==='resume'?'resume':'');
mkdirSync(root,{recursive:true});
const app=join(repo,'apps/admin'),dist='.runtime/server-summary-20261019',build=join(app,dist),standalone=join(build,'standalone');
const port=3316,base=`http://localhost:${port}`,domain='https://geo.tastedev.net';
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
 browser=await chromium.launch({headless:true});const page=await browser.newPage({viewport:{width:1440,height:1100},locale:'ko-KR'});
 await page.route('**/api/servers/test',route=>{const id=route.request().postDataJSON().id;return route.fulfill({json:{ok:true,message:'isolated probe',version:id==='default'?'fixture-default':'fixture-other',ms:id==='default'?4:8}});});
 await page.goto(base+'/login');await page.locator('[name=username]').fill('redirect-admin');await page.locator('[name=password]').fill(password);await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/dashboard');
 const api=page.context().request,headers={Origin:base};
 const added=await api.post(base+'/api/servers',{headers,data:{name:'Second fixture server',kind:'geoserver',baseUrl:'http://127.0.0.1:2/geoserver',authMode:'basic',username:'fixture-user',secret:privateValues[1],timeoutMs:1000}});assert.equal(added.status(),201);const addedText=await added.text();publicOnly(addedText);const otherId=JSON.parse(addedText).server.id;
 await page.reload();await page.locator(`[data-server="${otherId}"]`).waitFor();
 const server=id=>page.locator(`[data-server="${id}"][data-tree-row]`);
 const treeItem=id=>server(id).locator('xpath=ancestor::li[@role="treeitem"][1]');
 async function summary(id,method='click'){
  if(method==='click')await server(id).click();else{await server(id).focus();await server(id).press(method);}
  await page.waitForURL('**/admin/servers/view?id='+id);await page.locator(`[data-server-summary="${id}"]`).waitFor();await page.getByRole('heading',{name:'서버 연결 요약',exact:true}).waitFor();
  await page.waitForFunction(id=>document.querySelector(`[data-server="${id}"][data-tree-row]`)?.closest('li[role=treeitem]')?.getAttribute('aria-selected')==='true',id);
  publicOnly(await page.content());
 }
 await summary('default');assert.equal(await page.getByRole('link',{name:'연결 수정',exact:true}).count(),0);await page.getByText('기본 연결은 읽기 전용입니다.',{exact:false}).waitFor();
 assert.equal(await page.getByRole('heading',{name:'대시보드',exact:true}).count(),0);data.push({name:'root-opens-summary-with-readonly-guidance',pass:true});
 await page.reload();await page.locator('[data-server-summary="default"]').waitFor();assert.equal(await treeItem('default').getAttribute('aria-selected'),'true');data.push({name:'summary-refresh-keeps-root-selected',pass:true});
 const dashboard=page.locator('[data-node="default|dashboard"]');if(!await dashboard.count())await page.getByRole('button',{name:'이 PC 의 TASTEGEO 펼치기',exact:true}).click();
 await dashboard.click();await page.waitForURL('**/admin/dashboard');await page.waitForFunction(()=>document.querySelector('[data-node="default|dashboard"]')?.getAttribute('aria-current')==='page');assert.equal(await treeItem('default').getAttribute('aria-selected'),'false');assert.equal(await page.locator('[data-server-summary]').count(),0);data.push({name:'dashboard-child-is-separate-page-and-selection',pass:true});
 await summary('default','Enter');await summary(otherId);await page.getByText('Second fixture server',{exact:true}).last().waitFor();assert.equal(await page.getByText('fixture-user',{exact:true}).count(),1);assert.equal(await page.getByRole('link',{name:'연결 수정',exact:true}).count(),1);assert.equal(await treeItem('default').getAttribute('aria-selected'),'false');data.push({name:'two-servers-show-correct-summary-and-editability',pass:true});
 const list=await api.get(base+'/api/servers');const listText=await list.text();publicOnly(listText);assert.equal(JSON.parse(listText).activeId,otherId);
 const html=await api.get(base+'/admin/servers/view?id='+otherId);publicOnly(await html.text());data.push({name:'public-api-dom-and-rsc-html-exclude-private-values',pass:true});
 const before=digest(join(root,'state/servers.json'));
 for(const method of ['put','delete']){const response=await api[method](base+'/api/servers/default',{headers,...(method==='put'?{data:{name:'MUST-NOT-WRITE',kind:'tastegeo',baseUrl:'http://127.0.0.1:3',authMode:'none'}}:{})});assert.equal(response.status(),403);assert.equal((await response.json()).code,'BUILTIN_READ_ONLY');}
 assert.equal(digest(join(root,'state/servers.json')),before);data.push({name:'builtin-put-delete-forbidden-and-file-unchanged',pass:true});
 await page.goto(base+'/admin/servers?action=edit&id=default');await page.getByRole('heading',{name:'연결 관리',exact:true}).waitFor();await page.waitForTimeout(150);assert.equal(await page.getByRole('dialog').count(),0);assert.equal(await page.getByRole('button',{name:'이 PC 의 TASTEGEO 수정',exact:true}).isDisabled(),true);assert.equal(await page.getByRole('button',{name:'이 PC 의 TASTEGEO 되돌리기',exact:true}).isDisabled(),true);data.push({name:'manager-and-forged-edit-query-enforce-readonly',pass:true});
 await summary('default');await server('default').focus();await server('default').press('F2');assert.equal(new URL(page.url()).pathname,'/admin/servers/view');assert.equal(await page.getByRole('dialog').count(),0);data.push({name:'builtin-f2-cannot-open-editor',pass:true});
 await summary(otherId);await page.getByRole('link',{name:'연결 수정',exact:true}).click();await page.getByRole('dialog').waitFor();const inputs=page.locator('input[type=password]');assert.equal(await inputs.count(),1);assert.equal(await inputs.inputValue(),'');data.push({name:'custom-editor-opens-with-blank-secret',pass:true});await page.getByRole('dialog').getByRole('button',{name:'취소',exact:true}).click();
 await summary('default');
 const viewer=await browser.newContext(),viewPage=await viewer.newPage();await viewPage.goto(base+'/login');await viewPage.locator('[name=username]').fill('summary-viewer');await viewPage.locator('[name=password]').fill(password);await viewPage.locator('button[type=submit]').click();await viewPage.waitForURL('**/admin/**');await viewPage.goto(base+'/admin/servers/view?id='+otherId);await viewPage.locator(`[data-server-summary="${otherId}"]`).waitFor();assert.equal(await viewPage.getByRole('link',{name:'연결 수정',exact:true}).count(),0);publicOnly(await viewPage.content());const denied=await viewer.request.put(base+'/api/servers/'+otherId,{headers,data:{name:'DENIED',kind:'geoserver',baseUrl:'http://127.0.0.1:2',authMode:'none'}});assert.equal(denied.status(),403);await viewer.close();data.push({name:'viewer-read-summary-but-cannot-edit-or-write',pass:true});
 for(const theme of ['light','dark']){await page.emulateMedia({colorScheme:theme});await page.evaluate(theme=>{document.documentElement.dataset.theme=theme;document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.style.colorScheme=theme;},theme);await page.screenshot({path:join(root,'summary-'+theme+'.png')});}
 await page.setViewportSize({width:390,height:1000});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'summary-mobile.png')});data.push({name:'light-dark-mobile-no-overflow',pass:true});
 writeFileSync(join(root,'browser-results.json'),JSON.stringify({pass:true,buildId:readFileSync(join(build,'BUILD_ID'),'utf8').trim(),cases:data,probe:'browser status fixture; real Admin routes and cookie selection; no Native/DB mutation',productionTouched:false},null,2));console.log(JSON.stringify(data));
}finally{await browser?.close();child.kill();if(child.exitCode===null)await new Promise(ok=>{const timer=setTimeout(ok,5000);child.once('exit',()=>{clearTimeout(timer);ok();});});if(child.exitCode===null)child.kill('SIGKILL');}
