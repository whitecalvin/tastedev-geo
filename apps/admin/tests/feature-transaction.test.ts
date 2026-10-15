import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { saveFeatureChanges } from '../lib/tastegeo/feature-transaction';
import { featureLockXml, transactionXml, type Change, type FeatureSchema } from '../lib/tastegeo/feature-edit';

const schema: FeatureSchema = { namespace: 'urn:edit', typeName: 'features', geometry: null, fields: [{ name: 'name', type: 'string', nillable: false, required: true }] };
const original = { id: 'features.1', geometry: null, properties: { name: 'original' } };
const changes: Change[] = [{ kind: 'update', id: original.id, original, properties: { name: 'edited' } }];
const lock = '<wfs:LockFeatureResponse lockId="owned-lease"><wfs:FeaturesLocked/></wfs:LockFeatureResponse>';
const success = '<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalUpdated>1</wfs:totalUpdated></wfs:TransactionSummary></wfs:TransactionResponse>';
const features = (name = 'original') => JSON.stringify({ features: [{ ...original, properties: { name } }] });
const response = (text: string) => new Response(text);

describe('protected feature save', () => {
  it('rejects invalid IDs and geometry as input errors before acquiring a lease', async () => {
    let calls = 0;
    const request = async () => { calls++; return response(success); };
    const badId = await saveFeatureChanges(schema, 'edit:features', [{ ...changes[0], id: 'bad"/>' }], request);
    assert.equal('status' in badId && badId.status, 400);
    const spatial: FeatureSchema = { ...schema, geometry: { name: 'geom', kind: 'Point' } };
    const badGeometry = await saveFeatureChanges(spatial, 'edit:features', [{ kind: 'insert', id: 'new-1', properties: { name: 'new' }, geometry: { type: 'Point', coordinates: null } }], request);
    assert.equal('status' in badGeometry && badGeometry.status, 400); assert.equal(calls, 0);
  });
  it('locks before comparing and carries the lease to the single transaction', async () => {
    const calls: (string | URLSearchParams)[] = [];
    const result = await saveFeatureChanges(schema, 'edit:features', changes, async (input) => {
      calls.push(input);
      return response(calls.length === 1 ? lock : calls.length === 2 ? features() : success);
    });
    assert.equal('updated' in result && result.updated, 1);
    assert.equal(calls.length, 3);
    assert.match(String(calls[0]), /LockFeature/);
    assert.equal((calls[1] as URLSearchParams).get('SRSNAME'), 'EPSG:3857');
    assert.match(String(calls[2]), /lockId="owned-lease" releaseAction="ALL"/);
  });
  it('rejects a changed original without writing and releases its lease', async () => {
    const calls: (string | URLSearchParams)[] = [];
    const result = await saveFeatureChanges(schema, 'edit:features', changes, async (input) => {
      calls.push(input); return response(calls.length === 1 ? lock : calls.length === 2 ? features('winner') : success);
    });
    assert.equal('code' in result && result.code, 'FEATURE_CONFLICT');
    assert.deepEqual('details' in result && result.details, ['features.1']);
    assert.equal(calls.length, 3);
    assert.doesNotMatch(String(calls[2]), /<wfs:Update/);
  });
  it('explicit overwrite still acquires the lease', async () => {
    const calls: (string | URLSearchParams)[] = [];
    const result = await saveFeatureChanges(schema, 'edit:features', changes, async (input) => {
      calls.push(input); return response(calls.length === 1 ? lock : calls.length === 2 ? features('winner') : success);
    }, true);
    assert.equal('updated' in result && result.updated, 1);
    assert.match(String(calls[0]), /LockFeature/);
  });
  it('overwrite cannot turn a deleted target into a partial batch success', async () => {
    let calls = 0;
    const result = await saveFeatureChanges(schema, 'edit:features', changes, async () => response(++calls === 1 ? lock : calls === 2 ? '{"features":[]}' : success), true);
    assert.equal('code' in result && result.code, 'FEATURE_CONFLICT');
    assert.equal(calls, 3);
  });
  it('does not fall back to unlocked writes when locking is unsupported or malformed', async () => {
    for (const text of ['<ExceptionReport/>', '<wfs:LockFeatureResponse lockId="owned-lease">', '<wfs:LockFeatureResponse/>']) {
      let calls = 0;
      const result = await saveFeatureChanges(schema, 'edit:features', changes, async () => { calls++; return response(text); });
      assert.equal('code' in result && result.code, 'FEATURE_LOCK_FAILED'); assert.equal(calls, 1);
    }
  });
  it('releases after a failed transaction', async () => {
    const calls: (string | URLSearchParams)[] = [];
    const result = await saveFeatureChanges(schema, 'edit:features', changes, async (input) => {
      calls.push(input); return response(calls.length === 1 ? lock : calls.length === 2 ? features() : calls.length === 3 ? '<ExceptionReport><ExceptionText>constraint</ExceptionText></ExceptionReport>' : success);
    });
    assert.equal('code' in result && result.code, 'TRANSACTION_FAILED'); assert.equal(calls.length, 4);
    assert.doesNotMatch(String(calls[3]), /<wfs:Update/);
  });
  it('reports locking refusal without attempting an unprotected write', async () => {
    let calls = 0;
    const result = await saveFeatureChanges(schema, 'edit:features', changes, async () => { calls++; throw new Error('OperationNotSupported'); });
    assert.equal('code' in result && result.code, 'FEATURE_LOCK_FAILED'); assert.equal(calls, 1);
  });
  it('releases after an upstream requery exception', async () => {
    let calls = 0;
    await assert.rejects(saveFeatureChanges(schema, 'edit:features', changes, async () => {
      calls++; if (calls === 2) throw new Error('upstream unavailable'); return response(calls === 1 ? lock : success);
    }), /upstream unavailable/);
    assert.equal(calls, 3);
  });
  it('inserts need no existing-feature lease and XML identifiers remain validated', async () => {
    let calls = 0;
    const result = await saveFeatureChanges(schema, 'edit:features', [{ kind: 'insert', id: 'new-1', geometry: null, properties: { name: 'new' } }], async () => {
      calls++; return response(success.replace('totalUpdated', 'totalInserted').replace('totalUpdated', 'totalInserted'));
    });
    assert.equal('inserted' in result && result.inserted, 1); assert.equal(calls, 1);
    assert.throws(() => featureLockXml(schema, ['bad"/>']));
    assert.match(transactionXml(schema, [], 'lease"&'), /lockId="lease&quot;&amp;"/);
  });
});

