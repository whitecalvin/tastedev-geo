import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync, openSync } from 'node:fs';
import { chromium } from '../../../apps/admin/node_modules/playwright-core/index.mjs';
const root=import.meta.dirname,base='http://localhost:3362',auth=JSON.parse(readFileSync(root+'/browser-auth.json','utf8'));
const cases=[], record=(name)=>{cases.push({name,passed:true});writeFileSync(root+'/browser-progress.json',JSON.stringify(cases,null,2)+'\n');console.log('PASS',name);};
const tunnel=spawn('ssh',['-N','-o','BatchMode=yes','-o','ExitOnForwardFailure=yes','-i','C:/Users/whitecalvin/.ssh/id_ed25519','-L','127.0.0.1:3362:127.0.0.1:13361','whitecalvin@192.168.0.102'],{windowsHide:true,stdio:['ignore','ignore',openSync(root+'/tunnel.log','a')]});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
function fixture(action){const p=spawnSync('ssh',['-o','BatchMode=yes','-i','C:/Users/whitecalvin/.ssh/id_ed25519','whitecalvin@192.168.0.102','docker','exec','tastegeo-service-diagnostics-20261021','/usr/local/bin/node24','/mnt/data/build/geo-service-diagnostics-20261021/fixture-control.mjs',action],{windowsHide:true,encoding:'utf8',timeout:30000});assert.equal(p.status,0,p.stderr);}
let browser;
try {
 for(let i=0;i<80;i++){assert.equal(tunnel.exitCode,null,'tunnel exited');try{if((await fetch(base+'/login')).ok)break;}catch{}await delay(200);if(i===79)throw Error('isolated Admin not ready');}
 browser=await chromium.launch({headless:true});
 const context=await browser.newContext({locale:'ko-KR',viewport:{width:1440,height:1080}}),page=await context.newPage();
 assert.equal((await context.request.get(base+'/api/system/diagnostics')).status(),401);record('unauthenticated diagnostics denied by real Admin');
 async function login(p,username){await p.goto(base+'/login');await p.locator('input[name="username"]').fill(username);await p.locator('input[name="password"]').fill(auth.password);await Promise.all([p.waitForURL('**/admin/**'),p.locator('button[type="submit"]').click()]);assert.equal((await p.request.post(base+'/api/servers/select',{headers:{origin:base},data:{id:'default'}})).status(),200);}
 await login(page,auth.username);
 async function diagnose(predicate){let value;for(let i=0;i<40;i++){const r=await context.request.get(base+'/api/system/diagnostics');assert.equal(r.status(),200);value=await r.json();if(predicate(value))return value;await delay(250);}assert.fail('Diagnostic condition timeout: '+JSON.stringify(value));}
 let d=await diagnose(d=>d.runningVersion==='0.2.19');assert.equal(d.installedVersion,'0.2.18');assert.ok(d.issues.some(x=>x.code==='VERSION_MISMATCH'));assert.equal(d.sampleState,'ready');record('real Native version differs from isolated installed-version fixture');
 await page.goto(base+'/admin/dashboard');const panel=page.locator('section').filter({has:page.getByText('설치·실행 상태 점검',{exact:true})}).last();
 await page.getByText('설치 버전과 응답 서버 버전이 다릅니다.',{exact:true}).waitFor();await page.getByText('설치·실행 상태 점검',{exact:true}).scrollIntoViewIfNeeded();await page.screenshot({path:root+'/diagnostics-mismatch-light.png'});record('browser shows version mismatch cause and follow-up action');
 fixture('match-version');d=await diagnose(d=>d.installedVersion==='0.2.19');assert.equal(d.issues.length,0);await panel.getByRole('button',{name:'다시 점검',exact:true}).click();await page.getByText('설치·실행 버전과 샘플 준비 상태가 일치합니다.',{exact:true}).waitFor();record('browser refresh confirms matching versions and ready samples');
 fixture('unconfigured');await diagnose(d=>d.runningVersion==='0.2.19'&&d.sampleState==='unconfigured');await panel.getByRole('button',{name:'다시 점검',exact:true}).click();await page.getByText('샘플 파일은 있지만 응답 서버에서 샘플 경로를 사용하지 않습니다.',{exact:true}).waitFor();record('real Native without sample env is distinguished from missing files');
 fixture('missing');await diagnose(d=>d.runningVersion==='0.2.19'&&d.sampleState==='missing');await panel.getByRole('button',{name:'다시 점검',exact:true}).click();await page.getByText('설치 샘플 파일을 확인하지 못했습니다.',{exact:true}).waitFor();record('browser identifies missing installed sample files');
 fixture('unregistered');await diagnose(d=>d.runningVersion==='0.2.19'&&d.sampleState==='unregistered');await panel.getByRole('button',{name:'다시 점검',exact:true}).click();await page.getByText('샘플 파일은 준비됐지만 일부 워크스페이스가 등록되지 않았습니다.',{exact:true}).waitFor();record('real Native empty catalog reports explicit registration action without writing');
 await page.evaluate(()=>{document.documentElement.dataset.theme='dark';document.documentElement.classList.add('dark');});await page.screenshot({path:root+'/diagnostics-sample-dark.png'});
 const text=await panel.innerText();for(const raw of ['Bearer ','/mnt/data/','qa-native-token','password='])assert.ok(!text.includes(raw));record('diagnostic UI omits credentials and internal paths');
 const viewer=await browser.newContext({locale:'ko-KR'}),vp=await viewer.newPage();await login(vp,auth.viewer);assert.equal((await viewer.request.get(base+'/api/system/diagnostics')).status(),403);assert.equal((await viewer.request.post(base+'/api/system/service',{headers:{origin:base},data:{action:'stop'}})).status(),403);record('viewer cannot query local diagnostics or stop the service');
 assert.equal((await context.request.post(base+'/api/servers/select',{headers:{origin:base},data:{id:null}})).status(),200);assert.equal((await context.request.get(base+'/api/system/diagnostics')).status(),409);record('no selected connection cannot expose local diagnostics');
 fixture('restore');writeFileSync(root+'/browser-results.json',JSON.stringify({cases},null,2)+'\n');
} finally {if(browser)await browser.close();tunnel.kill();}
