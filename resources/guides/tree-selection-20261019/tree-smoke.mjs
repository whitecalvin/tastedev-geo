import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {cpSync,mkdirSync,readFileSync,writeFileSync,openSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createServer} from 'node:net';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
import {pbkdf2Sync,randomBytes,createHash} from 'node:crypto';
const baseline=process.argv[2]==='baseline';
const repo=resolve(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/tree-selection-20261019',baseline?'baseline':'final');
mkdirSync(root,{recursive:true});
const app=join(repo,'apps/admin'),dist=baseline?'.runtime/auth-public-origin-20261019':'.runtime/tree-selection-20261019',build=join(app,dist),standalone=join(build,'standalone');
const port=3314,base=`http://localhost:${port}`,domain='https://geo.tastedev.net';
await new Promise((ok,fail)=>{const s=createServer();s.once('error',fail);s.listen(port,'127.0.0.1',()=>s.close(ok));});
mkdirSync(join(root,'state'),{recursive:true});
cpSync(join(build,'static'),join(standalone,dist,'static'),{recursive:true});cpSync(join(app,'public'),join(standalone,'public'),{recursive:true});cpSync(join(standalone,'server.js'),join(standalone,'server.cjs'));
const password=randomBytes(24).toString('base64url'),salt=randomBytes(16),hash=['pbkdf2-sha256','100000',salt.toString('base64url'),pbkdf2Sync(password,salt,100000,32,'sha256').toString('base64url')].join(':');
const env={...process.env};for(const key of Object.keys(env))if(/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|KC_|NEXT_PUBLIC|NODE_OPTIONS)/i.test(key))delete env[key];
Object.assign(env,{NODE_ENV:'production',HOSTNAME:'127.0.0.1',PORT:String(port),NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_TRUST_PROXY:'true',TASTEGEO_ADMIN_USERNAME:'redirect-admin',TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:randomBytes(48).toString('base64url'),TASTEGEO_ADMIN_CREDENTIALS_FILE:join(root,'state/credentials'),TASTEGEO_ADMIN_USERS_FILE:join(root,'state/users.json'),TASTEGEO_ADMIN_SERVERS_FILE:join(root,'state/servers.json'),TASTEGEO_AUDIT_FILE:join(root,'state/audit.jsonl'),TASTEGEO_BASE_URL:'http://127.0.0.1:1',TASTEGEO_SERVER_NAME:'이 PC 의 TASTEGEO',TASTEGEO_AUTH_MODE:'none',TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0',TASTEGEO_OIDC_ISSUER:'',TASTEGEO_OIDC_CLIENT_ID:''});
const child=spawn(process.execPath,[join(standalone,'server.cjs')],{cwd:standalone,env,windowsHide:true,stdio:['ignore',openSync(join(root,'http-server.log'),'wx'),openSync(join(root,'http-server-error.log'),'wx')]});
let browser;
try{
 let ready=false;for(let n=0;n<120;n++){if(child.exitCode!==null)throw Error('Owned server exited');try{if((await fetch(base+'/login')).ok){ready=true;break;}}catch{}await new Promise(ok=>setTimeout(ok,250));}assert(ready);
 browser=await chromium.launch({headless:true});const page=await browser.newPage({viewport:{width:1440,height:1000},locale:'ko-KR'});
 await page.route('**/api/servers/test',route=>route.fulfill({json:{ok:true,message:'Isolated UI fixture online',version:'fixture',ms:1}}));
 await page.goto(base+'/login');await page.locator('[name=username]').fill('redirect-admin');await page.locator('[name=password]').fill(password);await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/dashboard');
 const server=page.locator('[data-server][data-tree-row]').first();await server.waitFor();
 const serverItem=server.locator('xpath=ancestor::li[@role="treeitem"][1]');
 const dashboard=page.locator('[data-node$="|dashboard"]');
 if(!await dashboard.count())await page.getByRole('button',{name:'이 PC 의 TASTEGEO 펼치기',exact:true}).click();
 await dashboard.waitFor();
 const data=[];
 async function chooseDashboard(method='click'){
  await server.click();await page.waitForFunction(()=>document.querySelector('[data-server][data-tree-row]')?.closest('li[role=treeitem]')?.getAttribute('aria-selected')==='true');
  const before=page.url();if(method==='click')await dashboard.click();else{await dashboard.focus();await dashboard.press(method);}
  if(baseline){await page.waitForTimeout(300);const stuck=await serverItem.getAttribute('aria-selected')==='true'&&await dashboard.getAttribute('aria-current')!=='page';assert(stuck,'baseline must reproduce the reported bug');data.push({name:'same-url-root-stays-selected',reproduced:true,urlUnchanged:before===page.url()});return;}
  await page.waitForFunction(()=>document.querySelector('[data-node$="|dashboard"]')?.getAttribute('aria-current')==='page');
  assert.equal(await serverItem.getAttribute('aria-selected'),'false');assert.equal(await dashboard.locator('xpath=ancestor::li[@role="treeitem"][1]').getAttribute('aria-selected'),'true');assert.equal(page.url(),before);data.push({name:'same-url-dashboard-'+method,pass:true,rootSelected:false,dashboardSelected:true});
 }
 await chooseDashboard();
 if(!baseline){
  await chooseDashboard('Enter');await chooseDashboard('Space');
  await server.click();await page.getByRole('button',{name:'트리에서 찾기',exact:true}).click();await page.getByRole('combobox',{name:'트리에서 찾기'}).fill('대시보드');await page.getByRole('option').first().click();await page.waitForFunction(()=>document.querySelector('[data-node$="|dashboard"]')?.getAttribute('aria-current')==='page');assert.equal(await serverItem.getAttribute('aria-selected'),'false');data.push({name:'same-url-dashboard-search',pass:true});
  for(const theme of ['light','dark']){await page.emulateMedia({colorScheme:theme});await page.evaluate(theme=>{document.documentElement.dataset.theme=theme;document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.style.colorScheme=theme;},theme);await chooseDashboard();await page.locator('ul[role=tree]').screenshot({path:join(root,'tree-'+theme+'.png')});}
 }
 else await page.locator('ul[role=tree]').screenshot({path:join(root,'tree-before.png')});
 writeFileSync(join(root,'browser-results.json'),JSON.stringify({pass:true,baseline,buildId:readFileSync(join(build,'BUILD_ID'),'utf8').trim(),cases:data,nativeFixture:'browser tree status probe only; real Native/DB not required',productionTouched:false},null,2));console.log(JSON.stringify(data));
}finally{await browser?.close();child.kill();if(child.exitCode===null)await new Promise(ok=>{const timer=setTimeout(ok,5000);child.once('exit',()=>{clearTimeout(timer);ok();});});if(child.exitCode===null)child.kill('SIGKILL');}
