import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { conflictingIds, parseTransactionResponse, transactionResultProblem, type EditFeature } from '@/lib/tastegeo/feature-edit';

describe('feature editing save and concurrent changes', () => {
  it('accepts omitted zero totals but checks that every requested edit was saved', () => {
    const original: EditFeature = { id: 'roads.1', geometry: null, properties: { name: 'A' } };
    const changes = [{ kind: 'update' as const, id: original.id, original, properties: { name: 'B' } }];
    const result = parseTransactionResponse('<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalUpdated>1</wfs:totalUpdated></wfs:TransactionSummary></wfs:TransactionResponse>');
    assert.ok(!('error' in result));
    assert.equal(transactionResultProblem(changes, result), null);
    assert.ok(transactionResultProblem(changes, { inserted: 0, updated: 0, deleted: 0, insertedIds: [] }));
    assert.ok(transactionResultProblem([...changes, { ...changes[0], id: 'roads.2' }], result));
  });
  it('does not accept a truncated or unrelated transaction response as a saved edit', () => {
    for (const xml of [
      '<wfs:TransactionResponse/>',
      '<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalInserted>1</wfs:totalInserted>',
      '<html>TransactionResponse</html>',
      '<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalInserted>bad</wfs:totalInserted><wfs:totalUpdated>0</wfs:totalUpdated><wfs:totalDeleted>0</wfs:totalDeleted></wfs:TransactionSummary></wfs:TransactionResponse>',
    ]) assert.ok('error' in parseTransactionResponse(xml), xml);
  });

  it('does not accept unsafe counts or duplicate totals', () => {
    for (const count of ['9007199254740992', '-1', '1.5']) {
      assert.ok('error' in parseTransactionResponse(`<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalInserted>${count}</wfs:totalInserted><wfs:totalUpdated>0</wfs:totalUpdated><wfs:totalDeleted>0</wfs:totalDeleted></wfs:TransactionSummary></wfs:TransactionResponse>`));
    }
    assert.ok('error' in parseTransactionResponse('<wfs:TransactionResponse><wfs:TransactionSummary><wfs:totalInserted>0</wfs:totalInserted><wfs:totalUpdated>1</wfs:totalUpdated><wfs:totalUpdated>2</wfs:totalUpdated><wfs:totalDeleted>0</wfs:totalDeleted></wfs:TransactionSummary></wfs:TransactionResponse>'));
  });

  it('detects a small numeric attribute change while tolerating map coordinate rounding', () => {
    const original: EditFeature = { id: 'roads.1', geometry: { type: 'Point', coordinates: [1, 2] }, properties: { survey: 1.0001, label: 'A' } };
    const update = { kind: 'update' as const, id: original.id, original, properties: { label: 'B' } };
    assert.deepEqual(conflictingIds([update], [{ ...original, properties: { ...original.properties, survey: 1.0002 } }]), ['roads.1']);
    assert.deepEqual(conflictingIds([update], [{ ...original, geometry: { type: 'Point', coordinates: [1.0001, 2] } }]), []);
    assert.deepEqual(conflictingIds([update], [{ ...original, properties: { label: 'A', survey: 1.0001 } }]), []);
  });
});
