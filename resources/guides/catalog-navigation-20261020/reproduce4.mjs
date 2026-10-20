import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {cpSync,mkdirSync,readFileSync,writeFileSync,openSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createServer} from 'node:net';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
import {pbkdf2Sync,randomBytes,createHash} from 'node:crypto';
const repo=resolve(import.meta.dirname,'../../..'),root=join(import.meta.dirname,'reproduction4');
mkdirSync(root,{recursive:true});
const app=join(repo,'apps/admin'),dist='.runtime/server-selection-20261020',build=join(app,dist),standalone=join(build,'standalone');
const port=3320,base=`http://localhost:${port}`,domain='https://geo.tastedev.net';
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
 let calls=0;await page.route('**/api/tastegeo/catalog/namespaces*',async route=>{calls++;await route.fulfill({json:{namespaces:{namespace:[]}}});});await page.route('**/api/tastegeo/workspaces',route=>route.fulfill({json:[]}));
 await api.post(base+'/api/servers/select',{headers,data:{id:'default'}});
 await page.addInitScript(()=>sessionStorage.setItem('tastegeo-admin.tabs',JSON.stringify({active:'default|/admin/catalog/namespaces',tabs:[{key:'gone|/admin/servers',href:'/admin/servers',serverId:'gone',title:'연결 관리',hint:'legacy',section:'page',pinned:true,dirty:false}]})));
 await page.goto(base+'/admin/catalog/namespaces');await page.waitForTimeout(1200);const before=calls;
 writeFileSync(join(root,'before-click.json'),JSON.stringify({calls:before,url:page.url(),tabs:await page.getByRole('tab').allTextContents(),main:await page.locator('#main').innerText()}));await page.screenshot({path:join(root,'reproduction.png')});await page.getByRole('tab',{name:'연결 관리',exact:false}).first().click({timeout:3000});await page.waitForTimeout(700);
 const result={namespaceRequests:before,repeatedLoad:before>5,managementTabBlocked:!new URL(page.url()).pathname.endsWith('/admin/servers'),url:page.url()};writeFileSync(join(root,'reproduction.json'),JSON.stringify(result,null,2));console.log(JSON.stringify(result));assert(result.repeatedLoad);assert(result.managementTabBlocked);
}finally{await browser?.close();child.kill();if(child.exitCode===null)await new Promise(ok=>{const timer=setTimeout(ok,5000);child.once('exit',()=>{clearTimeout(timer);ok();});});if(child.exitCode===null)child.kill('SIGKILL');}
