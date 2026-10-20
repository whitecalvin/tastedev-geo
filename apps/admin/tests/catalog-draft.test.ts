import assert from 'node:assert/strict';
import { test } from 'node:test';
import { sanitizeCatalogDraft, sanitizeCatalogText, PRIVATE_VALUE, hasPrivatePlaceholder, type CatalogEditor } from '@/lib/catalog-draft';
import { editStorageKey } from '@/lib/edit-storage';

test('draft storage separates accounts and cannot adopt legacy unowned editors', () => {
  const tab = 's|/admin/catalog/namespaces';
  assert.notEqual(editStorageKey('alice', tab, 'catalog.editor.v1'), editStorageKey('bob', tab, 'catalog.editor.v1'));
  assert.notEqual(editStorageKey('alice', tab, 'catalog.editor.v1'), `tastegeo-admin.tab:${tab}#resource.editor`);
});

test('persisted drafts redact structured private values while preserving live edits and version binding', () => {
  const editor: CatalogEditor = { mode: 'edit', name: 'roads', text: '{"password":"draft-private-canary","namespace":{"uri":"urn:changed"}}', baseline: '{"password":"old-private-canary"}', view: 'form', values: { apiKey: 'form-private-canary', uri: 'urn:changed' }, version: 'incarnation:7', serverId: 's', scope: { workspace: 'alpha' } };
  const stored = sanitizeCatalogDraft(editor)!;
  const text = JSON.stringify(stored);
  for (const secret of ['draft-private-canary', 'old-private-canary', 'form-private-canary']) assert(!text.includes(secret));
  assert(hasPrivatePlaceholder(stored));
  assert.equal(editor.values.apiKey, 'form-private-canary');
  assert.equal(stored.version, 'incarnation:7'); assert.deepEqual(stored.scope, { workspace: 'alpha' });
  assert(text.includes('urn:changed'));
});

test('incomplete JSON and credential addresses cannot leak private input into persisted text', () => {
  for (const text of ['{"password":"incomplete-private-canary', 'https://alice:address-private-canary@example.invalid/path', '<Password>xml-private-canary</Password>']) {
    assert.equal(sanitizeCatalogText(text), PRIVATE_VALUE);
  }
  assert.equal(sanitizeCatalogDraft(null), null);
  assert(!hasPrivatePlaceholder({ uri: 'urn:public' }));
});
