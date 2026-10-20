import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {cpSync,mkdirSync,readFileSync,writeFileSync,openSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {randomBytes,pbkdf2Sync,createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
const repo=resolve(import.meta.dirname,'../../..'),root=join(import.meta.dirname,process.argv[2]||'actual'),app=join(repo,'apps/admin'),dist='.runtime/tree-empty-indent-20261020',build=join(app,dist),standalone=join(build,'standalone');
const port=3324,base=`http://localhost:${port}`;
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
 const folder=(path,label)=>({path,label,kind:'folder',expandable:true});
 const tree={ '':[folder('workspaces','워크스페이스'),folder('namespaces','네임스페이스'),folder('styles','전역 스타일')],workspaces:[],namespaces:[],styles:[folder('styles/nested','하위 폴더'),{path:'styles/sample',label:'자식 기준',kind:'style',expandable:false}],'styles/nested':[]};
 await page.route('**/api/servers/*/tree?*',route=>{const path=new URL(route.request().url()).searchParams.get('path');return route.fulfill({json:{nodes:tree[path]??[]}});});
 await page.goto(base+'/login?returnTo=/admin/servers');await page.locator('[name=username]').fill('indent-admin');await page.locator('[name=password]').fill(password);await page.locator('button[type=submit]').click();await page.waitForURL('**/admin/servers');
 await page.getByRole('button',{name:'Isolated tree 펼치기',exact:true}).click();
 for(const label of ['워크스페이스','네임스페이스','전역 스타일','하위 폴더'])await page.getByRole('button',{name:label+' 펼치기',exact:true}).click();
 const empty=page.locator('p').filter({hasText:/^없음$/});await empty.nth(2).waitFor();assert.equal(await empty.count(),3);
 const childLabel=page.locator('[data-node="default|styles/sample"] span.truncate');const parentLabel=page.locator('[data-node="default|namespaces"] span.truncate');
 const x=async locator=>(await locator.boundingBox()).x;
 const childX=await x(childLabel),parentX=await x(parentLabel),positions=await empty.evaluateAll(nodes=>nodes.map(n=>n.getBoundingClientRect().x+parseFloat(getComputedStyle(n).paddingLeft)));
 assert.equal(positions[0],childX);assert.equal(positions[1],childX);assert.equal(childX-parentX,14);assert.equal(positions[2]-childX,14);
 results.push({name:'workspace-and-namespace-empty-match-child-label',pass:true,childX,parentX,positions});
 results.push({name:'nested-empty-adds-one-tree-level',pass:true});
 for(const theme of ['light','dark']){await page.evaluate(theme=>{document.documentElement.dataset.theme=theme;document.documentElement.classList.toggle('dark',theme==='dark');document.documentElement.style.colorScheme=theme;},theme);await page.screenshot({path:join(root,'tree-'+theme+'.png')});}
 results.push({name:'light-dark-tree-render',pass:true});
 writeFileSync(join(root,'results.json'),JSON.stringify({pass:true,cases:results,buildId:readFileSync(join(build,'BUILD_ID'),'utf8').trim(),sourceSha256:createHash('sha256').update(readFileSync(join(app,'components/servers/server-explorer.tsx'))).digest('hex'),scope:'Actual isolated Admin production rendering/auth; tree/status fixtures, no backend mutations',productionTouched:false},null,2));console.log(JSON.stringify(results));
}finally{await browser?.close();if(child.exitCode===null&&child.signalCode===null){child.kill();await new Promise(ok=>{const t=setTimeout(ok,5000);child.once('exit',()=>{clearTimeout(t);ok();});});}if(child.exitCode===null&&child.signalCode===null)child.kill('SIGKILL');}
