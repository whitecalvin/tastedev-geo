import assert from 'node:assert/strict';
import test from 'node:test';
import { encodeSldDraft, parseSldDraft, sldDraftKey, type SldDraft } from '../lib/sld-draft.ts';
import { PRIVATE_VALUE } from '../lib/catalog-draft.ts';

const draft: SldDraft = { owner: 'alice', serverId: 'native', route: '|/admin/catalog/styles/edit?name=roads', create: false, workspace: null, name: 'roads', text: '<SLD>draft</SLD>', baseline: '<SLD>original</SLD>', version: 'incarnation:7' };
test('SLD recovery retains original baseline/version and validates exact owner/server/route/mode', () => {
  const encoded = encodeSldDraft(draft);
  assert.deepEqual(parseSldDraft(encoded, draft), draft);
  for (const delta of [{ owner: 'bob' }, { serverId: 'other' }, { route: 'another-style' }, { create: true }]) {
    const scope = { owner: draft.owner, serverId: draft.serverId, route: draft.route, create: draft.create, ...delta };
    assert.equal(parseSldDraft(encoded, scope), null);
    assert.notEqual(sldDraftKey(scope), sldDraftKey(draft));
  }
});
test('SLD draft parsing rejects legacy/raw, malformed and incomplete values', () => {
  for (const value of ['<SLD/>', '{}', 'null', JSON.stringify({ ...draft, baseline: null }), JSON.stringify({ ...draft, version: 7 })]) assert.equal(parseSldDraft(value, draft), null);
});
test('SLD persistent copy removes recognizable private content and enforces storage budget', () => {
  const privateDraft = { ...draft, text: '<SLD><OnlineResource href="https://user:password@example.invalid/style"/></SLD>', baseline: '<SLD><password>hidden</password></SLD>' };
  const encoded = encodeSldDraft(privateDraft);
  assert(!encoded.includes('hidden')); assert(!encoded.includes('user:password'));
  assert.equal(parseSldDraft(encoded, draft)?.text, PRIVATE_VALUE);
  assert(privateDraft.text.includes('user:password'));
  assert.throws(() => encodeSldDraft({ ...draft, text: 'a'.repeat(200_001) }), /보관 한도/);
});
