import {describe,it} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,readFile,rm,writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {createHash,randomUUID} from 'node:crypto';
import {bindEditIntent,editIntentDirectory,EditIntentError,storeEditQuery,listEditQueries,readEditQuery,restoreEditRequest,nativeEditKey} from '../lib/tastegeo/feature-save-intent';
const binding={owner:'account',target:'connection',digest:'request',generation:'11111111-1111-4111-8111-111111111111'};
describe('durable edit intent admission',()=>{
  it('preserves the first complete binding across concurrent retries and process-level reloads',async()=>{
    const dir=await mkdtemp(join(tmpdir(),'edit-intent-')),key=randomUUID();
    try { await Promise.all(Array.from({length:8},()=>bindEditIntent(dir,key,binding)));const before=await readFile(join(dir,key+'.json'),'utf8');await bindEditIntent(dir,key,JSON.parse(before));assert.equal(await readFile(join(dir,key+'.json'),'utf8'),before); }
    finally { await rm(dir,{recursive:true}); }
  });
  it('refuses another account or changed target/body without overwriting the first binding',async()=>{
    const dir=await mkdtemp(join(tmpdir(),'edit-intent-')),key=randomUUID();
    try { await bindEditIntent(dir,key,binding);const before=await readFile(join(dir,key+'.json'),'utf8');for(const [change,status]of [[{owner:'other'},404],[{target:'other'},409],[{digest:'other'},409]] as const)await assert.rejects(bindEditIntent(dir,key,{...binding,...change}),e=>e instanceof EditIntentError&&e.status===status);assert.equal(await readFile(join(dir,key+'.json'),'utf8'),before); }
    finally { await rm(dir,{recursive:true}); }
  });
  it('requires an explicit absolute storage contract',async()=>{
    assert.throws(()=>editIntentDirectory({}),EditIntentError);assert.throws(()=>editIntentDirectory({TASTEGEO_ADMIN_EDIT_OPERATIONS_DIR:'relative'}),EditIntentError);await assert.rejects(bindEditIntent('relative','bad',binding),EditIntentError);
  });
});

describe('server-backed original edit restoration',()=>{
  const originalRequest=()=>({layer:'qa:points',changes:[{kind:'update',id:'points.서울 ,/&.7',original:{id:'points.서울 ,/&.7',geometry:null,properties:{label:'before',large:'9007199254740993'}},properties:{label:'after'}}],overwrite:false});
  function savedQuery() {
    const request=originalRequest();
    return {...binding,digest:createHash('sha256').update(JSON.stringify([request.layer,request.changes,request.overwrite])).digest('hex'),layer:request.layer,request:JSON.stringify(request),xml:'<Transaction/>',createdAt:new Date().toISOString()};
  }
  it('restores the exact original changes after a file reload without a browser pointer or new key',async()=>{
    const dir=await mkdtemp(join(tmpdir(),'edit-restore-')),key=randomUUID(),query=savedQuery();
    try {
      await storeEditQuery(dir,key,query);
      const durable=await readEditQuery(dir,key,binding.owner,binding.target);
      assert.deepEqual(restoreEditRequest(durable,'unconfirmed'),{changes:originalRequest().changes,overwrite:false});
      assert.equal(durable.request,query.request);
      const list=await listEditQueries(dir,binding.owner,binding.target);
      assert.equal(list.operations[0].key,key);
      assert(!('request' in list.operations[0]));
      await assert.rejects(readEditQuery(dir,key,'other',binding.target),e=>e instanceof EditIntentError&&e.status===404);
      await assert.rejects(readEditQuery(dir,key,binding.owner,'other'),e=>e instanceof EditIntentError&&e.status===404);
    } finally {await rm(dir,{recursive:true});}
  });
  it('never restores completed, unavailable, generation-blocked or legacy lookup-only records',()=>{
    const query=savedQuery();
    for(const state of ['completed','blocked','unavailable']) assert.throws(()=>restoreEditRequest(query,state),e=>e instanceof EditIntentError&&e.status===409);
    const legacy={...query,request:undefined};
    assert.throws(()=>restoreEditRequest(legacy,'unconfirmed'),e=>e instanceof EditIntentError&&e.status===409);
  });
  it('detects changed original baselines, overwrite flags, targets and malformed durable requests',()=>{
    const query=savedQuery();
    for(const request of ['null','{',JSON.stringify({...originalRequest(),overwrite:true}),JSON.stringify({...originalRequest(),layer:'qa:other'}),JSON.stringify({...originalRequest(),changes:[]})]) {
      assert.throws(()=>restoreEditRequest({...query,request},'unconfirmed'),e=>e instanceof EditIntentError&&e.status===503);
    }
  });
  it('does not overwrite legacy evidence or admit an oversized recovery request',async()=>{
    const dir=await mkdtemp(join(tmpdir(),'edit-restore-')),key=randomUUID(),query=savedQuery();
    try {
      const legacy={...query,request:undefined};
      await storeEditQuery(dir,key,legacy);
      const before=await readFile(join(dir,key+'.query.json'),'utf8');
      await storeEditQuery(dir,key,query);
      assert.equal(await readFile(join(dir,key+'.query.json'),'utf8'),before);
      assert.equal((await readEditQuery(dir,key,binding.owner,binding.target)).request,undefined);
      await assert.rejects(storeEditQuery(dir,randomUUID(),{...query,request:'x'.repeat(2_097_153)}),e=>e instanceof EditIntentError&&e.status===400);
    } finally {await rm(dir,{recursive:true});}
  });
});

