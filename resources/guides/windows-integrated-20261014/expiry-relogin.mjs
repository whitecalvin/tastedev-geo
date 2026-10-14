import {createRequire} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {join} from 'node:path';
import assert from 'node:assert/strict';
const repo=join(import.meta.dirname,'../../..'),root=join(repo,'resources/verification/windows-integrated-20261014'),base='http://localhost:3259';
const pending=JSON.parse(readFileSync(join(root,'expiry-pending.json'))),elapsed=(Date.now()-pending.issuedAt)/1000;
assert(elapsed>=300,'Real 300-second gate not reached yet');
const {chromium,request}=createRequire(join(repo,'apps/admin/package.json'))('@playwright/test');
const cookie=pending.cookies.map(c=>c.name+'='+c.value).join(';');
const client=await request.newContext();
const stale=await client.get(base+'/api/tastegeo/workspaces',{headers:{Cookie:cookie}});assert.equal(stale.status(),401);await client.dispose();
const browser=await chromium.launch({headless:true});
try {
    const context=await browser.newContext({viewport:{width:1440,height:1100},locale:'ko-KR'});
    await context.addCookies(pending.cookies.map(c=>({...c,expires:-1})));
    const page=await context.newPage();await page.goto(base+'/admin/dashboard');await page.waitForURL('**/login**');
    await page.screenshot({path:join(root,'installed-session-expired.png'),fullPage:true});
    await page.getByRole('link',{name:/SSO/}).click();
    if(await page.locator('[name=username]').isVisible()){await page.locator('[name=username]').fill('sso-viewer');await page.locator('[name=password]').fill('isolated-sso-fixture-0123456789');await page.locator('#kc-login').click();}
    await page.waitForURL('**/admin/**');
    const fresh=await context.request.get(base+'/api/servers');assert.equal(fresh.status(),200);
    await page.screenshot({path:join(root,'installed-relogin.png'),fullPage:true});
    writeFileSync(join(root,'expiry-relogin-result.json'),JSON.stringify({pass:true,ttlSeconds:300,elapsedSeconds:elapsed,expiredCookieExplicitlySent:true,afterStatus:401,redirectToLogin:true,reloginStatus:200,clockManipulated:false},null,2)+'\n');
    console.log('INSTALLED_EXPIRY_AND_RELOGIN=PASS');
}finally{await browser.close();}
