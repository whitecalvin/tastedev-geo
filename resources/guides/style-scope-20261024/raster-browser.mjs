import assert from'node:assert/strict';import{readFileSync,writeFileSync}from'node:fs';import{chromium}from'../../../apps/admin/node_modules/playwright-core/index.mjs';
const root=import.meta.dirname,base='http://localhost:3342',f=JSON.parse(readFileSync(root+'/state/fixture.json')),browser=await chromium.connectOverCDP(readFileSync(root+'/cdp.txt','utf8').trim()),context=browser.contexts()[0],page=context.pages()[0],result={frames:[],errors:[]};let capture=null;
const save=()=>writeFileSync(root+'/raster-browser.json',JSON.stringify(result,null,2));page.on('pageerror',e=>result.errors.push(e.message));
const combo=name=>page.getByRole('combobox',{name,exact:true});
try{
 await page.setViewportSize({width:1440,height:1000});await page.goto(base+'/admin/map-preview');
 if(page.url().includes('/login')){await page.getByLabel('관리자 아이디').fill(f.username);await page.getByLabel('비밀번호',{exact:true}).fill(f.password);await page.getByRole('button',{name:'로그인',exact:true}).click();await page.waitForURL('**/admin/**');}
 let servers=(await(await context.request.get(base+'/api/servers')).json()).servers,reference=servers.find(s=>s.kind==='geoserver');
 if(!reference){const r=await context.request.post(base+'/api/servers',{headers:{Origin:base},data:{name:'Isolated GeoServer',kind:'geoserver',baseUrl:'http://127.0.0.1:18963/geoserver',authMode:'basic',username:'admin',secret:'geoserver',timeoutMs:30000}});assert.equal(r.status(),201);reference=(await r.json()).server;}
 writeFileSync(root+'/connections.json',JSON.stringify({native:'default',reference:reference.id}));
 await page.route('**/api/tastegeo/map?**',async route=>{const target=capture,r=await route.fetch(),body=await r.body();if(target)target.push({query:Object.fromEntries(new URL(route.request().url()).searchParams),binding:route.request().headers()['x-tastegeo-connection'],status:r.status(),contentType:r.headers()['content-type'],body:body.toString('base64')});try{await route.fulfill({response:r,body});}catch{}});
 for(const[side,id]of[['native','default'],['reference',reference.id]]){
  await page.locator(`[data-server="${id}"]`).click();await page.waitForFunction(id=>document.querySelector(`[data-server="${id}"]`)?.getAttribute('aria-current')==='true',id);const ex=page.getByRole('button',{name:`Isolated ${side==='native'?'TASTEGEO':'GeoServer'} 펼치기`,exact:true});if(await ex.count())await ex.click();await page.locator(`[data-node="${id}|map"]`).click();await page.locator('.ol-viewport:visible').waitFor();
  for(const[ws,layer]of[['sf','sfdem'],['nurc','Img_Sample']]){
   await combo('워크스페이스').selectOption(ws);await page.waitForFunction(l=>[...document.querySelectorAll('select')].some(s=>[...s.options].some(o=>o.value===l)),layer);await combo('레이어').selectOption(layer);await combo('스타일').selectOption('');capture=[];
   const mapResponse=page.waitForResponse(r=>r.url().includes('REQUEST=GetMap')&&r.url().includes(encodeURIComponent(ws+':'+layer)));await page.getByRole('button',{name:'레이어 범위로',exact:true}).click();await mapResponse;await page.waitForTimeout(1200);
   await page.locator('.ol-viewport:visible').scrollIntoViewIfNeeded();const b=await page.locator('.ol-viewport:visible').boundingBox(),infoResponse=page.waitForResponse(r=>r.url().includes('REQUEST=GetFeatureInfo'));await page.mouse.click(b.x+b.width/2,b.y+b.height/2);await infoResponse;await page.waitForTimeout(400);
   const pixels=await page.locator('.ol-viewport:visible canvas').evaluateAll(list=>list.reduce((n,c)=>{const d=c.getContext('2d').getImageData(0,0,c.width,c.height).data;for(let i=3;i<d.length;i+=4)if(d[i])n++;return n;},0));assert(pixels>0,'actual raster bitmap must be visible');assert(capture.every(r=>r.binding===id));result.frames.push({connection:side,layer:ws+':'+layer,canvasNontransparentPixels:pixels,responses:capture});capture=null;await page.screenshot({path:root+`/${side}-${layer}.png`,fullPage:true});save();
  }
 }
 await page.unroute('**/api/tastegeo/map?**');assert.equal(result.errors.length,0);result.status='PASS';save();console.log(JSON.stringify({status:'PASS',frames:result.frames.length}));
}catch(e){result.status='FAIL';result.error=String(e.stack);save();console.error(e);process.exitCode=1;}finally{await browser.close();}