describe('restore fencing and private operation inspection',()=>{
  it('refuses generation replacement and legacy admission without changing bytes',async()=>{
    const dir=await mkdtemp(join(tmpdir(),'edit-fence-')),key=randomUUID();
    try {await bindEditIntent(dir,key,binding);const before=await readFile(join(dir,key+'.json'),'utf8');await assert.rejects(bindEditIntent(dir,key,{...binding,generation:randomUUID()}),e=>e instanceof EditIntentError&&e.status===409);assert.equal(await readFile(join(dir,key+'.json'),'utf8'),before);await writeFile(join(dir,key+'.json'),JSON.stringify({owner:binding.owner,target:binding.target,digest:binding.digest}));await assert.rejects(bindEditIntent(dir,key,binding),e=>e instanceof EditIntentError&&e.status===409);}
    finally {await rm(dir,{recursive:true});}
  });
  it('lists and reads only this account and target without exposing XML in the list',async()=>{
    const dir=await mkdtemp(join(tmpdir(),'edit-query-')),key=randomUUID(),query={...binding,layer:'qa:points',xml:'<Transaction/>',createdAt:new Date().toISOString()};
    try {await storeEditQuery(dir,key,query);assert.equal((await listEditQueries(dir,'other',binding.target)).operations.length,0);assert.equal((await listEditQueries(dir,binding.owner,'other')).operations.length,0);const list=await listEditQueries(dir,binding.owner,binding.target);assert.equal(list.operations[0].key,key);assert(!('xml' in list.operations[0]));assert.equal((await readEditQuery(dir,key,binding.owner,binding.target)).xml,query.xml);await assert.rejects(readEditQuery(dir,key,'other',binding.target),e=>e instanceof EditIntentError&&e.status===404);await assert.rejects(storeEditQuery(dir,key,{...query,xml:'changed'}));}
    finally {await rm(dir,{recursive:true});}
  });
});


describe('versioned native target admission',()=>{
  it('keeps the original namespace through concurrent reload and refuses retargeting',async()=>{
    const dir=await mkdtemp(join(tmpdir(),'edit-v2-')),key=randomUUID(),nativeTarget='a'.repeat(64);
    try {
      const original=await bindEditIntent(dir,key,{...binding,nativeTarget});
      assert.equal(nativeEditKey(key,original.nativeTarget),`v2.${nativeTarget}.${key}`);
      await Promise.all(Array.from({length:4},()=>bindEditIntent(dir,key,{...binding,nativeTarget})));
      await assert.rejects(bindEditIntent(dir,key,{...binding,nativeTarget:'b'.repeat(64)}),e=>e instanceof EditIntentError&&e.status===409);
      await assert.rejects(bindEditIntent(dir,key,{...binding,nativeTarget,owner:'other'}),e=>e instanceof EditIntentError&&e.status===404);
    } finally {await rm(dir,{recursive:true});}
  });
  it('does not migrate an existing UUID key into a new namespace on retry',async()=>{
    const dir=await mkdtemp(join(tmpdir(),'edit-v1-')),key=randomUUID();
    try {
      await bindEditIntent(dir,key,binding);
      const original=await bindEditIntent(dir,key,{...binding,nativeTarget:'a'.repeat(64)});
      assert.equal(nativeEditKey(key,original.nativeTarget),key);
      assert.throws(()=>nativeEditKey(key,'bad'),EditIntentError);
    } finally {await rm(dir,{recursive:true});}
  });
});
