import assert from 'node:assert/strict';
import { test } from 'node:test';
import { publicationRecovery } from '../lib/help/publication-recovery';
import { publicationSteps, type PublicationRecord } from '../lib/help/publication';
const pending: Pick<PublicationRecord, 'steps'> = { steps: { workspace: { state: 'pending', operationKey: 'original-key' } } };
test('unknown, inaccessible and unavailable results block execution instead of proving absence', () => {
  for (const status of [0, 401, 403, 429, 500, 503]) assert.equal(publicationRecovery(pending, { workspace: { status, found: false } }).blocked, true);
  assert.equal(publicationRecovery(pending, {}).state, 'unavailable');
});
test('definite missing and committed results retain the original-key recovery action', () => {
  const missing = publicationRecovery(pending, { workspace: { status: 404, found: false } });
  assert.equal(missing.state, 'receipt_missing'); assert.equal(missing.blocked, false); assert(missing.action.includes('같은 키'));
  const applied = publicationRecovery(pending, { workspace: { status: 201, found: true } });
  assert.equal(applied.state, 'applied'); assert.equal(applied.blocked, false);
  assert.equal(publicationRecovery(pending, { workspace: { status: 409, found: false } }).state, 'conflict');
});
test('ready and completed phases are distinguished without inventing a write receipt for verification', () => {
  assert.equal(publicationRecovery({ steps: {} }, {}).state, 'ready');
  const steps = Object.fromEntries(publicationSteps.map(step => [step, { state: 'done' as const }]));
  assert.equal(publicationRecovery({ steps }, {}).state, 'complete');
});
