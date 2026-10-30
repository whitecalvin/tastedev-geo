import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, describe, it } from 'node:test';
import {
  CredentialStoreUnavailable,
  credentialTag,
  effectivePasswordHash,
  newPasswordProblem,
  readStoredPasswordHash,
  writeStoredPasswordHash,
} from '@/lib/auth/credentials';
import { decryptSession, encryptSession, hashPassword, verifyPassword } from '@/lib/auth/crypto';

const directory = mkdtempSync(join(tmpdir(), 'tastegeo-credentials-'));
after(() => rmSync(directory, { recursive: true, force: true }));

describe('administrator password change storage', () => {
  it('uses the installer hash until a changed hash is stored, then the stored one', async () => {
    const path = join(directory, 'state', 'admin-credentials');
    const installed = await hashPassword('installer-password-1', 100_000);
    assert.equal(effectivePasswordHash(installed, path), installed);
    assert.equal(effectivePasswordHash(installed, undefined), installed);

    const changed = await hashPassword('changed-password-22', 100_000);
    writeStoredPasswordHash(path, changed);
    assert.equal(readFileSync(path, 'utf8'), `${changed}\n`);
    assert.equal(effectivePasswordHash(installed, path), changed);
    assert.equal(await verifyPassword('changed-password-22', effectivePasswordHash(installed, path)), true);
    assert.equal(await verifyPassword('installer-password-1', effectivePasswordHash(installed, path)), false);
    assert.deepEqual(readdirSync(join(directory, 'state')), ['admin-credentials']);
  });

  it('blocks malformed or unreadable storage without reactivating the installer hash', () => {
    const path = join(directory, 'broken');
    writeFileSync(path, 'not a hash\n');
    assert.throws(() => readStoredPasswordHash(path), CredentialStoreUnavailable);
    assert.throws(() => effectivePasswordHash('pbkdf2-sha256$1$a$b', path), CredentialStoreUnavailable);
    assert.equal(readFileSync(path, 'utf8'), 'not a hash\n');
    assert.throws(() => readStoredPasswordHash(directory), CredentialStoreUnavailable);
    assert.equal(readStoredPasswordHash(join(directory, 'missing')), null);
    writeStoredPasswordHash(path, 'pbkdf2-sha256$1$a$b');
    assert.equal(readStoredPasswordHash(path), 'pbkdf2-sha256$1$a$b');
    assert.equal(new CredentialStoreUnavailable().message.includes(directory), false);
  });

  it('refuses relative paths and anything that is not a password hash', () => {
    assert.throws(() => writeStoredPasswordHash('relative/credentials', 'pbkdf2-sha256$1$a$b'));
    assert.throws(() => writeStoredPasswordHash(join(directory, 'x'), 'plain-text-password'));
  });

  it('accepts the same hash written with ":" for development .env files', async () => {
    const encoded = await hashPassword('colon-form-password', 100_000);
    const colon = encoded.replaceAll('$', ':');
    assert.equal(await verifyPassword('colon-form-password', colon), true);
    assert.equal(await verifyPassword('wrong-password-123', colon), false);
    assert.equal(await verifyPassword('colon-form-password', colon.replace(':', '$')), false);
    const path = join(directory, 'colon');
    writeStoredPasswordHash(path, colon);
    assert.equal(readStoredPasswordHash(path), colon);
  });

  it('checks the new password in Korean', () => {
    assert.equal(newPasswordProblem('old-password-1', 'short', 'short'), '새 비밀번호는 12자 이상이어야 합니다.');
    assert.equal(newPasswordProblem('old-password-1', 'new-password-12', 'new-password-13'), '새 비밀번호와 확인이 다릅니다.');
    assert.equal(newPasswordProblem('same-password-1', 'same-password-1', 'same-password-1'), '지금 비밀번호와 다른 비밀번호를 쓰세요.');
    assert.equal(newPasswordProblem('old-password-1', 'new-password-12', 'new-password-12'), null);
  });

  it('ties sessions to the password so a change ends the earlier ones', () => {
    const secret = 'test-session-secret-that-is-at-least-32-characters';
    const now = 1_800_000_000_000;
    const before = credentialTag('pbkdf2-sha256$310000$aaaa$bbbb');
    const afterChange = credentialTag('pbkdf2-sha256$310000$cccc$dddd');
    assert.notEqual(before, afterChange);
    const token = encryptSession({ userId: 'local:admin', username: 'admin', displayName: 'A', issuedAt: now, expiresAt: now + 60_000, credential: before }, secret);
    const session = decryptSession(token, secret, now);
    assert.equal(session?.credential, before);
    assert.notEqual(session?.credential, afterChange);
  });
});
