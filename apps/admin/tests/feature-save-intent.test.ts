import {describe,it} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,readFile,rm,writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {randomUUID} from 'node:crypto';
import {bindEditIntent,editIntentDirectory,EditIntentError,storeEditQuery,listEditQueries,readEditQuery} from '../lib/tastegeo/feature-save-intent';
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
