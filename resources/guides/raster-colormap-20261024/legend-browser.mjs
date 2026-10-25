import assert from 'node:assert/strict';
import {readFileSync,writeFileSync}from'node:fs';import {createHash}from'node:crypto';
import {chromium}from'../../../apps/admin/node_modules/playwright-core/index.mjs';
const root=import.meta.dirname,base='http://localhost:3346',ids=JSON.parse(readFileSync(root+'/connections.json')),browser=await chromium.connectOverCDP(readFileSync(root+'/cdp.txt','utf8').trim()),context=browser.contexts()[0],page=context.pages()[0];
const result=process.argv.includes('--resume')?JSON.parse(readFileSync(root+'/legend-browser.json')):{cases:[],responses:[],errors:[]};delete result.error;delete result.status;const done=name=>result.cases.some(c=>c.name===name);const save=()=>writeFileSync(root+'/legend-browser.json',JSON.stringify(result,null,2));
let held=null,failure=null;result.catalogRequests=[];page.on('request',request=>{const u=new URL(request.url());if(u.pathname.includes('/api/tastegeo/catalog/styles')){let name=decodeURIComponent(u.pathname.split('/').at(-1));if(!name?.startsWith('tastegeo-admin-preview-'))name=u.searchParams.get('name');try{name??=JSON.parse(request.postData()??'{}').name;}catch{}if(name?.startsWith('tastegeo-admin-preview-'))result.catalogRequests.push({method:request.method(),name,connection:request.headers()['x-tastegeo-connection']});}});
const deferred=()=>{let resolve;const promise=new Promise(r=>resolve=r);return{resolve,promise};};
const sha=b=>createHash('sha256').update(b).digest('hex');
page.on('pageerror',e=>result.errors.push(e.message));
const preview=()=>page.getByRole('region',{name:'미리보기',exact:true});const layer=()=>preview().getByRole('combobox').nth(1);
const image=()=>preview().getByRole('img',{name:/범례$/});
async function visible(){await image().waitFor();await page.waitForFunction(()=>[...document.querySelectorAll('img')].some(i=>i.alt.endsWith('범례')&&i.complete&&i.naturalWidth>0));return image().evaluate(async i=>({width:i.naturalWidth,height:i.naturalHeight,body:Array.from(new Uint8Array(await(await fetch(i.src)).arrayBuffer()))}));}
async function check(name,expected){const actual=await visible();assert.equal(sha(Buffer.from(actual.body)),expected.sha256,name);result.cases.push({name,width:actual.width,height:actual.height,sha256:expected.sha256,status:'PASS'});save();}
async function connection(id){await page.locator(`[data-server="${id}"]`).click();await page.waitForFunction(id=>document.querySelector(`[data-server="${id}"]`)?.getAttribute('aria-current')==='true',id);await page.goto(base+'/admin/catalog/styles/edit?workspace=ne&name=countries');await preview().waitFor();await layer().selectOption('countries');await visible();const reset=page.getByRole('button',{name:'저장한 내용으로',exact:true});if(await reset.count())await reset.click();}
function last(id,qualified){return result.responses.filter(r=>r.connection===id&&r.query.LAYER===qualified&&r.status===200).at(-1);}
try{
 await page.setViewportSize({width:1440,height:1000});await page.reload();
 if(page.url().includes('/login')){const f=JSON.parse(readFileSync(root+'/state/fixture.json'));await page.getByLabel('관리자 아이디').fill(f.username);await page.getByLabel('비밀번호',{exact:true}).fill(f.password);await page.getByRole('button',{name:'로그인',exact:true}).click();await page.waitForURL('**/admin/**');}
 await page.route('**/api/tastegeo/map?**',async route=>{
  const q=Object.fromEntries(new URL(route.request().url()).searchParams);if(q.REQUEST!=='GetLegendGraphic'){await route.continue();return;}
  const conn=route.request().headers()['x-tastegeo-connection'],hold=held&&held.connection===conn&&held.layer===q.LAYER?held:null;
  const override=failure;failure=null;const upstream=new URL(route.request().url());if(override==='http')upstream.searchParams.set('STYLE','missing_legend_fixture');const r=await route.fetch({url:upstream.toString()}),body=await r.body(),record={query:q,connection:conn,status:r.status(),contentType:r.headers()['content-type'],sha256:sha(body),body:body.toString('base64')};result.responses.push(record);
  if(hold){held=null;hold.record=record;hold.ready.resolve();await hold.release.promise;}
  record.fault=override??null;record.upstreamQuery=Object.fromEntries(upstream.searchParams);
  try{if(override==='decode')await route.fulfill({status:200,contentType:'image/png',body:'isolated corrupt image'});else await route.fulfill({response:r,body});}catch{record.deliveryAborted=true;}
 });
 for(const[side,id]of[['native',ids.native],['reference',ids.reference]]){
  await connection(id);if(!done(side+' old layer response discarded')){if(!done(side+' default'))await check(side+' default',last(id,'ne:countries'));
  const original=await page.getByLabel('SLD 코드',{exact:true}).inputValue();
  assert.match(original,/<[\w.-]+:StyledLayerDescriptor\b/);const initial=page.waitForResponse(r=>r.url().includes('REQUEST=GetLegendGraphic')&&r.url().includes('STYLE='));await preview().getByRole('button',{name:'미리보기',exact:true}).click();await initial;await check(side+' original prefixed style',last(id,'ne:countries'));
  await page.getByLabel('SLD 코드',{exact:true}).fill('<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld"><NamedLayer><Name>probe</Name><UserStyle><Name>probe</Name><FeatureTypeStyle><Rule><PolygonSymbolizer><Fill><CssParameter name="fill">#2468ac</CssParameter></Fill></PolygonSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>');
  const response=page.waitForResponse(r=>r.url().includes('REQUEST=GetLegendGraphic')&&r.url().includes('STYLE='));await preview().getByRole('button',{name:'미리보기',exact:true}).click();await response;await check(side+' edited style',last(id,'ne:countries'));
  await page.screenshot({path:root+'/'+side+'-legend-style.png',fullPage:true});
  await page.getByLabel('SLD 코드',{exact:true}).fill(original);await page.reload();await visible();
  const pending={connection:id,layer:'ne:boundary_lines',ready:deferred(),release:deferred()};held=pending;await layer().selectOption('boundary_lines');await pending.ready.promise;await layer().selectOption('countries');await check(side+' new layer before old response',last(id,'ne:countries'));const expected=last(id,'ne:countries');assert.notEqual(pending.record.sha256,expected.sha256,'old and new legends must be distinguishable');pending.release.resolve();await page.waitForTimeout(300);await check(side+' old layer response discarded',expected);}
  for(const kind of['http','decode']){if(done(side+' '+kind+' retry'))continue;await layer().selectOption('countries');await visible();failure=kind;await layer().selectOption('boundary_lines');await preview().getByText('범례를 그리지 못했습니다.',{exact:true}).waitFor();assert.equal(await image().count(),0);const ready=page.waitForResponse(r=>r.url().includes('REQUEST=GetLegendGraphic'));await preview().getByRole('button',{name:'새로고침',exact:true}).click();await ready;await check(side+' '+kind+' retry',last(id,'ne:boundary_lines'));}
 }
 await connection(ids.native);
 const pending={connection:ids.native,layer:'ne:boundary_lines',ready:deferred(),release:deferred()};held=pending;await layer().selectOption('boundary_lines');await pending.ready.promise;await connection(ids.reference);const expected=last(ids.reference,'ne:countries');assert.notEqual(pending.record.sha256,expected.sha256,'cross-connection legends must be distinguishable');pending.release.resolve();await page.waitForTimeout(300);await check('cross connection old response discarded',expected);
 await connection(ids.native);
 const styleHold={ready:deferred(),release:deferred(),name:null};
 await page.route('**/api/tastegeo/catalog/styles/**',async route=>{const u=new URL(route.request().url());if(route.request().method()!=='GET'||!decodeURIComponent(u.pathname.split('/').at(-1)).startsWith('tastegeo-admin-preview-')){await route.continue();return;}const r=await route.fetch();styleHold.name=decodeURIComponent(u.pathname.split('/').at(-1));styleHold.ready.resolve();await styleHold.release.promise;try{await route.fulfill({response:r});}catch{}});
 await preview().getByRole('button',{name:'미리보기',exact:true}).click();await styleHold.ready.promise;await connection(ids.reference);const referenceImage=last(ids.reference,'ne:countries');styleHold.release.resolve();await page.waitForTimeout(400);assert.equal(result.catalogRequests.filter(r=>r.name===styleHold.name&&['POST','PUT'].includes(r.method)).length,0);await check('inflight style upload stopped after connection switch',referenceImage);await page.unroute('**/api/tastegeo/catalog/styles/**');
 await page.screenshot({path:root+'/legend-final.png',fullPage:true});
 for(const[side,id]of[['native',ids.native],['reference',ids.reference]]){
  await connection(id);await page.goto(base+'/admin/catalog/layers/view?workspace=ne&name=countries');const legend=page.getByRole('region',{name:'범례',exact:true}).getByRole('img');await legend.waitFor();await legend.evaluate(i=>i.decode());const record=last(id,'ne:countries');const actual=await legend.evaluate(async i=>({width:i.naturalWidth,height:i.naturalHeight,body:Array.from(new Uint8Array(await(await fetch(i.src)).arrayBuffer()))}));assert.equal(sha(Buffer.from(actual.body)),record.sha256);result.cases.push({name:side+' layer detail',width:actual.width,height:actual.height,sha256:record.sha256,status:'PASS'});save();
 }

 await page.unroute('**/api/tastegeo/map?**');assert(result.catalogRequests.filter(r=>['POST','PUT','DELETE'].includes(r.method)).every(r=>[ids.native,ids.reference].includes(r.connection)));assert.equal(result.errors.length,0);result.status='PASS';save();console.log(JSON.stringify({status:result.status,cases:result.cases.length,responses:result.responses.length}));
}catch(e){result.status='FAIL';result.error=String(e.stack);save();console.error(e);process.exitCode=1;}finally{await browser.close();}
