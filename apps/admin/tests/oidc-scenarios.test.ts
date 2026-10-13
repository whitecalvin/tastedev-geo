import assert from 'node:assert/strict';
import { generateKeyPairSync, sign, type JsonWebKey } from 'node:crypto';
import { describe, it } from 'node:test';
import { verifyIdToken } from '@/lib/auth/oidc';

const expected = { issuer: 'https://idp.example/scenarios', audience: 'tastegeo-admin', nonce: 'n-1', now: 1_800_000_000_000 };
const claims = { iss: expected.issuer, aud: expected.audience, sub: 'operator', exp: expected.now / 1000 + 300, nonce: expected.nonce };
const rsa = generateKeyPairSync('rsa', { modulusLength: 2048 });
const ec = generateKeyPairSync('ec', { namedCurve: 'P-256' });
function token(key: typeof rsa.privateKey, alg: string): string {
  const header = Buffer.from(JSON.stringify({ alg, kid: 'key-1' })).toString('base64url');
  const payload = Buffer.from(JSON.stringify(claims)).toString('base64url');
  return `${header}.${payload}.${sign('sha256', Buffer.from(`${header}.${payload}`), key).toString('base64url')}`;
}

describe('SSO signature key policy', () => {
  it('rejects an EC signature labeled as RSA', () => {
    const key = { ...ec.publicKey.export({ format: 'jwk' }), kid: 'key-1', use: 'sig' } as JsonWebKey;
    assert.throws(() => verifyIdToken(token(ec.privateKey, 'RS256'), [key], expected));
  });

  it('honors the algorithm and operations declared by the identity provider key', () => {
    const key = { ...rsa.publicKey.export({ format: 'jwk' }), kid: 'key-1', use: 'sig' } as JsonWebKey;
    const signed = token(rsa.privateKey, 'RS256');
    assert.equal(verifyIdToken(signed, [key], expected).sub, 'operator');
    assert.throws(() => verifyIdToken(signed, [{ ...key, alg: 'RS512' }], expected));
    assert.throws(() => verifyIdToken(signed, [{ ...key, key_ops: ['encrypt'] }], expected));
  });
});
