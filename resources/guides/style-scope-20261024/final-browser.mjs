import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {chromium} from '../../../apps/admin/node_modules/playwright-core/index.mjs';
const root=import.meta.dirname,base='http://localhost:3342',fixture=JSON.parse(readFileSync(root+'/state/fixture.json')),ids=JSON.parse(readFileSync(root+'/connections.json'));
const browser=await chromium.connectOverCDP(readFileSync(root+'/cdp.txt','utf8').trim()),context=browser.contexts()[0],page=context.pages().find(p=>p.url().startsWith(base));
const result={phase:'fixed',cases:[],frames:[],errors:[]};page.on('pageerror',e=>result.errors.push(e.message));
const save=()=>writeFileSync(root+'/final-browser.json',JSON.stringify(result,null,2));
const combo=name=>page.getByRole('combobox',{name,exact:true});
const info=()=>page.getByRole('heading',{name:'GetFeatureInfo',exact:true}).locator('xpath=ancestor::section[1]');
async function connection(id){
 await page.locator(`[data-server="${id}"]`).click();
 await page.waitForTimeout(250);
 const expand=page.getByRole('button',{name:`${id===ids.native?'Isolated TASTEGEO':'Isolated GeoServer'} 펼치기`,exact:true});
 if(await expand.count())await expand.click();
 await page.locator(`[data-node="${id}|map"]`).click();await page.locator('.ol-viewport:visible').waitFor();await combo('워크스페이스').waitFor();await page.waitForTimeout(500);
}
async function setup(workspace='ne',layer='countries'){
 await combo('워크스페이스').selectOption(workspace);await page.waitForFunction(l=>[...document.querySelectorAll('select')].some(s=>[...s.options].some(o=>o.value===l)),layer);await combo('레이어').selectOption(layer);await combo('스타일').selectOption('');await page.getByRole('button',{name:'처음 보기',exact:true}).click();await page.waitForTimeout(800);
}
async function click(dx=0,dy=0){const b=await page.locator('.ol-viewport:visible').boundingBox();await page.mouse.click(b.x+b.width/2+dx,b.y+b.height/2+dy);}
function deferred(){let resolve;const promise=new Promise(r=>resolve=r);return{promise,resolve};}
try{
 await page.setViewportSize({width:1440,height:1000});await page.reload();
 if(page.url().includes('/login')){await page.getByLabel('관리자 아이디').fill(fixture.username);await page.getByLabel('비밀번호',{exact:true}).fill(fixture.password);await page.getByRole('button',{name:'로그인',exact:true}).click();await page.waitForURL('**/admin/**');}
 await connection(ids.native);await setup();
 // Hold the original server response; cancellation is allowed, response contents are never replaced.
 const gate=deferred(),ready=deferred(),second=deferred();let count=0;const responses=[];
 await page.route('**/api/tastegeo/map?**',async route=>{if(!route.request().url().includes('REQUEST=GetFeatureInfo'))return route.continue();const index=++count,response=await route.fetch(),body=await response.body();responses[index]={query:Object.fromEntries(new URL(route.request().url()).searchParams),status:response.status(),body:body.toString()};if(index===1){ready.resolve();await gate.promise;}try{await route.fulfill({response,body});}catch{}if(index===2)second.resolve();});
 await click();await ready.promise;await click(240,120);await second.promise;await page.waitForTimeout(300);const afterSecond=await info().innerText();gate.resolve();await page.waitForTimeout(600);const afterFirst=await info().innerText();assert.notDeepEqual(JSON.parse(responses[1].body).features,JSON.parse(responses[2].body).features);assert.equal(afterFirst,afterSecond);result.cases.push({name:'latest click survives reversed actual GetFeatureInfo',pass:true,responses:responses.slice(1),text:afterFirst});await page.unroute('**/api/tastegeo/map?**');save();
 const cg=deferred(),cr=deferred();await page.route('**/api/tastegeo/catalog/layers?workspace=sf',async route=>{const response=await route.fetch(),body=await response.body();cr.resolve();await cg.promise;try{await route.fulfill({response,body});}catch{}});
 await combo('워크스페이스').selectOption('sf');await cr.promise;await combo('워크스페이스').selectOption('ne');await page.waitForTimeout(500);const before=await combo('레이어').inputValue();cg.resolve();await page.waitForTimeout(600);assert.equal(await combo('레이어').inputValue(),before);assert.equal(await combo('워크스페이스').inputValue(),'ne');result.cases.push({name:'workspace catalogue reversal',pass:true,before,after:await combo('레이어').inputValue()});await page.unroute('**/api/tastegeo/catalog/layers?workspace=sf');save();
 await setup();const oldGate=deferred(),oldReady=deferred();let held=false;await page.route('**/api/tastegeo/map?**',async route=>{if(!route.request().url().includes('REQUEST=GetFeatureInfo')||held)return route.continue();held=true;const response=await route.fetch(),body=await response.body();oldReady.resolve();await oldGate.promise;try{await route.fulfill({response,body});}catch{}});
 await click();await oldReady.promise;await connection(ids.reference);await setup();const fresh=page.waitForResponse(r=>r.url().includes('REQUEST=GetFeatureInfo'));await click(240,120);await fresh;await page.waitForTimeout(300);const refText=await info().innerText();oldGate.resolve();await page.waitForTimeout(600);assert.equal(await info().innerText(),refText);assert.equal(await page.locator(`[data-server="${ids.reference}"]`).getAttribute('aria-current'),'true');result.cases.push({name:'previous connection GetFeatureInfo suppressed',pass:true,text:refText});await page.unroute('**/api/tastegeo/map?**');save();
 // Real cookie/header disagreement is rejected before forwarding to either upstream.
 for(const [binding,status] of [[ids.native,409],[ids.reference,200],['unknown-map-owner',409]]){
  const response=await context.request.get(base+'/api/tastegeo/map?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetCapabilities',{headers:{'x-tastegeo-connection':binding}});assert.equal(response.status(),status);const headers=response.headers();assert.match(headers['cache-control'],/no-store/);if(status===200){assert.match(headers.vary,/Cookie/i);assert.match(headers.vary,/x-tastegeo-connection/i);}else assert.match(await response.text(),/CONNECTION_CHANGED/);result.cases.push({name:'connection binding '+(status===200?'match':binding==='unknown-map-owner'?'unknown':'stale'),pass:true,status,cacheControl:headers['cache-control'],vary:headers.vary});
 }
 // Capture actual UI map and feature responses for exactly repeated interactions in both connections.
 let capture=null;page.on('response',async response=>{const url=response.url();if(!capture||!url.includes('/api/tastegeo/map?')||response.status()!==200)return;const target=capture;try{const body=await response.body();target.push({query:Object.fromEntries(new URL(url).searchParams),binding:response.request().headers()['x-tastegeo-connection'],contentType:response.headers()['content-type'],body:body.toString('base64')});}catch{}});
 for(const [name,id] of [['native',ids.native],['reference',ids.reference]]){
  await connection(id);await setup();
  for(const action of ['reset','zoom','pan','boundary']){
   capture=[];
   if(action==='reset')await page.getByRole('button',{name:'처음 보기',exact:true}).click();
   if(action==='zoom')await page.locator('.ol-zoom-in:visible').click();
   if(action==='pan'){const b=await page.locator('.ol-viewport:visible').boundingBox();await page.mouse.move(b.x+b.width/2,b.y+b.height/2);await page.mouse.down();await page.mouse.move(b.x+b.width/2+80,b.y+b.height/2+40,{steps:12});await page.waitForTimeout(300);await page.mouse.up();}
   if(action==='boundary')await combo('레이어').selectOption('boundary_lines');
   await page.waitForTimeout(1000);await click();await page.waitForTimeout(700);result.frames.push({connection:name,action,responses:capture});capture=null;save();
  }
  await page.screenshot({path:root+`/final-${name}-light.png`,fullPage:true});
 }
 // The old renderer must not leave the previous layer visible while its replacement is pending.
 await connection(ids.native);await setup();const mg=deferred(),mr=deferred();let mapHeld=false;
 await page.route('**/api/tastegeo/map?**',async route=>{if(!route.request().url().includes('REQUEST=GetMap')||!route.request().url().includes('boundary_lines')||mapHeld)return route.continue();mapHeld=true;const response=await route.fetch(),body=await response.body();mr.resolve();await mg.promise;try{await route.fulfill({response,body});}catch{}});
 await combo('레이어').selectOption('boundary_lines');await mr.promise;await page.waitForTimeout(100);const painted=await page.locator('.ol-viewport:visible').evaluate(el=>[...el.querySelectorAll('canvas')].some(c=>{const d=c.getContext('2d').getImageData(0,0,c.width,c.height).data;for(let i=3;i<d.length;i+=4)if(d[i])return true;return false;}));assert.equal(painted,false,'previous countries bitmap must be removed');mg.resolve();await page.waitForTimeout(600);await page.unroute('**/api/tastegeo/map?**');result.cases.push({name:'no previous layer bitmap while new map loads',pass:true,oldBitmapVisible:painted});save();
 await page.setViewportSize({width:390,height:844});await page.waitForTimeout(700);await page.screenshot({path:root+'/final-narrow.png',fullPage:true});result.cases.push({name:'viewport resize clears previous feature lookup',pass:!(await info().innerText()).includes('"features"')});
 assert.equal(result.errors.length,0);assert(result.cases.every(c=>c.pass));result.status='PASS';save();console.log(JSON.stringify({status:result.status,cases:result.cases.length,frames:result.frames.length,pageErrors:result.errors.length}));
}catch(error){result.status='FAIL';result.error=String(error.stack);save();console.error(error);process.exitCode=1;}finally{await browser.close();}
