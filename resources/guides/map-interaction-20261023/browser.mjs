import assert from 'node:assert/strict';
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { chromium } from '../../../apps/admin/node_modules/playwright-core/index.mjs';
const repo=resolve(import.meta.dirname,'../../..'), out=join(repo,'resources/verification/map-interaction-20261023');
const selected=(process.argv.find(a=>a.startsWith('--layer='))?.slice(8) ?? 'ne:countries').split(':');
const tag=process.argv.find(a=>a.startsWith('--output-prefix='))?.slice(16) ?? 'browser';
assert(/^[a-z0-9_-]+$/.test(tag));
const resultFile=join(out,`${tag}-results.json`);
const fixture=JSON.parse(readFileSync(join(out,'state-final/fixture.json')));
const browser=await chromium.connectOverCDP(process.argv[2]);
const context=browser.contexts()[0], page=context.pages().find(p=>p.url().startsWith('http://localhost:3338/'));
assert(page,'Open the isolated Admin with agent-browser first');
const prior=process.argv.includes('--resume') && existsSync(resultFile)
  ?JSON.parse(readFileSync(resultFile)):{cases:[],errors:[],frames:[]};
const cases=prior.cases, errors=prior.errors, frames=prior.frames;let kind='setup';
page.on('pageerror',e=>errors.push(e.message));
await page.route('**/api/tastegeo/map?**',async route=>{
 const k=kind;
 const r=await route.fetch();const b=await r.body();
 frames.push({kind:k,url:route.request().url(),status:r.status(),contentType:r.headers()['content-type'],
   capture:'unchanged real upstream response via route.fetch; no fabricated response',
   ...(r.headers()['content-type']?.includes('image/png')?{pngBase64:b.toString('base64')}:{body:b.toString()})});
 await route.fulfill({response:r,body:b});
});
function save(){writeFileSync(resultFile,JSON.stringify({status:'IN_PROGRESS',cases,errors,frames},null,2));}
try{
 await page.setViewportSize({width:1440,height:1000});
 if(page.url().includes('/login')){
  await page.getByLabel('관리자 아이디').fill(fixture.username);await page.getByLabel('비밀번호',{exact:true}).fill(fixture.password);
  await page.getByRole('button',{name:'로그인',exact:true}).click();await page.waitForURL('**/admin/**');
 }
 const api=context.request,base='http://localhost:3338',headers={Origin:base};
 let servers=await(await api.get(base+'/api/servers')).json();
 let reference=servers.servers.find(s=>s.kind==='geoserver');
 if(!reference){const r=await api.post(base+'/api/servers',{headers,data:{name:'Isolated GeoServer 2.27.1',kind:'geoserver',
   baseUrl:'http://127.0.0.1:18943/geoserver',authMode:'basic',username:'admin',secret:'geoserver',timeoutMs:30000}});
   assert.equal(r.status(),201);reference=(await r.json()).server;}
 for(const id of ['default',reference.id]){const r=await api.post(base+'/api/servers/test',{headers,data:{id}});assert.equal(r.status(),200);}
 await page.goto(base+'/admin/map-preview');
 async function record(label,action){
  if(cases.some(c=>c.kind===kind && c.label===label))return;
  const start=frames.length;const response=page.waitForResponse(r=>r.url().includes('/api/tastegeo/map?') && r.url().includes('REQUEST=GetMap'),{timeout:45000});
  await action();await response;await page.waitForTimeout(600);
  const frame=frames.slice(start).filter(f=>new URL(f.url).searchParams.get('REQUEST')==='GetMap').at(-1);
  assert(frame?.pngBase64,`${kind}/${label}: map image missing`);assert.equal(frame.status,200);
  const active=await(await api.get(base+'/api/servers')).json();
  const row={kind,label,activeId:active.activeId,query:Object.fromEntries(new URL(frame.url).searchParams),response:frame};
  cases.push(row);save();await page.locator('.ol-viewport').screenshot({path:join(out,`${tag}-${kind}-${label}.png`)});
 }
 for(const [target,id,name] of [['native','default','Isolated TASTEGEO'],['reference',reference.id,'Isolated GeoServer 2.27.1']]){
  kind=target;await page.setViewportSize({width:1440,height:1000});
  await page.locator(`[data-server="${id}"]`).click();
  await page.waitForURL(`**/admin/servers/view?id=${id}`);
  const mapNode=page.locator(`[data-node="${id}|map"]`);
  if(!await mapNode.isVisible())await page.getByRole('button',{name:name+' 펼치기',exact:true}).click();
  await mapNode.click();await page.waitForURL('**/admin/map-preview');
  await page.getByRole('combobox',{name:'워크스페이스',exact:true}).selectOption(selected[0]);
  await page.getByRole('combobox',{name:'레이어',exact:true}).selectOption(selected[1]);
  await page.getByRole('combobox',{name:'스타일',exact:true}).selectOption('');
  await page.locator('.ol-viewport').waitFor();await page.waitForTimeout(700);
  await record('reset',()=>page.getByRole('button',{name:'처음 보기',exact:true}).click());
  if(!cases.some(c=>c.kind===kind && c.label==='click')) {
  const beforeInfo=frames.length;
  const infoResponse=page.waitForResponse(r=>r.url().includes('REQUEST=GetFeatureInfo'));
  const box=await page.locator('.ol-viewport').boundingBox();
  await page.mouse.click(box.x+box.width/2,box.y+box.height/2);await infoResponse;await page.waitForTimeout(200);
  const info=frames.slice(beforeInfo).find(f=>new URL(f.url).searchParams.get('REQUEST')==='GetFeatureInfo');
  assert(info);assert.equal(info.status,200);const body=JSON.parse(info.body);assert(Array.isArray(body.features));if(selected.join(':')==='ne:countries')assert(body.features.length>0,'positive Korea click');
  cases.push({kind,label:'click',query:Object.fromEntries(new URL(info.url).searchParams),response:info,ids:body.features.map(f=>f.id)});save();
  }
  await record('zoom',()=>page.getByRole('button',{name:'+',exact:true}).click());
  if(process.argv.includes('--resume') && !cases.some(c=>c.kind===kind && c.label==='pan')) {
    await page.getByRole('button',{name:'처음 보기',exact:true}).click();await page.waitForTimeout(500);
    await page.getByRole('button',{name:'+',exact:true}).click();await page.waitForTimeout(500);
  }
  await record('pan',async()=>{const b=await page.locator('.ol-viewport').boundingBox();
    await page.mouse.move(b.x+b.width/2,b.y+b.height/2);await page.mouse.down();
    await page.mouse.move(b.x+b.width/2+80,b.y+b.height/2+45,{steps:8});
    // Let the last pointer position settle before releasing, disabling kinetic fling.
    await page.waitForTimeout(250);await page.mouse.up();});
  await record('resize',async()=>{await page.setViewportSize({width:1100,height:760});
    await page.getByRole('button',{name:'처음 보기',exact:true}).click();});
  const theme=page.getByRole('button',{name:'밝은 테마로',exact:true});if(await theme.count())await theme.click();
  await page.screenshot({path:join(out,`${tag}-${kind}-light.png`),fullPage:true});
 }
 for(const label of ['reset','zoom','pan','resize','click']){
  const a=cases.find(c=>c.kind==='native' && c.label===label),b=cases.find(c=>c.kind==='reference' && c.label===label);
  assert(a&&b);assert.deepEqual(a.query,b.query,`identical UI query: ${label}`);
 }
 assert.deepEqual(cases.find(c=>c.kind==='native' && c.label==='click').ids,cases.find(c=>c.kind==='reference' && c.label==='click').ids);
 assert.deepEqual(errors,[]);
 writeFileSync(resultFile,JSON.stringify({status:'PASS',cases,errors,frames},null,2));
 console.log(JSON.stringify({status:'PASS',cases:cases.length,pageErrors:errors.length}));
}catch(error){save();console.error(error);process.exitCode=1;}
// Disconnect this CDP client without closing the browser owned by agent-browser.
await browser.close();
