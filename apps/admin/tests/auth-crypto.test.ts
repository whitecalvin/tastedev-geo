import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  decryptSession,
  encryptSession,
  hashPassword,
  secureStringEqual,
  verifyPassword,
  type AdminSessionPayload,
} from '@/lib/auth/crypto';
import { loginPath, safeReturnPath } from '@/lib/auth/navigation';

describe('administrator password hashing', () => {
  it('verifies the password without accepting a different value', async () => {
    const encoded = await hashPassword('a-valid-local-password', 100_000);

    assert.equal(await verifyPassword('a-valid-local-password', encoded), true);
    assert.equal(await verifyPassword('a-different-password', encoded), false);
    assert.equal(await verifyPassword('a-valid-local-password', `${encoded}broken`), false);
  });

  it('compares administrator identifiers without direct string comparison', () => {
    assert.equal(secureStringEqual('admin', 'admin'), true);
    assert.equal(secureStringEqual('admin', 'operator'), false);
  });
});

describe('administrator sessions', () => {
  const secret = 'test-session-secret-that-is-at-least-32-characters';
  const now = 1_800_000_000_000;
  const payload: AdminSessionPayload = {
    userId: 'local:admin',
    username: 'admin',
    displayName: 'Test operator',
    issuedAt: now,
    expiresAt: now + 60_000,
  };

  it('round-trips an encrypted payload and rejects tampering', () => {
    const token = encryptSession(payload, secret);

    assert.deepEqual(decryptSession(token, secret, now), payload);
    // 가운데 글자를 다른 글자로 바꾼다 — 끝 글자는 이미 'x' 이거나 base64url 의 버려지는 비트만 바뀌어 변조가 안 될 수 있다.
    const middle = Math.floor(token.length / 2);
    const tampered = `${token.slice(0, middle)}${token[middle] === 'A' ? 'B' : 'A'}${token.slice(middle + 1)}`;
    assert.equal(decryptSession(tampered, secret, now), null);
  });

  it('rejects expired sessions', () => {
    const token = encryptSession(payload, secret);
    assert.equal(decryptSession(token, secret, payload.expiresAt), null);
  });
});

describe('authentication navigation', () => {
  it('allows only internal non-authentication return paths', () => {
    assert.equal(safeReturnPath('/admin/catalog?workspace=sf'), '/admin/catalog?workspace=sf');
    assert.equal(safeReturnPath('https://example.com/admin'), '/admin/dashboard');
    assert.equal(safeReturnPath('//example.com/admin'), '/admin/dashboard');
    assert.equal(safeReturnPath('/api/auth/logout'), '/admin/dashboard');
    assert.equal(loginPath('/admin/services'), '/login?returnTo=%2Fadmin%2Fservices');
  });
});
