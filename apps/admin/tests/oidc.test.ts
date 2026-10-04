import assert from 'node:assert/strict';
import { generateKeyPairSync, sign, type JsonWebKey, type KeyObject } from 'node:crypto';
import { describe, it } from 'node:test';
import {
  authorizationUrl, claimValues, exchangeCode, identityFromClaims, oidcConfig, openTransient, pkcePair, roleFromClaims, sealTransient, verifyIdToken, type Discovery,
} from '@/lib/auth/oidc';

const ISSUER = 'https://idp.example/realms/gx';
const rsa = generateKeyPairSync('rsa', { modulusLength: 2048 });
const ec = generateKeyPairSync('ec', { namedCurve: 'P-256' });
const jwk = (key: KeyObject, kid: string): JsonWebKey => ({ ...key.export({ format: 'jwk' }), kid, use: 'sig' });

function token(claims: Record<string, unknown>, alg: 'RS256' | 'ES256' = 'RS256', kid = 'k1', key: KeyObject = alg === 'RS256' ? rsa.privateKey : ec.privateKey): string {
  const head = Buffer.from(JSON.stringify({ alg, kid, typ: 'JWT' })).toString('base64url');
  const body = Buffer.from(JSON.stringify(claims)).toString('base64url');
  const signature = sign('sha256', Buffer.from(`${head}.${body}`), alg === 'ES256' ? { key, dsaEncoding: 'ieee-p1363' } : key);
  return `${head}.${body}.${signature.toString('base64url')}`;
}

const now = Date.UTC(2026, 9, 4, 6, 0, 0);
const base = { iss: ISSUER, sub: 'u-1', aud: 'tastegeo-admin', exp: now / 1000 + 300, nonce: 'n-1', preferred_username: 'kim', name: '김운영', groups: ['gis-editors'] };
const keys = [jwk(rsa.publicKey, 'k1'), jwk(ec.publicKey, 'k2')];
const expected = { issuer: ISSUER, audience: 'tastegeo-admin', nonce: 'n-1', now };

describe('sso (OpenID Connect)', () => {
  it('is off until issuer, client and redirect are set', () => {
    assert.equal(oidcConfig({}), null);
    assert.equal(oidcConfig({ TASTEGEO_OIDC_ISSUER: ISSUER, TASTEGEO_OIDC_CLIENT_ID: 'c' }), null);
    const config = oidcConfig({ TASTEGEO_OIDC_ISSUER: `${ISSUER}/`, TASTEGEO_OIDC_CLIENT_ID: 'c', NEXT_PUBLIC_SITE_URL: 'https://geo.example', TASTEGEO_OIDC_ADMIN_VALUES: 'gis-admins, ops', TASTEGEO_OIDC_DEFAULT_ROLE: 'viewer' });
    assert.ok(config);
    assert.equal(config.issuer, ISSUER);
    assert.equal(config.redirectUrl, 'https://geo.example/api/auth/oidc/callback');
    assert.deepEqual(config.values.admin, ['gis-admins', 'ops']);
    assert.equal(config.defaultRole, 'viewer');
    const url = new URL(authorizationUrl(config, `${ISSUER}/auth`, 's', 'n', 'ch'));
    assert.equal(url.searchParams.get('code_challenge_method'), 'S256');
    assert.equal(url.searchParams.get('redirect_uri'), 'https://geo.example/api/auth/oidc/callback');
  });

  it('accepts only a correctly signed id_token for this client, issuer and nonce', () => {
    assert.equal(verifyIdToken(token(base), keys, expected).sub, 'u-1');
    assert.equal(verifyIdToken(token(base, 'ES256', 'k2'), keys, expected).sub, 'u-1');
    const other = generateKeyPairSync('rsa', { modulusLength: 2048 });
    assert.throws(() => verifyIdToken(token(base, 'RS256', 'k1', other.privateKey), keys, expected), /서명/);
    assert.throws(() => verifyIdToken(token({ ...base, aud: 'someone-else' }), keys, expected), /aud/);
    assert.throws(() => verifyIdToken(token({ ...base, iss: 'https://evil' }), keys, expected), /발급자/);
    assert.throws(() => verifyIdToken(token({ ...base, exp: now / 1000 - 600 }), keys, expected), /만료/);
    assert.throws(() => verifyIdToken(token({ ...base, nonce: 'replayed' }), keys, expected), /nonce/);
    const none = `${Buffer.from('{"alg":"none"}').toString('base64url')}.${Buffer.from(JSON.stringify(base)).toString('base64url')}.`;
    assert.throws(() => verifyIdToken(none, keys, expected));
  });

  it('maps groups or nested roles to the strongest role, or refuses', () => {
    const config = { roleClaim: 'groups', values: { admin: ['gis-admins'], editor: ['gis-editors'], viewer: ['staff'] }, defaultRole: null };
    assert.equal(roleFromClaims({ groups: ['staff', 'gis-editors'] }, config), 'editor');
    assert.equal(roleFromClaims({ groups: ['gis-admins', 'staff'] }, config), 'admin');
    assert.equal(roleFromClaims({ groups: ['sales'] }, config), null);
    assert.equal(roleFromClaims({}, { ...config, defaultRole: 'viewer' }), 'viewer');
    assert.deepEqual(claimValues({ realm_access: { roles: ['a', 'b'] } }, 'realm_access.roles'), ['a', 'b']);
    assert.deepEqual(claimValues({ scope: 'x y' }, 'scope'), ['x', 'y']);
    assert.deepEqual(identityFromClaims({ ...base, preferred_username: undefined, email: 'kim@gx.example' } as never), { username: 'kim@gx.example', displayName: '김운영' });
  });

  it('seals the short-lived state cookie and exchanges the code with PKCE', async () => {
    const sealed = sealTransient({ state: 's', nonce: 'n' }, 'x'.repeat(40));
    assert.deepEqual(openTransient(sealed, 'x'.repeat(40)), { state: 's', nonce: 'n' });
    assert.equal(openTransient(sealed, 'y'.repeat(40)), null);
    const { verifier, challenge } = pkcePair();
    assert.ok(verifier.length >= 43 && challenge.length === 43);

    const config = oidcConfig({ TASTEGEO_OIDC_ISSUER: ISSUER, TASTEGEO_OIDC_CLIENT_ID: 'tastegeo-admin', TASTEGEO_OIDC_CLIENT_SECRET: 'shh', TASTEGEO_OIDC_REDIRECT_URL: 'https://geo.example/cb' })!;
    const discovery: Discovery = { issuer: ISSUER, authorization_endpoint: `${ISSUER}/auth`, token_endpoint: `${ISSUER}/token`, jwks_uri: `${ISSUER}/certs` };
    const calls: string[] = [];
    const fetcher = (async (input: string | URL | Request, init?: RequestInit) => {
      const url = String(input);
      calls.push(url);
      if (url.endsWith('/token')) {
        const body = new URLSearchParams(String(init?.body));
        assert.equal(body.get('code_verifier'), verifier);
        assert.equal(body.get('code'), 'abc');
        assert.match(String((init?.headers as Record<string, string>).authorization), /^Basic /);
        return Response.json({ id_token: token({ ...base, exp: Date.now() / 1000 + 300 }) });
      }
      if (url.endsWith('/certs')) return Response.json({ keys });
      return new Response('nope', { status: 404 });
    }) as typeof fetch;
    const claims = await exchangeCode(config, discovery, 'abc', verifier, 'n-1', fetcher);
    assert.equal(claims.preferred_username, 'kim');
    assert.deepEqual(calls, [`${ISSUER}/token`, `${ISSUER}/certs`]);
  });
});
