import {createRequire} from 'node:module';
import {writeFileSync} from 'node:fs';
import {join} from 'node:path';
import assert from 'node:assert/strict';
const repo=join(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/windows-integrated-20261014');
const {chromium}=createRequire(join(repo,'apps/admin/package.json'))('@playwright/test');
const base='http://localhost:3259',browsers=[];
const discard=process.argv[2]==='discard';
async function editor(){
    const browser=await chromium.launch({headless:true});browsers.push(browser);
    const context=await browser.newContext({viewport:{width:1440,height:1100},locale:'ko-KR'}),page=await context.newPage();
    await page.goto(base+'/login');await page.getByRole('link',{name:/SSO/}).click();
    await page.locator('[name=username]').fill('sso-editor');await page.locator('[name=password]').fill('isolated-sso-fixture-0123456789');
    await page.locator('#kc-login').click();await page.waitForURL('**/admin/**');
    assert.equal(await page.evaluate(async()=>{const list=await(await fetch('/api/servers')).json();return(await fetch('/api/servers/select',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({id:list.servers[0].id})})).status;}),200);
    await page.goto(base+'/admin/catalog/layers/view?workspace=qa&name=features');
    await page.getByRole('button',{name:'피처 편집',exact:true}).click();
    await page.locator('.ol-viewport').first().locator('canvas').first().waitFor({state:'visible'});
    await page.getByText('지도 범위의 피처 2개',{exact:true}).waitFor();
    await page.locator('.ol-viewport').first().click({position:{x:320,y:200}});
    await page.locator('label').filter({hasText:/^name/}).locator('input').waitFor();
    return {page,context};
}
async function change(page,name){await page.locator('label').filter({hasText:/^name/}).locator('input').fill(name);await page.getByRole('button',{name:'속성 적용',exact:true}).click();}
async function save(page,button='저장'){const response=page.waitForResponse(r=>r.url().endsWith('/api/tastegeo/features/transaction')&&r.request().method()==='POST');await page.getByRole('button',{name:button,exact:true}).click();return await response;}
try {
    const a=await editor(),b=await editor();
    await change(a.page,discard?'ui-C':'ui-A');await change(b.page,discard?'ui-D':'ui-B');
    assert.equal((await save(a.page)).status(),200);
    const refused=await save(b.page);assert.equal(refused.status(),409);
    await b.page.getByText('다른 사용자가 먼저 바꾼 피처가 있습니다',{exact:true}).waitFor();
    await b.page.getByText('저장 대기 1건',{exact:true}).waitFor();
    if(discard) {
        await b.page.getByRole('button',{name:'밝은 테마로',exact:true}).first().click();
        await b.page.getByRole('button',{name:'어두운 테마로',exact:true}).first().waitFor();
        await b.page.screenshot({path:join(root,'ui-conflict-light.png'),fullPage:true});
        await b.page.getByRole('button',{name:'그 피처의 변경 버리기',exact:true}).click();
        await b.page.getByText('저장 대기 0건',{exact:true}).waitFor();
        const current=await b.page.evaluate(async()=>await(await fetch('/api/tastegeo/features?layer=qa:features')).json());
        assert(current.features.some(x=>x.properties.name==='ui-C'));
        assert(!current.features.some(x=>x.properties.name==='ui-D'));
        await b.page.screenshot({path:join(root,'ui-discard-light.png'),fullPage:true});
        writeFileSync(join(root,'ui-discard-result.json'),JSON.stringify({pass:true,staleSave:409,draftRetainedBeforeDiscard:true,discardClearsPending:true,noOverwriteOnDiscard:true,lightThemeViaControl:true},null,2)+'\n');
        console.log('ACTUAL_UI_CONFLICT_DISCARD_LIGHT=PASS');
    } else {
    await b.page.screenshot({path:join(root,'ui-conflict-dark.png'),fullPage:true});
    assert.equal((await save(b.page,'덮어쓰고 저장')).status(),200);
    await b.page.getByText('저장 대기 0건',{exact:true}).waitFor();
    const features=await b.page.evaluate(async()=>await(await fetch('/api/tastegeo/features?layer=qa:features')).json());
    assert(features.features.some(x=>x.properties.name==='ui-B'));
    await b.page.screenshot({path:join(root,'ui-overwrite-dark.png'),fullPage:true});
    writeFileSync(join(root,'ui-conflict-result.json'),JSON.stringify({pass:true,independentBrowserProcesses:2,firstSave:200,staleSave:409,draftRetained:true,explicitOverwrite:200,dbReadback:true},null,2)+'\n');
    console.log('ACTUAL_UI_CONFLICT_DRAFT_AND_OVERWRITE=PASS');
    }
} catch(error) {writeFileSync(join(root,'ui-conflict-failure.json'),JSON.stringify({error:error.message,stack:error.stack},null,2));for(const browser of browsers)for(const context of browser.contexts())for(const page of context.pages())await page.screenshot({path:join(root,'ui-conflict-failure-'+browsers.indexOf(browser)+'.png'),fullPage:true}).catch(()=>{});throw error;}
finally{for(const browser of browsers)await browser.close();}
