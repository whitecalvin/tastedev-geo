import assert from 'node:assert/strict';
import{readFileSync,writeFileSync}from'node:fs';
import{chromium}from'../../../apps/admin/node_modules/playwright-core/index.mjs';
const root=import.meta.dirname,ids=JSON.parse(readFileSync(root+'/connections.json')),browser=await chromium.connectOverCDP(readFileSync(root+'/cdp.txt','utf8').trim()),context=browser.contexts()[0],page=context.pages()[0],result={frames:[],cases:[],errors:[]};let capture=null;
const save=()=>writeFileSync(root+'/parity-browser.json',JSON.stringify(result,null,2));
const combo=name=>page.getByRole('combobox',{name,exact:true});
const info=()=>page.getByRole('region',{name:'GetFeatureInfo',exact:true});
async function connection(id){await page.locator(`[data-server="${id}"]`).click();await page.waitForFunction(id=>document.querySelector(`[data-server="${id}"]`)?.getAttribute('aria-current')==='true',id);const ex=page.getByRole('button',{name:`${id===ids.native?'Isolated TASTEGEO':'Isolated GeoServer'} 펼치기`,exact:true});if(await ex.count())await ex.click();await page.locator(`[data-node="${id}|map"]`).click();await page.locator('.ol-viewport:visible').waitFor();await page.waitForTimeout(700);}
async function setup(ws='ne',layer='countries'){await combo('워크스페이스').selectOption(ws);await page.waitForFunction(l=>[...document.querySelectorAll('select')].some(s=>[...s.options].some(o=>o.value===l)),layer);await combo('레이어').selectOption(layer);await combo('스타일').selectOption('');await page.getByRole('button',{name:'처음 보기',exact:true}).click();await page.waitForTimeout(800);}
async function click(){const b=await page.locator('.ol-viewport:visible').boundingBox();await page.mouse.click(b.x+b.width/2,b.y+b.height/2);}
page.on('pageerror',e=>result.errors.push(e.message));
try{
 await page.setViewportSize({width:1440,height:1000});await page.reload();await page.locator('.ol-viewport:visible').waitFor();
 await page.route('**/api/tastegeo/map?**',async route=>{const target=capture;const response=await route.fetch(),body=await response.body();if(target)target.push({query:Object.fromEntries(new URL(route.request().url()).searchParams),binding:route.request().headers()['x-tastegeo-connection'],status:response.status(),contentType:response.headers()['content-type'],body:body.toString('base64')});try{await route.fulfill({response,body});}catch{}});
 for(const[side,id]of[['native',ids.native],['reference',ids.reference]]){
  await connection(id);await setup();
  for(const action of['reset','zoom','pan','boundary','style','raster','narrow']){
   capture=[];
   if(action==='reset')await page.getByRole('button',{name:'처음 보기',exact:true}).click();
   if(action==='zoom')await page.locator('.ol-zoom-in:visible').click();
   if(action==='pan'){const b=await page.locator('.ol-viewport:visible').boundingBox();await page.mouse.move(b.x+b.width/2,b.y+b.height/2);await page.mouse.down();await page.mouse.move(b.x+b.width/2+80,b.y+b.height/2+40,{steps:12});await page.waitForTimeout(300);await page.mouse.up();}
   if(action==='boundary')await combo('레이어').selectOption('boundary_lines');
   if(action==='style'){await combo('레이어').selectOption('countries');await combo('스타일').selectOption('countries_mapcolor9');}
   if(action==='raster'){await setup('sf','sfdem');for(let i=0;i<6;i++){await page.locator('.ol-zoom-out:visible').click();await page.waitForTimeout(350);}}
   if(action==='narrow'){await setup();await page.setViewportSize({width:1100,height:850});}
   await page.waitForTimeout(900);await click();await page.waitForTimeout(700);assert(capture.every(r=>r.binding===id));result.frames.push({connection:side,action,responses:capture});capture=null;save();
  }
  await page.screenshot({path:root+`/verified-${side}-dark.png`,fullPage:true});
  const theme=page.getByRole('button',{name:'밝은 테마로',exact:true});if(await theme.count())await theme.click();await page.waitForTimeout(250);await page.screenshot({path:root+`/verified-${side}-light.png`,fullPage:true});const dark=page.getByRole('button',{name:'어두운 테마로',exact:true});if(await dark.count())await dark.click();
  await page.setViewportSize({width:1440,height:1000});
 }
 await page.unroute('**/api/tastegeo/map?**');
 // Actual shared-cookie race: another browser tab changes connection while the first map remains mounted.
 await connection(ids.native);await setup();const other=await context.newPage();await other.goto('http://localhost:3340/admin/map-preview');await other.locator(`[data-server="${ids.reference}"]`).click();await other.waitForFunction(id=>document.querySelector(`[data-server="${id}"]`)?.getAttribute('aria-current')==='true',ids.reference);
 const response=page.waitForResponse(r=>r.url().includes('REQUEST=GetFeatureInfo'));await click();const rejected=await response;assert.equal(rejected.status(),409);await page.waitForTimeout(200);assert.match(await info().innerText(),/CONNECTION_CHANGED/);result.cases.push({name:'second browser tab cookie change refuses old mounted map',pass:true,status:rejected.status()});await other.close();
 await connection(ids.native);await setup();
 // Hold an actual old image; a later zoom image must remain the displayed image after reversal.
 let release,ready;const gate=new Promise(r=>release=r),heldReady=new Promise(r=>ready=r);let held=false;await page.route('**/api/tastegeo/map?**',async route=>{if(!route.request().url().includes('REQUEST=GetMap')||held)return route.continue();held=true;const response=await route.fetch(),body=await response.body();ready();await gate;try{await route.fulfill({response,body});}catch{}});
 await page.locator('.ol-zoom-in:visible').click();await heldReady;await page.locator('.ol-zoom-in:visible').click();await page.waitForTimeout(1000);
 const canvas=()=>page.locator('.ol-viewport:visible canvas').evaluateAll(list=>list.map(c=>c.toDataURL()));const before=await canvas();release();await page.waitForTimeout(500);assert.deepEqual(await canvas(),before);result.cases.push({name:'late old map cannot repaint newer zoom',pass:true,canvasCount:before.length});await page.unroute('**/api/tastegeo/map?**');
 // Old transport failure is injected, while fresh map content still comes from the real upstream.
 let fail,failReady;const fg=new Promise(r=>fail=r),fr=new Promise(r=>failReady=r);let failHeld=false;await page.route('**/api/tastegeo/map?**',async route=>{if(!route.request().url().includes('REQUEST=GetMap')||failHeld)return route.continue();failHeld=true;failReady();await fg;try{await route.abort('failed');}catch{}});await page.locator('.ol-zoom-out:visible').click();await fr;await page.locator('.ol-zoom-in:visible').click();await page.waitForTimeout(1000);const freshCanvas=await canvas();fail();await page.waitForTimeout(500);assert.deepEqual(await canvas(),freshCanvas);assert(!((await page.locator('body').innerText()).includes('WMS 지도를 불러오지 못했습니다')));result.cases.push({name:'previous transport failure cannot blank new map or show stale error',pass:true});await page.unroute('**/api/tastegeo/map?**');
 assert.equal(result.errors.length,0);result.status='PASS';save();console.log(JSON.stringify({status:result.status,frames:result.frames.length,cases:result.cases.length}));
}catch(e){result.status='FAIL';result.error=String(e.stack);save();console.error(e);process.exitCode=1;}finally{await browser.close();}
