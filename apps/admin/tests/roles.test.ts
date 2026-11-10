import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, it } from 'node:test';
import { forbiddenMessage, requiredRole, roleAtLeast } from '@/lib/auth/roles';
import { addUser, readUsers, removeUser, toView, updateUser, usernameProblem, usersFilePath, writeUsers } from '@/lib/auth/users';
import { auditFilePath, describeRequest, DETAIL_MAX, readAudit, recordAudit, redactBody } from '@/lib/auth/audit';

const HASH = 'pbkdf2-sha256$210000$c2FsdA$aGFzaA';

describe('operator roles', () => {
  it('needs viewer to read, editor to change the catalog and admin for connections, control and accounts', () => {
    assert.equal(requiredRole('GET', '/api/tastegeo/catalog/layers'), 'viewer');
    assert.equal(requiredRole('PUT', '/api/tastegeo/catalog/layers/roads'), 'editor');
    assert.equal(requiredRole('POST', '/api/tastegeo/catalog/file-preparation'), 'admin');
    assert.equal(requiredRole('POST', '/api/tastegeo/catalog/file%2Dpreparation'), 'admin');
    assert.equal(requiredRole('POST', '/api/tastegeo/gwc/seed/demo:roads.json'), 'editor');
    assert.equal(requiredRole('GET', '/api/alerts'), 'viewer');
    assert.equal(requiredRole('PUT', '/api/alerts'), 'admin');
    assert.equal(requiredRole('POST', '/api/alerts/test'), 'admin');
    assert.equal(requiredRole('PUT', '/api/tastegeo/services/wms'), 'editor');
    assert.equal(requiredRole('POST', '/api/servers'), 'admin');
    assert.equal(requiredRole('PUT', '/api/servers/abc'), 'admin');
    assert.equal(requiredRole('POST', '/api/servers/abc/copy'), 'admin');
    assert.equal(requiredRole('POST', '/api/servers/test'), 'admin');
    assert.equal(requiredRole('POST', '/api/servers/select'), 'viewer');
    assert.equal(requiredRole('POST', '/api/system/service'), 'admin');
    assert.equal(requiredRole('POST', '/api/tastegeo/system/operations'), 'admin');
    assert.equal(requiredRole('POST', '/api/tastegeo/state'), 'admin');
    assert.equal(requiredRole('POST', '/api/tastegeo/state', '?dryRun=true'), 'editor');
    assert.equal(requiredRole('POST', '/api/tastegeo/migration/report'), 'viewer');
    assert.equal(requiredRole('GET', '/api/users'), 'admin');
    assert.equal(requiredRole('GET', '/api/audit'), 'admin');
    assert.ok(roleAtLeast('admin', 'editor') && roleAtLeast('editor', 'editor') && !roleAtLeast('viewer', 'editor'));
    assert.match(forbiddenMessage('viewer', 'editor'), /읽기 전용 계정은 .*편집자 이상/);
  });
});

describe('operator accounts', () => {
  it('stores accounts next to the credentials file and rejects clashing names', () => {
    assert.equal(usersFilePath({ TASTEGEO_ADMIN_CREDENTIALS_FILE: '/var/lib/tastegeo/admin/credentials' }), join('/var/lib/tastegeo/admin', 'users.json'));
    assert.equal(usersFilePath({ TASTEGEO_ADMIN_USERS_FILE: '/x/users.json', TASTEGEO_ADMIN_CREDENTIALS_FILE: '/y/c' }), '/x/users.json');
    assert.equal(usersFilePath({}), null);

    const directory = mkdtempSync(join(tmpdir(), 'tastegeo-users-'));
    try {
      const path = join(directory, 'users.json');
      assert.deepEqual(readUsers(path), []);
      let users = addUser([], { username: 'kim', displayName: '김', role: 'viewer', passwordHash: HASH }, 'admin');
      users = addUser(users, { username: 'lee', displayName: '', role: 'editor', passwordHash: HASH }, 'admin');
      assert.equal(users[1].displayName, 'lee');
      assert.throws(() => addUser(users, { username: 'KIM', displayName: '', role: 'viewer', passwordHash: HASH }, 'admin'), /같은 이름/);
      assert.ok(usernameProblem('Admin', users, 'admin'));
      assert.ok(usernameProblem('a b', users, 'admin'));
      writeUsers(path, users);
      if (process.platform !== 'win32') assert.equal(statSync(path).mode & 0o777, 0o600);
      const reread = readUsers(path);
      assert.equal(reread.length, 2);
      users = updateUser(reread, reread[0].id, { role: 'admin', disabled: true });
      assert.deepEqual([users[0].role, users[0].disabled], ['admin', true]);
      assert.ok(!('passwordHash' in toView(users[0])));
      users = removeUser(users, users[1].id);
      assert.equal(users.length, 1);
      assert.throws(() => removeUser(users, 'nobody'), /찾지 못했/);
      writeFileSync(path, '{"users":[{"id":"x","username":"bad name"}]}');
      assert.deepEqual(readUsers(path), []);
    } finally { rmSync(directory, { recursive: true, force: true }); }
  });
});

describe('audit trail', () => {
  it('keeps what was sent with secrets hidden and long bodies cut', () => {
    const body = redactBody(JSON.stringify({ username: 'kim', password: 'p@ss', nested: { bearerToken: 'x', note: 'ok' }, apiKeys: [] }));
    assert.deepEqual(JSON.parse(body), { username: 'kim', password: '***', nested: { bearerToken: '***', note: 'ok' }, apiKeys: '***' });
    assert.equal(redactBody('kill_all=all&token=abc'), 'kill_all=all&token=***');
    assert.equal(redactBody('<sld>x</sld>'), '<sld>x</sld>');
    assert.equal(redactBody('x'.repeat(DETAIL_MAX + 10)), '[body omitted: audit byte limit]');
    assert.equal(redactBody('{"password":"private","unfinished":'), '[body omitted: invalid JSON]');
  });

  it('appends JSONL, reads newest first and keeps secrets out of targets', () => {
    assert.equal(auditFilePath({ TASTEGEO_ADMIN_CREDENTIALS_FILE: '/a/credentials' }), join('/a', 'audit.jsonl'));
    assert.deepEqual(describeRequest('put', 'http://h/api/servers/x?token=abc&name=roads'), { action: 'PUT', target: '/api/servers/x?name=roads' });
    const directory = mkdtempSync(join(tmpdir(), 'tastegeo-audit-'));
    try {
      const path = join(directory, 'audit.jsonl');
      for (const [index, ok] of [[1, true], [2, false]] as const) {
        recordAudit({ at: `2026-10-04T00:00:0${index}Z`, user: 'kim', role: 'editor', action: 'PUT', target: `/api/x/${index}`, status: ok ? 200 : 403, ok }, path);
      }
      assert.equal(readFileSync(path, 'utf8').trim().split('\n').length, 2);
      const entries = readAudit(10, path);
      assert.deepEqual(entries.map((entry) => entry.target), ['/api/x/2', '/api/x/1']);
      assert.equal(readAudit(1, path).length, 1);
    } finally { rmSync(directory, { recursive: true, force: true }); }
  });
});
