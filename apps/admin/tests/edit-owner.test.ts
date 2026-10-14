import assert from 'node:assert/strict';
import { it } from 'node:test';
import { draftOwner } from '@/lib/auth/draft-owner';
import { editStorageKey, isEditFieldKey } from '@/lib/edit-storage';

it('keeps renewal stable while separating users and identity providers', () => {
  assert.equal(draftOwner('oidc:alice', 'https://idp-a'), draftOwner('oidc:alice', 'https://idp-a'));
  assert.notEqual(draftOwner('oidc:alice', 'https://idp-a'), draftOwner('oidc:bob', 'https://idp-a'));
  assert.notEqual(draftOwner('oidc:alice', 'https://idp-a'), draftOwner('oidc:alice', 'https://idp-b'));
  assert.equal(draftOwner('user:alice', 'https://idp-a'), draftOwner('user:alice', 'https://idp-b'));
});

it('explicit field discard is confined to the authenticated account, tab and selected conflicts', () => {
  const key = editStorageKey('alice', 'server|layer', 'layerDetail.attributes.features.1');
  assert(isEditFieldKey(key, 'alice', 'server|layer'));
  assert(isEditFieldKey(key, 'alice', 'server|layer', ['features.1']));
  assert(!isEditFieldKey(key, 'bob', 'server|layer'));
  assert(!isEditFieldKey(key, 'alice', 'other|layer'));
  assert(!isEditFieldKey(key, 'alice', 'server|layer', ['features.2']));
  assert(!isEditFieldKey(editStorageKey('alice', 'server|layer', 'layerDetail.edit'), 'alice', 'server|layer'));
  assert(!isEditFieldKey('tastegeo-admin.edit:{broken', 'alice', 'server|layer'));
});

it('isolates account, connection, layer and form state without ambiguous delimiters', () => {
  const a = editStorageKey('alice', 'server|layer-a', 'changes');
  for (const key of [editStorageKey('bob', 'server|layer-a', 'changes'), editStorageKey('alice', 'other|layer-a', 'changes'), editStorageKey('alice', 'server|layer-b', 'changes'), editStorageKey('alice', 'server|layer-a', 'fields')]) assert.notEqual(a, key);
  assert.notEqual(editStorageKey('a|b', 'c', 'd'), editStorageKey('a', 'b|c', 'd'));
  assert(!a.startsWith('tastegeo-admin.tab:'));
});
