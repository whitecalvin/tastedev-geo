import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { featureQueryXml, validFeatureId, parseTransactionResponse } from '../lib/tastegeo/feature-edit';

describe('literal feature identity transport', () => {
  it('keeps Unicode, comma and URI punctuation in one escaped XML identity', () => {
    const id = 'assets.서울 a,b/c?d#e&f"g.7';
    const xml = featureQueryXml('qa:assets', [id], 1, 'EPSG:3857', 'urn:qa');
    assert.equal((xml.match(/<fes:ResourceId /g) ?? []).length, 1);
    assert.match(xml, /rid="assets\.서울 a,b\/c\?d#e&amp;f&quot;g\.7"/);
    assert.match(xml, /xmlns:f="urn:qa"/);
    assert.match(xml, /typeNames="f:assets"/);
  });
  it('rejects URI aliases, controls and excess UTF-8 bytes before requests', () => {
    for (const id of ['a+b.7', 'a%20b.7', 'a\t.7', 'a\0.7', '../secret', 'roads./secret', '\ud800', '가'.repeat(171)]) {
      assert.equal(validFeatureId(id), false);
      assert.throws(() => featureQueryXml('qa:assets', [id]));
    }
    assert.equal(validFeatureId('가'.repeat(170)), true);
    assert.throws(() => featureQueryXml('qa:assets', Array(201).fill('assets.1')));
  });
});

it('decodes inserted FID XML entities once for subsequent save recovery', () => {
  const response = (id: string) => `<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalInserted>1</wfs:totalInserted></wfs:TransactionSummary><wfs:InsertResults><wfs:Feature><fes:ResourceId rid="${id}"/></wfs:Feature></wfs:InsertResults></wfs:TransactionResponse>`;
  const result = parseTransactionResponse(response('assets.&#xC11C;&#xC6B8; a,b&amp;&quot;.7'));
  assert.deepEqual('insertedIds' in result && result.insertedIds, ['assets.서울 a,b&".7']);
  assert.deepEqual('insertedIds' in parseTransactionResponse(response('assets.a&amp;lt;b.7')) && (parseTransactionResponse(response('assets.a&amp;lt;b.7')) as {insertedIds:string[]}).insertedIds, ['assets.a&lt;b.7']);
  for (const bad of ['assets.a%20b.7', 'assets.&#0;.7', 'assets.&unknown;.7']) assert.ok('error' in parseTransactionResponse(response(bad)));
});
