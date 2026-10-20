import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {cpSync,mkdirSync,readFileSync,writeFileSync,openSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {randomBytes,pbkdf2Sync,createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
const repo=resolve(import.meta.dirname,'../../..'),root=join(import.meta.dirname,process.argv[2]||'actual'),app=join(repo,'apps/admin'),dist='.runtime/empty-workspace-final-20261020',build=join(app,dist),standalone=join(build,'standalone');
const port=3344,base=`http://localhost:${port}`;
await new Promise((ok,fail)=>{const s=createServer();s.once('error',fail);s.listen(port,'127.0.0.1',()=>s.close(ok));});
mkdirSync(join(root,'state'),{recursive:true});
cpSync(join(build,'static'),join(standalone,dist,'static'),{recursive:true});cpSync(join(app,'public'),join(standalone,'public'),{recursive:true});cpSync(join(standalone,'server.js'),join(standalone,'server.cjs'));
const password=randomBytes(24).toString('base64url'),salt=randomBytes(16),hash=['pbkdf2-sha256','100000',salt.toString('base64url'),pbkdf2Sync(password,salt,100000,32,'sha256').toString('base64url')].join(':');
const env={...process.env};for(const key of Object.keys(env))if(/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|KC_|NEXT_PUBLIC|NODE_OPTIONS)/i.test(key))delete env[key];
Object.assign(env,{NODE_ENV:'production',HOSTNAME:'127.0.0.1',PORT:String(port),NEXT_TELEMETRY_DISABLED:'1',TASTEGEO_ADMIN_USERNAME:'indent-admin',TASTEGEO_ADMIN_PASSWORD_HASH:hash,TASTEGEO_ADMIN_SESSION_SECRET:randomBytes(48).toString('base64url'),TASTEGEO_ADMIN_CREDENTIALS_FILE:join(root,'state/credentials'),TASTEGEO_ADMIN_USERS_FILE:join(root,'state/users.json'),TASTEGEO_ADMIN_SERVERS_FILE:join(root,'state/servers.json'),TASTEGEO_AUDIT_FILE:join(root,'state/audit.jsonl'),TASTEGEO_BASE_URL:'http://127.0.0.1:1',TASTEGEO_SERVER_NAME:'Isolated tree',TASTEGEO_AUTH_MODE:'none',TASTEGEO_ADMIN_ALERTS:'off',TASTEGEO_ANNOUNCEMENTS:'0',TASTEGEO_OIDC_ISSUER:''});
const child=spawn(process.execPath,[join(standalone,'server.cjs')],{cwd:standalone,env,windowsHide:true,stdio:['ignore',openSync(join(root,'server.log'),'wx'),openSync(join(root,'server-error.log'),'wx')]});
let browser;const results=[];
try {
 let ready=false;for(let i=0;i<100;i++){if(child.exitCode!==null)throw Error('server exited');try{if((await fetch(base+'/login')).ok){ready=true;break;}}catch{}await new Promise(ok=>setTimeout(ok,200));}assert(ready);
 browser=await chromium.launch({headless:true});const context=await browser.newContext({viewport:{width:1440,height:1000},locale:'ko-KR'});const page=await context.newPage();
 await page.route('**/api/servers/test',route=>route.fulfill({json:{ok:true,message:'isolated probe',version:'fixture',ms:1}}));

 await page.goto(base+'/login?returnTo=/admin/servers');await page.locator('[name=username]').fill('indent-admin');await page.locator('[name=password]').fill(password);await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/servers');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const stored=()=>page.evaluate(()=>JSON.parse(sessionStorage.getItem('tastegeo-admin.tabs')));
 const empty=async()=>{await page.waitForURL('**/admin/workspace');await page.getByRole('heading',{name:'열린 화면이 없습니다',exact:true}).waitFor();await page.waitForTimeout(500);assert.equal(await page.getByRole('tab').count(),0);assert.equal((await stored()).tabs.length,0);};
 await page.locator('.tabs [aria-label="연결 관리 닫기"]').click();await empty();
 results.push({name:'last-tab-close-stays-empty',pass:true});
 await page.reload();await empty();results.push({name:'empty-reload-does-not-register-tab',pass:true});
 await page.getByRole('link',{name:'연결 관리',exact:true}).click();await page.getByRole('tab',{name:/연결 관리/}).waitFor();
 await page.getByRole('button',{name:'Isolated tree 펼치기',exact:true}).click();
 await page.route('**/api/servers/*/tree?*',route=>route.fulfill({json:{nodes:[]}}));
 await page.locator('[data-server="default"]').click();await page.waitForURL('**/admin/servers/view?id=default');
 await page.getByRole('tab').nth(1).waitFor();assert.equal(await page.getByRole('tab').count(),2);
 await page.locator('.tabs .close').last().click();await page.waitForURL('**/admin/servers');
 results.push({name:'closing-active-retains-neighbour',pass:true});
 await page.getByRole('tab').first().click({button:'right'});await page.getByRole('menuitem',{name:'모두 닫기',exact:true}).click();await empty();
 results.push({name:'close-all-menu-stays-empty',pass:true});
 await page.getByRole('link',{name:'대시보드 열기',exact:true}).click();await page.waitForURL('**/admin/dashboard');await page.getByRole('tab',{name:/대시보드/}).waitFor();assert.equal(await page.getByRole('tab').count(),1);
 await page.locator('.tabs [aria-label="대시보드 닫기"]').click();await empty();results.push({name:'dashboard-opens-only-on-explicit-action',pass:true});
 for(const theme of ['light','dark']){await page.evaluate(theme=>{document.documentElement.dataset.theme=theme;document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.style.colorScheme=theme;},theme);await page.screenshot({path:join(root,'empty-'+theme+'.png')});}
 await page.setViewportSize({width:390,height:900});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await page.screenshot({path:join(root,'empty-mobile.png')});assert.deepEqual(errors,[]);
 results.push({name:'light-dark-mobile-no-runtime-errors',pass:true});
 writeFileSync(join(root,'results.json'),JSON.stringify({pass:true,cases:results,buildId:readFileSync(join(build,'BUILD_ID'),'utf8').trim(),scope:'Actual isolated Admin production rendering and authentication; connection probe/tree fixtures, no Native or DB mutations',productionTouched:false},null,2));console.log(JSON.stringify(results));
}finally{await browser?.close();if(child.exitCode===null&&child.signalCode===null){child.kill();await new Promise(ok=>{const t=setTimeout(ok,5000);child.once('exit',()=>{clearTimeout(t);ok();});});}if(child.exitCode===null&&child.signalCode===null)child.kill('SIGKILL');}
