import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { chromium } from '../../../apps/admin/node_modules/playwright-core/index.mjs';
const root=import.meta.dirname,base='http://localhost:3362',auth=JSON.parse(readFileSync(root+'/browser-auth.json','utf8'));
const ssh=['-o','BatchMode=yes','-i','C:/Users/whitecalvin/.ssh/id_ed25519'];
const tunnel=spawn('ssh',['-N',...ssh,'-o','ExitOnForwardFailure=yes','-L','127.0.0.1:3362:127.0.0.1:13361','whitecalvin@192.168.0.102'],{windowsHide:true,stdio:'ignore'});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
function fixture(action){const p=spawnSync('ssh',[...ssh,'whitecalvin@192.168.0.102','docker','exec','tastegeo-service-diagnostics-20261021','/usr/local/bin/node24','/mnt/data/build/geo-service-diagnostics-20261021/fixture-control.mjs',action],{windowsHide:true,encoding:'utf8',timeout:30000});assert.equal(p.status,0,p.stderr);}
let browser;
try {
 fixture('unconfigured');await delay(1000);browser=await chromium.launch({headless:true});const context=await browser.newContext({locale:'ko-KR',viewport:{width:1440,height:1080}}),page=await context.newPage();
 await page.goto(base+'/login');await page.locator('input[name=username]').fill(auth.username);await page.locator('input[name=password]').fill(auth.password);await Promise.all([page.waitForURL('**/admin/**'),page.locator('button[type=submit]').click()]);
 assert.equal((await context.request.post(base+'/api/servers/select',{headers:{origin:base},data:{id:'default'}})).status(),200);await page.goto(base+'/admin/dashboard');
 const title=page.getByText('설치·실행 상태 점검',{exact:true}),panel=title.locator('xpath=ancestor::section[1]');
 await panel.getByText('샘플 파일은 있지만 응답 서버에서 샘플 경로를 사용하지 않습니다.',{exact:true}).waitFor();
 const results=[];
 for(const theme of ['light','dark']) {
  const current=await page.locator('html').getAttribute('data-theme');if((current==='light'?'light':'dark')!==theme)await page.getByRole('button',{name:theme==='light'?'밝은 테마로':'어두운 테마로',exact:true}).click();
  await delay(150);const actual=await page.locator('html').getAttribute('data-theme');assert.equal(actual,theme);
  await panel.screenshot({path:root+'/diagnostics-panel-'+theme+'.png'});results.push({theme,background:await page.locator('html').evaluate(e=>getComputedStyle(e).getPropertyValue('--bg').trim()),passed:true});
 }
 assert.notEqual(results[0].background,results[1].background);writeFileSync(root+'/theme-results.json',JSON.stringify(results,null,2)+'\n');console.log('actual light/dark panel 2 PASS');
}finally{fixture('restore');if(browser)await browser.close();tunnel.kill();}
