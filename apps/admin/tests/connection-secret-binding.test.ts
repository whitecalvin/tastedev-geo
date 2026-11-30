import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { connectionInputSchema, connectionInputSecret, serverStore } from '../lib/servers/connections';

test('hidden credentials remain bound to destination, kind and Basic identity', () => {
  const directory = mkdtempSync(join(tmpdir(), 'geo-secret-binding-'));
  try {
    const file = join(directory, 'servers.json');
    const store = serverStore({ path: file, sessionSecret: 'fixture-session-key-with-at-least-32-characters' });
    for (const authMode of ['basic', 'bearer'] as const) {
      const input = connectionInputSchema.parse({ name: authMode, kind: 'geoserver', baseUrl: 'https://trusted.invalid/geoserver', authMode, username: 'fixture', secret: 'synthetic-secret' });
      const saved = store.add(input);
      const blank = { ...input, secret: '' };
      assert.equal(connectionInputSecret({ ...blank, baseUrl: input.baseUrl + '/', timeoutMs: 5000 }, saved), input.secret);
      const changes = [
        { baseUrl: 'https://other.invalid/geoserver' }, { baseUrl: 'http://trusted.invalid/geoserver' },
        { baseUrl: 'https://trusted.invalid:8443/geoserver' }, { baseUrl: 'https://trusted.invalid/other' },
        { kind: 'tastegeo' as const }, ...(authMode === 'basic' ? [{ username: 'another-user' }] : []),
      ];
      for (const change of changes) {
        const before = readFileSync(file);
        const changed = { ...blank, ...change };
        assert.throws(() => connectionInputSecret(changed, saved), { code: 'CONNECTION_CREDENTIAL_REENTRY_REQUIRED' });
        assert.throws(() => store.update(saved.id, changed, saved.revision), { code: 'CONNECTION_CREDENTIAL_REENTRY_REQUIRED' });
        assert.deepEqual(readFileSync(file), before);
        assert.equal(connectionInputSecret({ ...changed, secret: 'explicit-new-secret' }, saved), 'explicit-new-secret');
      }
      const renamed = store.update(saved.id, { ...blank, name: `${authMode}-renamed` }, saved.revision);
      assert.equal(renamed.secret, input.secret);
      const updated = store.update(saved.id, { ...blank, name: renamed.name, baseUrl: 'https://other.invalid/geoserver', secret: 'explicit-new-secret' }, renamed.revision);
      assert.equal(updated.secret, 'explicit-new-secret');
    }
  } finally { rmSync(directory, { recursive: true, force: true }); }
});
