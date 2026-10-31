const OUTPUT_MAX = 16 * 1024 * 1024;
const filePath = '/api/tastegeo/tilepackages/response_fixture.mbtiles';
const documentPath = '/api/tastegeo/catalog/workspaces';
async function outputDenied(label, probe, path = documentPath, expected = 502) {
  responseProbe = probe;
  const before = primary();const response = await request('admin', path);assert.equal(response.status, expected, label);
  const error = await response.json();assert.ok(error.code.startsWith('UPSTREAM_RESPONSE') || error.code === 'UPSTREAM_TIMEOUT', label);
  assert.equal(primary(), before); result.cases.push(label); responseProbe = { kind: 'native' };
}
await outputDenied('output-declared16MiB-plus1-before-read', { kind: 'declared', size: OUTPUT_MAX + 1 });
await outputDenied('output-chunked16MiB-plus1', { kind: 'chunked', size: OUTPUT_MAX + 1 });
await outputDenied('output-attachment-cannot-widen-document-policy', { kind: 'attachment', size: OUTPUT_MAX + 1 });
await outputDenied('output-gzip-decoded-size-ceiling', { kind: 'gzip-large' });
await outputDenied('output-truncated-declaration-no-success', { kind: 'truncated' });
responseProbe = { kind: 'gzip' };const compressed = await request('viewer',documentPath);assert.equal(compressed.status,200);assert.deepEqual(await compressed.json(),{workspaces:{workspace:[]}});result.cases.push('output-gzip-valid-decoding-preserved');
responseProbe = { kind: 'document-exact', size: OUTPUT_MAX };const exactOutput = await request('viewer',documentPath);assert.equal(exactOutput.status,200);assert.equal((await exactOutput.arrayBuffer()).byteLength,OUTPUT_MAX);result.cases.push('output-exact16MiB-preserved');
const savedTimeout = connection.timeoutMs;
Object.assign(connection, store.update(connection.id,connectionInputSchema.parse({...connection,timeoutMs:500})));
await outputDenied('output-slow-success-504', { kind:'slow' }, documentPath, 504);
Object.assign(connection, store.update(connection.id,connectionInputSchema.parse({...connection,timeoutMs:savedTimeout})));
responseProbe={kind:'error',size:OUTPUT_MAX+1};const forbidden=await request('viewer',documentPath);assert.equal(forbidden.status,403);assert.ok((await forbidden.json()).message.length<=4096);result.cases.push('output-large-error-still-bounded403');
responseProbe={kind:'download',size:20*1024*1024};const file=await request('viewer',filePath);assert.equal(file.status,200);assert.equal(Number(file.headers.get('content-length')),responseProbe.size);
const expectedHash=createHash('sha256');for(let i=0;i<320;i++)expectedHash.update(Buffer.alloc(65536,0x5a));
const actualHash=createHash('sha256');let total=0;for await(const bytes of file.body){total+=bytes.length;actualHash.update(bytes);}assert.equal(total,20*1024*1024);assert.equal(actualHash.digest('hex'),expectedHash.digest('hex'));assert.equal(responseProbe.identitySeen,true);result.cases.push('output-download20MiB-byte-identical');
responseProbe={kind:'range',size:19};const range=await request('viewer',filePath);assert.equal(range.status,206);assert.equal(range.headers.get('content-range'),'bytes 11-29/30');assert.equal((await range.arrayBuffer()).byteLength,19);result.cases.push('output-range206-length-preserved');
await outputDenied('output-download512MiB-plus1-declared', {kind:'download-declared',size:512*1024*1024+1},filePath);
responseProbe={kind:'download',size:20*1024*1024};
const heldFiles=await Promise.all(Array.from({length:4},()=>request('viewer',filePath)));
try {
  for(const file of heldFiles)assert.equal(file.status,200);
  await outputDenied('output-four-download-quota-across-routes', {kind:'download',size:20*1024*1024},'/api/tastegeo/features/download?layer=ne:countries&format=geojson',503);
} finally {for(const file of heldFiles)await file.body?.cancel();}
await new Promise(r=>setTimeout(r,200));
responseProbe={kind:'range',size:19};const released=await request('viewer',filePath);assert.equal(released.status,206);await released.arrayBuffer();result.cases.push('output-client-cancel-releases-capacity');
let unhold, observed;const release=new Promise(r=>unhold=r), seen=new Promise(r=>observed=r);responseProbe={kind:'held',release,seen:observed};
let exposed=false;const pending=request('viewer',filePath).then(r=>{exposed=true;return r;});await seen;await new Promise(r=>setTimeout(r,50));assert.equal(exposed,false);
Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:readerToken})));unhold();const staleOutput=await pending;assert.equal(staleOutput.status,409);await staleOutput.arrayBuffer();result.cases.push('output-staged-target-change409-before-exposure');
Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:token})));
responseProbe={kind:'download',size:20*1024*1024};const changing=await request('viewer',filePath);assert.equal(changing.status,200);
Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:readerToken})));await assert.rejects(changing.arrayBuffer());result.cases.push('output-target-change-mid-delivery-interrupts');Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:token})));
responseProbe={kind:'native'};
const beforeCommit=(await (await native('/admin/state')).json()).catalog.namespaces;assert.ok(!beforeCommit.response_committed);
const generation=await native('/rest/namespaces.json');const catalogVersion=generation.headers.get('x-tastegeo-catalog-version');await generation.arrayBuffer();assert.ok(catalogVersion);
responseProbe={kind:'commit-overflow'};
const committed=await fetch(origin+'/api/tastegeo/catalog/namespaces',{method:'POST',headers:{origin,cookie:cookies.admin,'content-type':'application/json','x-tastegeo-connection':connection.id,'x-tastegeo-connection-version':connection.targetVersion,'x-tastegeo-catalog-version':catalogVersion},body:JSON.stringify({payload:{namespace:{prefix:'response_committed',uri:'urn:response:committed'}}})});
assert.equal(committed.status,502);await committed.arrayBuffer();assert.ok((await (await native('/admin/state')).json()).catalog.namespaces.response_committed);result.cases.push('output-oversized-write-reply-does-not-claim-rollback');responseProbe={kind:'native'};
// Real browser delivery fault injection exercises the browser-side cap independently.
const {chromium}=await import('../../../apps/admin/node_modules/playwright/index.mjs');const {boundTabHref}=await import('../../../apps/admin/lib/servers/tab-binding.ts');
outputBrowser=await chromium.launch({headless:true});const context=await outputBrowser.newContext({locale:'ko-KR'});const [cookieName,...cookieValue]=cookies.admin.split('=');await context.addCookies([{name:cookieName,value:cookieValue.join('='),url:origin,httpOnly:true,sameSite:'Strict'}]);const page=await context.newPage();const pageErrors=[];page.on('pageerror',e=>pageErrors.push(e.message));
await page.goto(origin+boundTabHref('/admin/system/security',connection.id,connection.targetVersion));await page.getByLabel('카탈로그 공개 모드',{exact:true}).filter({visible:true}).waitFor();
const browserFetch=()=>page.evaluate(async ({id,version})=>{const r=await fetch('/api/tastegeo/catalog/workspaces',{headers:{'x-tastegeo-connection':id,'x-tastegeo-connection-version':version}});return {status:r.status,body:await r.json()};},{id:connection.id,version:connection.targetVersion});
await page.route('**/api/tastegeo/catalog/workspaces',route=>route.fulfill({status:200,contentType:'application/json',body:Buffer.alloc(OUTPUT_MAX+1,32)}));
const browserLarge=await browserFetch();assert.equal(browserLarge.status,502);assert.equal(browserLarge.body.code,'UPSTREAM_RESPONSE_TOO_LARGE');result.cases.push('browser-delivery-oversize502-not-old-data');await page.unrouteAll();
await page.route('**/api/tastegeo/catalog/workspaces',route=>route.fulfill({status:500,contentType:'application/json',body:Buffer.alloc(65537,32)}));const browserError=await browserFetch();assert.equal(browserError.status,502);assert.equal(browserError.body.code,'UPSTREAM_RESPONSE_TOO_LARGE');result.cases.push('browser-error-body-bounded-before-log-clone');await page.unrouteAll();
let fulfill, browserObserved;const browserGate=new Promise(r=>fulfill=r), browserSeen=new Promise(r=>browserObserved=r);
await page.route('**/api/tastegeo/catalog/workspaces',async route=>{browserObserved();await browserGate;await route.fulfill({status:200,contentType:'application/json',body:'{"workspaces":{"workspace":[{"name":"OLD_PRIVATE_MARKER"}]}}'});});
const former=browserFetch();await browserSeen;Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:readerToken})));fulfill();const formerResponse=await former;assert.equal(formerResponse.status,409);assert.ok(!JSON.stringify(formerResponse.body).includes('OLD_PRIVATE_MARKER'));result.cases.push('browser-held-delivery-old-target409');assert.deepEqual(pageErrors,[]);await outputBrowser.close();outputBrowser=undefined;
Object.assign(connection,store.update(connection.id,connectionInputSchema.parse({...connection,secret:token})));
const {readdir}=await import('node:fs/promises');const spoolRoot=join(state,'tastegeo-response-spool');assert.deepEqual(await readdir(spoolRoot),[]);result.observations.outputSpool={namedDataFiles:0,bytesPerDocument:OUTPUT_MAX,downloadBytesCompared:20*1024*1024,concurrentDownloadLimit:4};
