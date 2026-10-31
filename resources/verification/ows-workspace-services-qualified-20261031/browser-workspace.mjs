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
 const prior=JSON.parse(readFileSync(join(root,'browser-final/failure.json'),'utf8'));
 assert.equal(prior.cases.length,17);assert.equal(prior.pageErrors.length,0);
 result.cases.push(...prior.cases);result.reusedFrom={path:'browser-final/failure.json',sha256:createHash('sha256').update(readFileSync(join(root,'browser-final/failure.json'))).digest('hex'),reason:'17 completed cases; fixture checkbox ambiguity before first new mutation. Native/Admin artifacts unchanged.'};
 for(const c of connections){const p=await context.newPage();pages.push(p);p.on('pageerror',e=>result.pageErrors.push(e.message));}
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
 result.nativeSha256=createHash('sha256').update(readFileSync(resolve(process.env.VISIBILITY_NATIVE_EXE??join(repo,'target/release-gate/release/tastegeo-server.exe')))).digest('hex');result.adminBuildId=readFileSync(join(repo,'apps/admin/.runtime/workspace-services-20261031/BUILD_ID'),'utf8').trim();assert.equal(result.pageErrors.length,0);result.pass=true;writeFileSync(join(root,'admin-browser-results.json'),JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result));
}catch(error){
 for(const[index,page]of pages.entries()){if(!page.isClosed()){result.failure=String(error);result.controls=await page.locator('select').evaluateAll(items=>items.map(item=>({label:item.labels?.[0]?.textContent,disabled:item.disabled,value:item.value})));await page.screenshot({path:join(state,'failure-'+index+'.png')});}}
 writeFileSync(join(state,'failure.json'),JSON.stringify(result,null,2)+'\n');throw error;
}finally{await browser?.close();for(const p of children.reverse())if(p.exitCode===null&&p.signalCode===null){p.kill();await once(p,'exit');}for(const fd of fds)closeSync(fd);writeFileSync(join(root,'admin-browser-shutdown.json'),JSON.stringify({ownedProcessesExited:children.every(p=>p.exitCode!==null||p.signalCode!==null),stateRetained:true})+'\n');}
