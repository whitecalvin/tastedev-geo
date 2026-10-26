import assert from 'node:assert/strict';
import { test } from 'node:test';
import { revalidateResponse } from '../lib/servers/response-version';
test('target validation runs after the final response byte and rejects an old body', async () => {
 let stream!: ReadableStreamDefaultController<Uint8Array>, checked = false, changed = false;
 const response = new Response(new ReadableStream({ start(controller) { stream = controller; controller.enqueue(new TextEncoder().encode('{"old":')); } }));
 const result = revalidateResponse(response, async () => { checked = true; return changed ? Response.json({code:'CONNECTION_VERSION_CHANGED'}, {status:409}) : null; });
 await new Promise(resolve => setTimeout(resolve, 10)); assert.equal(checked, false);
 changed = true; stream.enqueue(new TextEncoder().encode('true}')); stream.close();
 const actual = await result; assert.equal(actual.status,409); assert.deepEqual(await actual.json(),{code:'CONNECTION_VERSION_CHANGED'});
});
test('accepted bodies preserve bytes status headers and null-body semantics', async () => {
 const actual=await revalidateResponse(new Response('kept',{status:201,headers:{etag:'"v1"'}}),async()=>null);
 assert.equal(actual.status,201);assert.equal(actual.headers.get('etag'),'"v1"');assert.equal(await actual.text(),'kept');
 const empty=await revalidateResponse(new Response(null,{status:204}),async()=>null);assert.equal(empty.status,204);assert.equal(empty.body,null);
});
