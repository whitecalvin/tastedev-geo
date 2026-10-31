import assert from 'node:assert/strict';
import { test } from 'node:test';
import { browserResponseLimit, revalidateResponse, ResponseReadError } from '../lib/servers/response-version';
test('target validation runs after the final response byte and rejects an old body', async () => {
 let stream!: ReadableStreamDefaultController<Uint8Array>, checked = false, changed = false;
 const response = new Response(new ReadableStream({ start(controller) { stream = controller; controller.enqueue(new TextEncoder().encode('{"old":')); } }));
 const result = revalidateResponse(response, async () => { checked = true; return changed ? Response.json({code:'CONNECTION_VERSION_CHANGED'}, {status:409}) : null; });
 await new Promise(resolve => setTimeout(resolve, 10)); assert.equal(checked, false);
 changed = true; stream.enqueue(new TextEncoder().encode('true}')); stream.close();
 const actual = await result; assert.equal(actual.status,409); assert.deepEqual(await actual.json(),{code:'CONNECTION_VERSION_CHANGED'});
});

test('browser limits are tied to explicit local download paths, not MIME or upstream headers', () => {
 for (const path of ['/api/tastegeo/print','/api/tastegeo/features/download?format=shape-zip','/api/tastegeo/extract/task1','/api/tastegeo/tilepackages/a.mbtiles']) assert.equal(browserResponseLimit(path),512*1024*1024);
 for (const path of ['/api/tastegeo/catalog/layers','/api/tastegeo/tilepackages/jobs','/api/servers']) assert.equal(browserResponseLimit(path),16*1024*1024);
});

test('browser error capture is bounded before cloning diagnostic data', async () => {
 await assert.rejects(revalidateResponse(new Response('too large',{status:403}),async()=>null,{includeErrors:true,maxBytes:3}), (error: unknown)=>error instanceof ResponseReadError&&error.code==='UPSTREAM_RESPONSE_TOO_LARGE');
 const response=await revalidateResponse(new Response('{"code":"denied"}',{status:403}),async()=>null,{includeErrors:true});
 assert.equal(response.status,403);assert.deepEqual(await response.json(),{code:'denied'});
});
test('accepted bodies preserve bytes status headers and null-body semantics', async () => {
 const actual=await revalidateResponse(new Response('kept',{status:201,headers:{etag:'"v1"'}}),async()=>null);
 assert.equal(actual.status,201);assert.equal(actual.headers.get('etag'),'"v1"');assert.equal(await actual.text(),'kept');
 const empty=await revalidateResponse(new Response(null,{status:204}),async()=>null);assert.equal(empty.status,204);assert.equal(empty.body,null);
});


test('bodyless HTTP statuses discard interceptor streams and retain target validation', async () => {
 for (const status of [204,205,304]) {
  let cancelled=false, validated=false;
  const incoming=new Response(new ReadableStream({cancel(){cancelled=true;}}),{headers:{etag:'"retained"'}});
  Object.defineProperty(incoming,'status',{value:status});
  const result=await revalidateResponse(incoming,async()=>{validated=true;return null;},{includeErrors:true});
  assert.equal(cancelled,true);assert.equal(validated,true);assert.equal(result.status,status);
  assert.equal(result.body,null);assert.equal(result.headers.get('etag'),'"retained"');
 }
});

test('bodyless intercepted replies cannot bypass an EOF target rejection', async () => {
 const incoming=new Response(new ReadableStream({start(c){c.close();}}));
 Object.defineProperty(incoming,'status',{value:204});
 const result=await revalidateResponse(incoming,async()=>Response.json({code:'CONNECTION_VERSION_CHANGED'},{status:409}));
 assert.equal(result.status,409);assert.equal((await result.json()).code,'CONNECTION_VERSION_CHANGED');
});
