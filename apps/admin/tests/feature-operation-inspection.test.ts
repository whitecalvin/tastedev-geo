import {it} from 'node:test';
import assert from 'node:assert/strict';
import {inspectFeatureOperation} from '../lib/tastegeo/feature-transaction';
it('maps thrown HTTP409 to blocked and other lookup failures to unavailable',async()=>{
  for(const status of [409,403,404,503]) {let calls=0;const result=await inspectFeatureOperation(async()=>{calls++;throw {body:{status}};});assert.equal(result.state,status===409?'blocked':'unavailable');assert.equal(calls,1);assert(!('result' in result));}
});
it('a missing result stays unconfirmed without any execute callback or retry',async()=>{
  let calls=0;const result=await inspectFeatureOperation(async()=>{calls++;return new Response(null,{status:202});});assert.equal(result.state,'unconfirmed');assert.equal(calls,1);assert.equal((await inspectFeatureOperation(async()=>new Response('truncated'))).state,'unavailable');
});
