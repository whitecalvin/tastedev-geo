import {createRequire} from 'node:module';
import {existsSync,readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import assert from 'node:assert/strict';
const repo=join(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/windows-integrated-20261014');
const {chromium}=createRequire(join(repo,'apps/admin/package.json'))('@playwright/test');
const base='http://localhost:3259',layer='qa:features';
const results=existsSync(join(root,'browser-results.json'))?JSON.parse(readFileSync(join(root,'browser-results.json'))):[];
const browsers=[];
function record(name,value){if(!results.some(x=>x.name===name))results.push({name,pass:true,...value});console.log(name+'=PASS');writeFileSync(join(root,'browser-results.json'),JSON.stringify(results,null,2)+'\n');}
async function login(role){
    const browser=await chromium.launch({headless:true});browsers.push(browser);
    const context=await browser.newContext({viewport:{width:1440,height:1100},locale:'ko-KR'}),page=await context.newPage();
    await page.goto(base+'/login');await page.getByRole('link',{name:/SSO/}).click();
    await page.locator('[name=username]').fill('sso-'+role);
    await page.locator('[name=password]').fill('isolated-sso-fixture-0123456789');
    await page.locator('#kc-login').click();await page.waitForURL('**/admin/**',{timeout:30000});
    const selected=await page.evaluate(async()=>{const list=await(await fetch('/api/servers')).json();const r=await fetch('/api/servers/select',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({id:list.servers[0].id})});return r.status;});assert.equal(selected,200);
    return {browser,context,page};
}
async function features(page){const result=await page.evaluate(async layer=>{const r=await fetch('/api/tastegeo/features?'+new URLSearchParams({layer,srsName:'EPSG:3857'}));return {status:r.status,body:await r.json()};},layer);assert.equal(result.status,200,JSON.stringify(result.body));return result.body.features;}
async function save(page,changes,overwrite=false){return page.evaluate(async data=>{const r=await fetch('/api/tastegeo/features/transaction',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify(data)});return {status:r.status,body:await r.json()};},{layer,changes,overwrite});}
try {
    const a=await login('editor'),b=await login('editor'),viewer=await login('viewer');
    record('installed SSO login in independent browser processes',{browsers:3});
    if(!results.some(x=>x.name==='atomic batch rollback')) {
    const original=(await features(a.page))[0];assert(original);
    if(!results.some(x=>x.name==='viewer direct write denied')){const viewerWrite=await save(viewer.page,[{kind:'update',id:original.id,original,properties:{name:'viewer-forbidden'}}]);assert.equal(viewerWrite.status,403);record('viewer direct write denied',{status:403});}
    const first=await save(a.page,[{kind:'update',id:original.id,original,properties:{name:'browser-A'}}]);assert.equal(first.status,200,JSON.stringify({first,original}));assert.equal(first.body.updated,1);record('browser A save',{updated:1});
    const conflict=await save(b.page,[{kind:'update',id:original.id,original,properties:{name:'browser-B'}}]);assert.equal(conflict.status,409);record('browser B stale save refused',{status:409,code:conflict.body.code});
    assert.equal((await features(b.page))[0].properties.name,'browser-A');
    const overwrite=await save(b.page,[{kind:'update',id:original.id,original,properties:{name:'browser-B'}}],true);assert.equal(overwrite.status,200);record('explicit overwrite under WFS lease',{updated:overwrite.body.updated});
    const inserted=await save(a.page,[{kind:'insert',id:'new-integration',properties:{name:'inserted-api',revision:0},geometry:{type:'Point',coordinates:[14135126,4518366]}}]);assert.equal(inserted.status,200);assert.equal(inserted.body.inserted,1);record('installed PostGIS insert',{inserted:1});
    const insertedFeature=(await features(a.page)).find(x=>x.properties.name==='inserted-api');assert(insertedFeature);
    const deleted=await save(a.page,[{kind:'delete',id:insertedFeature.id,original:insertedFeature}]);assert.equal(deleted.status,200);assert.equal(deleted.body.deleted,1);record('installed PostGIS delete',{deleted:1});
    const before=await features(a.page),row=before[0];
    const rollback=await save(a.page,[{kind:'update',id:row.id,original:row,properties:{name:'should-rollback'}},{kind:'insert',id:'new-duplicate',properties:{name:'should-rollback',revision:0},geometry:{type:'Point',coordinates:[14135126,4518366]}}]);assert(rollback.status>=400);assert.deepEqual(await features(a.page),before);record('atomic batch rollback',{status:rollback.status});
    }
    await a.page.goto(base+'/admin/catalog/layers/view?workspace=qa&name=features');
    await a.page.getByRole('button',{name:'피처 편집',exact:true}).click();
    await a.page.locator('.ol-viewport').first().locator('canvas').first().waitFor({state:'visible'});
    await a.page.getByRole('button',{name:'새 피처 그리기',exact:true}).click();
    await a.page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
    const map=a.page.locator('.ol-viewport').first();await map.click({position:{x:320,y:200}});
    await a.page.screenshot({path:join(root,'ui-after-draw.png'),fullPage:true});
    writeFileSync(join(root,'ui-after-draw.json'),JSON.stringify(await a.page.locator('label').allTextContents()));
    await a.page.locator('label').filter({hasText:/^name/}).locator('input').fill('ui-insert');
    await a.page.locator('label').filter({hasText:/^revision/}).locator('input').fill('0');
    await a.page.getByRole('button',{name:'속성 적용',exact:true}).click();
    await a.page.screenshot({path:join(root,'ui-pending-insert.png'),fullPage:true});
    const uiResponse=a.page.waitForResponse(r=>r.url().endsWith('/api/tastegeo/features/transaction')&&r.request().method()==='POST');
    await a.page.getByRole('button',{name:'저장',exact:true}).click();assert.equal((await uiResponse).status(),200);
    assert((await features(a.page)).some(x=>x.properties.name==='ui-insert'));record('actual UI draw attribute apply and save',{});
    await a.page.screenshot({path:join(root,'ui-saved.png'),fullPage:true});
    const expiry=await login('viewer');const cookies=await expiry.context.cookies();
    const check=await expiry.context.request.get(base+'/api/tastegeo/workspaces');assert.equal(check.status(),200);
    writeFileSync(join(root,'expiry-pending.json'),JSON.stringify({issuedAt:Date.now(),cookies,ttlSeconds:300}));record('expiry baseline',{status:200});
} catch(error) {writeFileSync(join(root,'browser-failure.json'),JSON.stringify({error:error.message,stack:error.stack,completed:results.length},null,2));throw error;}
finally {for(const browser of browsers)await browser.close();}
