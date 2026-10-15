import {describe,it} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,readFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {randomUUID} from 'node:crypto';
import {bindEditIntent,editIntentDirectory,EditIntentError} from '../lib/tastegeo/feature-save-intent';
const binding={owner:'account',target:'connection',digest:'request'};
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
