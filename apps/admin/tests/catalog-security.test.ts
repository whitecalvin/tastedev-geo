import assert from 'node:assert/strict';
import { test } from 'node:test';
import { requiredRole, roleAtLeast } from '../lib/auth/roles';
import { stateRestoreMode } from '../lib/tastegeo/state-restore';

test('backup exports and security administration never borrow the configured upstream administrator for a lower role', () => {
  for (const path of ['/api/tastegeo/state', '/api/tastegeo/security/jwt', '/api/tastegeo/security/jwt/test', '/api/tastegeo/security/directory', '/api/tastegeo/security/layer-rules', '/api/tastegeo/security/catalog-mode', '/api/tastegeo/system/security', '/api/tastegeo/system/roles']) {
    for (const method of ['GET', 'HEAD', 'POST', 'PUT', 'DELETE', 'PATCH']) {
      const needed = requiredRole(method, path);
      assert.equal(needed, 'admin', `${method} ${path}`);
      assert.equal(roleAtLeast('viewer', needed), false);
      assert.equal(roleAtLeast('editor', needed), false);
    }
  }
});

test('execution and authorization use the same decoded and unambiguous restore mode', () => {
  assert.equal(stateRestoreMode(''), 'restore');
  assert.equal(stateRestoreMode('?dryRun=false'), 'restore');
  for (const search of ['?dryRun=true', '?dryRun=%74rue', '?%64ryRun=true']) assert.equal(stateRestoreMode(search), 'check');
  for (const search of ['?dryRun=false&dryRun=true', '?dryRun=true&dryRun=false', '?dryRun=true&dryRun=true', '?dryRun=1', '?dryRun=', '?dryRun=TRUE']) assert.equal(stateRestoreMode(search), 'invalid');
});

test('encoded security aliases cannot fall through to a lower role', () => {
  for (const path of ['/api/tastegeo/system/%73ecurity', '/api/tastegeo/system/%72oles', '/api/tastegeo/%73ecurity/catalog-mode', '/api/tastegeo/%73tate', '/api/tastegeo/system/%FF']) {
    for (const method of ['GET', 'PUT']) assert.equal(requiredRole(method, path), 'admin');
  }
  assert.equal(requiredRole('GET', '/api/tastegeo/catalog/workspaces/ne%3Acountries'), 'viewer');
});

test('only one canonical POST dry-run flag may lower restore permissions', () => {
  for (const search of ['', '?dryRun=false', '?dryRun=false&dryRun=true', '?dryRun=true&dryRun=false', '?dryRun=true&dryRun=true', '?dryRun=1', '?dryRun=', '?dryRun=TRUE', '?dryRun=%74rue&%64ryRun=false']) {
    assert.equal(requiredRole('POST', '/api/tastegeo/state', search), 'admin', search);
  }
  for (const search of ['?dryRun=true', '?dryRun=%74rue', '?%64ryRun=true', '?other=value&dryRun=true']) {
    assert.equal(requiredRole('POST', '/api/tastegeo/state', search), 'editor', search);
  }
  for (const method of ['GET', 'HEAD', 'PUT', 'DELETE', 'PATCH']) {
    assert.equal(requiredRole(method, '/api/tastegeo/state', '?dryRun=true'), 'admin');
  }
  assert.equal(requiredRole('GET', '/api/tastegeo/catalog/workspaces'), 'viewer');
  assert.equal(requiredRole('POST', '/api/tastegeo/catalog/workspaces'), 'editor');
  assert.equal(requiredRole('PUT', '/api/tastegeo/catalog/namespaces/contract'), 'editor');
  assert.equal(requiredRole('POST', '/api/servers/select'), 'viewer');
});
