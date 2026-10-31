import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createServer} from 'node:net';
import {once} from 'node:events';
import {randomUUID,createHash} from 'node:crypto';
import {mkdirSync,cpSync,readFileSync,writeFileSync,copyFileSync,openSync,closeSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {chromium} from '../../../apps/admin/node_modules/playwright/index.mjs';
import {serverStore,connectionInputSchema} from '../../../apps/admin/lib/servers/connections.ts';
import {hashPassword} from '../../../apps/admin/lib/auth/crypto.ts';
import {addUser,writeUsers} from '../../../apps/admin/lib/auth/users.ts';
import {boundTabHref} from '../../../apps/admin/lib/servers/tab-binding.ts';
const root=import.meta.dirname,repo=resolve(root,'../../..'),state=join(root,process.argv[2]??'admin-final');mkdirSync(state,{recursive:true});
const children=[],fds=[],clean=Object.fromEntries(Object.entries(process.env).filter(([k])=>!/^(TASTEGEO|GEOSERVER|POSTGIS|PG|NEXT_|PORT$|HOSTNAME$)/.test(k)));
const result={cases:[],pageErrors:[],pass:false,modeRequests:[]};let browser;const pages=[];
async function freePort(){const s=createServer();s.listen(0,'127.0.0.1');await once(s,'listening');const port=s.address().port;await new Promise(r=>s.close(r));return port;}
function start(label,exe,args,env,cwd=repo){const fd=openSync(join(state,label+'.log'),'a');fds.push(fd);const p=spawn(exe,args,{cwd,windowsHide:true,stdio:['ignore',fd,fd],env:{...clean,...env}});children.push(p);return p;}
async function ready(url,process,headers={}){for(let i=0;i<200;i++){if(process.exitCode!==null)throw Error('Owned child exited');try{if((await fetch(url,{headers})).ok)return;}catch{}await new Promise(r=>setTimeout(r,100));}throw Error('Owned readiness timeout');}
try{
 const data=join(state,'data');cpSync(join(repo,'packaging/sample-data'),data,{recursive:true,force:false,errorOnExist:true});const token=randomUUID()+randomUUID(),nativePort=await freePort(),native=`http://127.0.0.1:${nativePort}`;
 const nativeChild=start('native',resolve(process.env.VISIBILITY_NATIVE_EXE??join(repo,'target/release-gate/release/tastegeo-server.exe')),[],{GEOSERVER_DATA_DIR:data,GEOSERVER_RS_STATE_PATH:join(state,'native.json'),GEOSERVER_RS_LISTEN_ADDRESS:`127.0.0.1:${nativePort}`,GEOSERVER_RS_ADMIN_BEARER_TOKEN:token,GEOSERVER_RS_BEARER_TOKEN:randomUUID()+randomUUID(),GEOSERVER_RS_WATCH_DATA_DIR:'false'});await ready(native+'/health/ready',nativeChild);
 const referencePort=await freePort(),reference=process.env.CONFIG_REFERENCE_URL??`http://127.0.0.1:${referencePort}`,referenceToken=randomUUID()+randomUUID();
 const referenceData=join(state,'reference-data');cpSync(join(repo,'packaging/sample-data'),referenceData,{recursive:true,force:false,errorOnExist:true});
 if(!process.env.CONFIG_REFERENCE_URL){const referenceChild=start('native-second',resolve(process.env.VISIBILITY_NATIVE_EXE),[],{GEOSERVER_DATA_DIR:referenceData,GEOSERVER_RS_STATE_PATH:join(state,'native-second.json'),GEOSERVER_RS_LISTEN_ADDRESS:`127.0.0.1:${referencePort}`,GEOSERVER_RS_ADMIN_BEARER_TOKEN:referenceToken,GEOSERVER_RS_BEARER_TOKEN:randomUUID()+randomUUID(),GEOSERVER_RS_WATCH_DATA_DIR:'false'});await ready(reference+'/health/ready',referenceChild);}

 const username='visibility_admin',password='fixture-'+randomUUID(),sessionSecret=randomUUID()+randomUUID(),hash=await hashPassword(password),file=join(state,'servers.json');const store=serverStore({path:file,sessionSecret});
 writeFileSync(join(state,'fixture-secrets.json'),JSON.stringify({username,password,sessionSecret,token}),{mode:0o600,flag:'wx'});
 const connections=[store.add(connectionInputSchema.parse({name:'Isolated TASTEGEO visibility',kind:'tastegeo',baseUrl:native,authMode:'bearer',secret:token})),store.add(connectionInputSchema.parse({name:'Isolated GeoServer 3.x',kind:process.env.CONFIG_REFERENCE_URL?'geoserver':'tastegeo',baseUrl:reference,authMode:process.env.CONFIG_REFERENCE_URL?'basic':'bearer',username:process.env.CONFIG_REFERENCE_URL?'admin':'',secret:process.env.CONFIG_REFERENCE_URL?'geoserver':referenceToken}))];
 let users=[];for(const role of ['viewer','editor'])users=addUser(users,{username:'visibility_'+role,displayName:role,role,passwordHash:hash},username);writeUsers(join(state,'users.json'),users);
 const dist=join(repo,'apps/admin/.runtime/workspace-services-20261031/standalone');assert.deepEqual(readFileSync(join(dist,'server.js')),readFileSync(join(dist,'server.cjs')));const adminPort=await freePort(),base=`http://127.0.0.1:${adminPort}`;
 const adminChild=start('admin',process.execPath,[join(dist,'server.cjs')],{__NEXT_PROCESSED_ENV:'true',NODE_ENV:'production',PORT:String(adminPort),HOSTNAME:'127.0.0.1',TASTEGEO_ADMIN_USERNAME:username,TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:sessionSecret,TASTEGEO_ADMIN_CREDENTIALS_FILE:join(state,'credentials'),TASTEGEO_ADMIN_USERS_FILE:join(state,'users.json'),TASTEGEO_ADMIN_SERVERS_FILE:file,TASTEGEO_ADMIN_AUDIT_FILE:join(state,'audit.jsonl'),TASTEGEO_BASE_URL:native,TASTEGEO_AUTH_MODE:'bearer',TASTEGEO_BEARER_TOKEN:token,TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0',NEXT_TELEMETRY_DISABLED:'1'},dist);await ready(base+'/api/health',adminChild);
 browser=await chromium.launch({headless:true});const context=await browser.newContext({locale:'ko-KR',viewport:{width:1360,height:900}});
 async function login(ctx,name){const r=await ctx.request.post(base+'/api/auth/login',{headers:{origin:base},form:{username:name,password,returnTo:'/admin/system/security'},maxRedirects:0});assert.ok(r.headers()['set-cookie']);}
 await login(context,username);
 async function headers(c,ctx=context){return {origin:base,cookie:(await ctx.cookies()).map(c=>c.name+'='+c.value).join('; '),'x-tastegeo-connection':c.id,'x-tastegeo-connection-version':c.targetVersion};}
 async function mode(c,ctx=context){const r=await ctx.request.get(base+'/api/tastegeo/security/catalog-mode',{headers:await headers(c,ctx)});if(r.status()!==200){const error=await r.json().catch(()=>null);writeFileSync(join(root,'admin-mode-probe.json'),JSON.stringify({kind:c.kind,status:r.status(),code:error?.code,cookies:(await ctx.cookies()).map(({name,secure,domain,path})=>({name,secure,domain,path}))},null,2));}assert.equal(r.status(),200);return (await r.json()).mode;}
  for(const c of connections){const page=await context.newPage();pages.push(page);page.on('pageerror',e=>result.pageErrors.push(e.message));page.on('response',async response=>{if(response.url().includes('/api/tastegeo/security/catalog-mode')){const body=await response.json().catch(()=>null);result.modeRequests.push({status:response.status(),mode:body?.mode,code:body?.code});}});await page.goto(base+boundTabHref('/admin/system/security',c.id,c.targetVersion));const select=page.getByLabel('카탈로그 공개 모드',{exact:true}).filter({visible:true});await select.waitFor();await assert.doesNotReject(()=>select.waitFor({state:'visible'}));await page.waitForFunction(()=>[...document.querySelectorAll('select')].some(s=>s.labels?.[0]?.textContent==='카탈로그 공개 모드'&&!s.disabled));assert.equal(await select.inputValue(),await mode(c));}
 result.cases.push('two-real-connections-read-current-mode');
 const referenceTarget=(await mode(connections[1]))==='HIDE'?'CHALLENGE':'HIDE';
 for(const[index,value]of [[0,'MIXED'],[1,referenceTarget]]){const page=pages[index],select=page.getByLabel('카탈로그 공개 모드',{exact:true}).filter({visible:true});await select.selectOption(value);const save=page.waitForResponse(r=>r.url().endsWith('/api/tastegeo/security/catalog-mode')&&r.request().method()==='PUT');await select.locator('..').getByRole('button',{name:'저장',exact:true}).click();assert.equal((await save).status(),200);await page.waitForFunction(({id,value})=>{const select=document.getElementById(id);return select&&!select.disabled&&select.value===value;},{id:await select.getAttribute('id'),value});assert.equal(await mode(connections[index]),value);}
 assert.equal(await mode(connections[0]),'MIXED');assert.equal(await mode(connections[1]),referenceTarget);result.cases.push('two-product-targets-ui-save-readback-isolated');
 for(const theme of ['light','dark']){await pages[0].evaluate(theme=>{document.documentElement.setAttribute('data-theme',theme);},theme);await pages[0].screenshot({path:join(state,'mode-'+theme+'.png')});}result.cases.push('light-dark-control-screenshots');
 // Delay an old connection's GET then navigate this page to the other bound connection.
 const page=pages[0];let release;const held=new Promise(r=>release=r);let seen;const intercepted=new Promise(r=>seen=r);
 await page.route('**/api/tastegeo/security/catalog-mode',async route=>{if(route.request().method()==='GET'&&route.request().headers()['x-tastegeo-connection']===connections[0].id){const response=await route.fetch();seen();await held;try{await route.fulfill({response});}catch{}}else await route.continue();});
 const select=page.getByLabel('카탈로그 공개 모드',{exact:true}).filter({visible:true});await select.locator('..').getByRole('button',{name:'새로고침',exact:true}).click();await intercepted;await page.goto(base+boundTabHref('/admin/system/security',connections[1].id,connections[1].targetVersion));release();await page.waitForFunction(expected=>[...document.querySelectorAll('select')].some(s=>s.labels?.[0]?.textContent==='카탈로그 공개 모드'&&!s.disabled&&s.value===expected),referenceTarget);assert.equal(await page.getByLabel('카탈로그 공개 모드',{exact:true}).filter({visible:true}).inputValue(),referenceTarget);result.cases.push('delayed-former-connection-response-not-mixed');
 for(const role of ['viewer','editor']){const other=await browser.newContext();await login(other,'visibility_'+role);for(const method of ['GET','PUT']){const r=await other.request.fetch(base+'/api/tastegeo/security/catalog-mode',{method,headers:await headers(connections[0],other),...(method==='PUT'?{data:{mode:'HIDE'}}:{})});assert.equal(r.status(),403);}for(const path of ['/api/tastegeo/system/security','/api/tastegeo/system/roles','/api/tastegeo/system/%73ecurity','/api/tastegeo/system/%72oles']){const r=await other.request.get(base+path,{headers:await headers(connections[0],other)});assert.equal(r.status(),403);}await other.close();}result.cases.push('viewer-and-editor-read-write-denied');
 assert.equal((await context.request.put(base+'/api/tastegeo/security/catalog-mode',{headers:await headers(connections[0]),data:{mode:'WRONG'}})).status(),400);result.cases.push('invalid-mode-400-no-change');
 await context.addCookies([{name:'tastegeo_admin_server',value:connections[1].id,url:base,httpOnly:true,sameSite:'Strict'}]);
 const sample=await context.request.get(base+'/api/help/rest-test?sample=catalog-mode',{headers:{...(await headers(connections[0])),'x-tastegeo-server-id':connections[0].id}});assert.equal(sample.status(),200);const sampleBody=await sample.json();assert.equal(sampleBody.upstreamStatus,200);assert.equal(JSON.parse(sampleBody.text).mode,'MIXED');assert.equal(sampleBody.truncated,false);result.cases.push('admin-help-readonly-catalog-mode-sample');
 const wrong=await context.request.get(base+'/api/help/rest-test?sample=catalog-mode',{headers:{...(await headers(connections[0])),'x-tastegeo-server-id':connections[1].id}});assert.equal(wrong.status(),409);result.cases.push('sample-mismatched-target-409');
 const old=await context.request.get(base+'/api/help/rest-test?sample=catalog-mode',{headers:{...(await headers(connections[0])),'x-tastegeo-server-id':connections[0].id,'x-tastegeo-connection-version':'stale'}});assert.equal(old.status(),200);const oldBody=await old.json();assert.equal(oldBody.upstreamStatus,409);assert.equal(JSON.parse(oldBody.text).code,'CONNECTION_VERSION_CHANGED');result.cases.push('sample-stale-target-version-409');

 assert.equal((await context.request.put(base+'/api/tastegeo/security/catalog-mode',{headers:{...(await headers(connections[0])),'x-tastegeo-connection-version':'stale'},data:{mode:'HIDE'}})).status(),409);result.cases.push('stale-target-version-409-no-change');

 // Exercise the existing JSON settings editor against both actual products.
 for (const [index,c] of connections.entries()) {
  const p=pages[index];await p.goto(base+boundTabHref('/admin/services/wms',c.id,c.targetVersion));
  await p.getByRole('button',{name:'수정',exact:true}).filter({visible:true}).waitFor();
  async function saveVersions(versions) {
   const response=await context.request.get(base+'/api/tastegeo/services/wms',{headers:await headers(c)});assert.equal(response.status(),200);const payload=await response.json();payload.wms.disabledVersions={'org.geotools.util.Version':versions.map(version=>({version}))};
   await p.getByRole('button',{name:'수정',exact:true}).filter({visible:true}).click();
   await p.getByLabel('WMS 설정 JSON',{exact:true}).filter({visible:true}).fill(JSON.stringify(payload,null,2));
   const saved=p.waitForResponse(r=>r.url().endsWith('/api/tastegeo/services/wms')&&r.request().method()==='PUT');
   await p.getByRole('button',{name:'설정 저장',exact:true}).filter({visible:true}).click();assert.equal((await saved).status(),200);
  }
  await saveVersions(['1.3.0']);await p.getByText('1.1.1',{exact:true}).filter({visible:true}).waitFor();
  assert.equal(await p.getByText('1.3.0 · XML',{exact:true}).filter({visible:true}).count(),0);result.cases.push(c.kind+'-settings-save-negotiates-and-displays111');
  await saveVersions(['1.1.1','1.3.0']);await p.getByText('Capabilities 를 가져오지 못했습니다. 설정 조회는 쓸 수 있습니다.',{exact:true}).filter({visible:true}).waitFor();
  assert.equal(await p.getByText('1.1.1',{exact:true}).filter({visible:true}).count(),0);result.cases.push(c.kind+'-all-disabled-keeps-settings-and-warns');
  if(index===0){const dash=await context.newPage();pages.push(dash);dash.on('pageerror',e=>result.pageErrors.push(e.message));await dash.goto(base+boundTabHref('/admin/dashboard',c.id,c.targetVersion));const row=dash.getByRole('row').filter({has:dash.getByRole('cell',{name:'WMS',exact:true})});await row.waitFor();assert.ok((await row.innerText()).includes('사용 불가'));await dash.screenshot({path:join(state,'dashboard-disabled.png')});result.cases.push('dashboard-error200-is-not-healthy');await dash.close();}
  await saveVersions([]);await p.getByText('1.3.0',{exact:true}).filter({visible:true}).waitFor();result.cases.push(c.kind+'-clear-policy-restores-preview');
  await p.screenshot({path:join(state,'service-'+index+'-enabled.png')});
 }
 result.actualGeoServer=Boolean(process.env.CONFIG_REFERENCE_URL);

 // Execute workspace setting samples through the real Admin help controls on both products.
 for (const [index,c] of connections.entries()) {
  const p=pages[index];await p.goto(base+boundTabHref('/admin/help/rest-api',c.id,c.targetVersion));
  const select=p.getByLabel('실행 샘플',{exact:true}).filter({visible:true});await select.waitFor();
  for(const [operation,status] of [['disable',200],['read',200],['inherit',200],['read',404]]) {
   await select.selectOption('workspace-service-wms-'+operation);
   await p.getByLabel('워크스페이스',{exact:true}).filter({visible:true}).fill('sf');
   if(operation!=='read') await p.getByRole('checkbox',{name:/이 연결에 실제 생성/}).filter({visible:true}).check();
   const done=p.waitForResponse(r=>r.url().includes('/api/help/rest-test')&&r.request().method()===(operation==='read'?'GET':'POST'));
   await p.getByRole('button',{name:'샘플 실행',exact:true}).filter({visible:true}).click();
   const response=await done;assert.equal(response.status(),200);assert.equal((await response.json()).upstreamStatus,status);
   await p.getByRole('button',{name:'샘플 실행',exact:true}).filter({visible:true}).waitFor({state:'visible'});
   result.cases.push(c.kind+'-workspace-help-'+operation+'-'+status);
  }
  await p.screenshot({path:join(state,'workspace-help-'+index+'.png')});
 }
 await context.clearCookies();assert.equal((await context.request.get(base+'/api/tastegeo/security/catalog-mode',{headers:await headers(connections[0])})).status(),401);result.cases.push('expired-session-mode-access-401');
 result.nativeSha256=createHash('sha256').update(readFileSync(resolve(process.env.VISIBILITY_NATIVE_EXE??join(repo,'target/release-gate/release/tastegeo-server.exe')))).digest('hex');result.adminBuildId=readFileSync(join(repo,'apps/admin/.runtime/workspace-services-20261031/BUILD_ID'),'utf8').trim();assert.equal(result.pageErrors.length,0);result.pass=true;writeFileSync(join(root,'admin-browser-final-results.json'),JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result));
}catch(error){
 for(const[index,page]of pages.entries()){if(!page.isClosed()){result.failure=String(error);result.controls=await page.locator('select').evaluateAll(items=>items.map(item=>({label:item.labels?.[0]?.textContent,disabled:item.disabled,value:item.value})));await page.screenshot({path:join(state,'failure-'+index+'.png')});}}
 writeFileSync(join(state,'failure.json'),JSON.stringify(result,null,2)+'\n');throw error;
}finally{await browser?.close();for(const p of children.reverse())if(p.exitCode===null&&p.signalCode===null){p.kill();await once(p,'exit');}for(const fd of fds)closeSync(fd);writeFileSync(join(root,'admin-browser-final-shutdown.json'),JSON.stringify({ownedProcessesExited:children.every(p=>p.exitCode!==null||p.signalCode!==null),stateRetained:true})+'\n');}