describe('recoverable save result lookup', () => {
  it('returns committed results before taking a new lock or comparing changed source rows', async () => {
    let calls = 0;
    const result = await saveFeatureChanges(schema, 'edit:features', changes, async () => { calls++; throw new Error('must not mutate'); }, false, async () => response(success));
    assert.equal('updated' in result && result.updated, 1); assert.equal(calls, 0);
  });
  it('only an explicit pending response permits a new mutation', async () => {
    let calls = 0;
    const result = await saveFeatureChanges(schema, 'edit:features', changes, async () => { calls++; return response(calls === 1 ? lock : calls === 2 ? features() : success); }, false, async () => new Response(null, {status:202}));
    assert.equal('updated' in result && result.updated, 1); assert.equal(calls, 3);
  });
  it('does not write when receipt lookup is unavailable or unauthorized', async () => {
    for (const status of [403,404,409,503]) {
      let calls = 0;
      const result=await saveFeatureChanges(schema, 'edit:features', changes, async () => { calls++; return response(success); }, false, async () => new Response(null, {status}));
      assert.equal('status' in result && result.status,status===409?409:503);
      assert.equal('code' in result && result.code,status===409?'EDIT_GENERATION_MISMATCH':'EDIT_RESULT_UNAVAILABLE');
      assert.equal(calls, 0);
    }
  });
  it('rejects a truncated or wrong-count stored result without repeating the transaction', async () => {
    let calls=0;
    const result=await saveFeatureChanges(schema,'edit:features',changes,async()=>{calls++;return response(success);},false,async()=>response('<wfs:TransactionResponse/>'));
    assert.equal('status' in result && result.status,409);assert.equal(calls,0);
  });
});
