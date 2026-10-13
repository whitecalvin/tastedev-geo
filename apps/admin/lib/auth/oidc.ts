import { createCipheriv, createDecipheriv, createHash, createPublicKey, randomBytes, verify, type JsonWebKey } from 'node:crypto';
import { isRole, type Role } from './roles';
import { k, kf } from '@/lib/i18n/format';

// SSO(OpenID Connect) — 회사 IdP(Keycloak · Entra ID · Google Workspace 등)로 로그인한다. 인가 코드 + PKCE, id_token 서명은 IdP 의 JWKS 로 확인.
// 설정(admin.env):
//   TASTEGEO_OIDC_ISSUER         IdP 주소(…/.well-known/openid-configuration 을 읽는다)
//   TASTEGEO_OIDC_CLIENT_ID      이 콘솔의 클라이언트 ID
//   TASTEGEO_OIDC_CLIENT_SECRET  기밀 클라이언트면 비밀(없으면 공개 클라이언트 + PKCE)
//   TASTEGEO_OIDC_REDIRECT_URL   콜백 주소(기본 NEXT_PUBLIC_SITE_URL + /api/auth/oidc/callback) — IdP 에 같은 주소를 등록
//   TASTEGEO_OIDC_ROLE_CLAIM     역할을 읽을 클레임(기본 groups, 점으로 안쪽: realm_access.roles)
//   TASTEGEO_OIDC_ADMIN_VALUES · TASTEGEO_OIDC_EDITOR_VALUES · TASTEGEO_OIDC_VIEWER_VALUES  쉼표로 나눈 그룹 · 역할 값
//   TASTEGEO_OIDC_DEFAULT_ROLE   어느 값에도 안 맞을 때(none 이면 로그인 거부, 기본 none)
//   TASTEGEO_OIDC_LABEL          로그인 단추 글자(기본 「회사 계정(SSO)으로 로그인」)
// 역할은 로그인할 때 정해 세션에 담는다 — IdP 에서 바꾸면 다음 로그인부터 듣는다.

export type OidcConfig = {
  issuer: string;
  clientId: string;
  clientSecret: string | null;
  redirectUrl: string;
  roleClaim: string;
  values: Record<Role, string[]>;
  defaultRole: Role | null;
  label: string;
};

const list = (value: string | undefined) => (value ?? '').split(',').map((one) => one.trim()).filter(Boolean);

export function oidcConfig(environment: Record<string, string | undefined> = process.env): OidcConfig | null {
  const issuer = environment.TASTEGEO_OIDC_ISSUER?.trim().replace(/\/+$/, '');
  const clientId = environment.TASTEGEO_OIDC_CLIENT_ID?.trim();
  if (!issuer || !clientId || !/^https?:\/\//.test(issuer)) return null;
  const site = (environment.NEXT_PUBLIC_SITE_URL ?? '').trim().replace(/\/+$/, '');
  const redirectUrl = environment.TASTEGEO_OIDC_REDIRECT_URL?.trim() || (site ? `${site}/api/auth/oidc/callback` : '');
  if (!redirectUrl) return null;
  const fallback = environment.TASTEGEO_OIDC_DEFAULT_ROLE?.trim().toLowerCase();
  return {
    issuer, clientId,
    clientSecret: environment.TASTEGEO_OIDC_CLIENT_SECRET?.trim() || null,
    redirectUrl,
    roleClaim: environment.TASTEGEO_OIDC_ROLE_CLAIM?.trim() || 'groups',
    values: { admin: list(environment.TASTEGEO_OIDC_ADMIN_VALUES), editor: list(environment.TASTEGEO_OIDC_EDITOR_VALUES), viewer: list(environment.TASTEGEO_OIDC_VIEWER_VALUES) },
    defaultRole: isRole(fallback) ? fallback : null,
    label: environment.TASTEGEO_OIDC_LABEL?.trim() || k('회사 계정(SSO)으로 로그인'),
  };
}

export type Discovery = { issuer: string; authorization_endpoint: string; token_endpoint: string; jwks_uri: string };

const discoveryCache = new Map<string, { at: number; value: Discovery }>();
const jwksCache = new Map<string, { at: number; keys: JsonWebKey[] }>();
const CACHE_MS = 10 * 60 * 1000;

export async function discover(issuer: string, fetcher: typeof fetch = fetch): Promise<Discovery> {
  const cached = discoveryCache.get(issuer);
  if (cached && Date.now() - cached.at < CACHE_MS) return cached.value;
  const response = await fetcher(`${issuer}/.well-known/openid-configuration`, { headers: { accept: 'application/json' }, signal: AbortSignal.timeout(10_000) });
  if (!response.ok) throw new Error(kf('IdP 설정을 읽지 못했습니다(HTTP {0}).', response.status));
  const value = await response.json() as Partial<Discovery>;
  if (!value.authorization_endpoint || !value.token_endpoint || !value.jwks_uri || value.issuer?.replace(/\/+$/, '') !== issuer) {
    throw new Error(k('IdP 설정이 올바르지 않습니다(issuer 가 다르거나 주소가 빠짐).'));
  }
  discoveryCache.set(issuer, { at: Date.now(), value: value as Discovery });
  return value as Discovery;
}

async function jwks(uri: string, fetcher: typeof fetch, refresh = false): Promise<JsonWebKey[]> {
  const cached = jwksCache.get(uri);
  if (!refresh && cached && Date.now() - cached.at < CACHE_MS) return cached.keys;
  const response = await fetcher(uri, { headers: { accept: 'application/json' }, signal: AbortSignal.timeout(10_000) });
  if (!response.ok) throw new Error(kf('IdP 서명 키를 읽지 못했습니다(HTTP {0}).', response.status));
  const keys = ((await response.json()) as { keys?: JsonWebKey[] }).keys ?? [];
  jwksCache.set(uri, { at: Date.now(), keys });
  return keys;
}

/** PKCE — 검증자와 S256 도전값. */
export function pkcePair(): { verifier: string; challenge: string } {
  const verifier = randomBytes(32).toString('base64url');
  return { verifier, challenge: createHash('sha256').update(verifier).digest('base64url') };
}

export function authorizationUrl(config: OidcConfig, endpoint: string, state: string, nonce: string, challenge: string): string {
  const url = new URL(endpoint);
  url.search = new URLSearchParams({
    response_type: 'code', client_id: config.clientId, redirect_uri: config.redirectUrl, scope: 'openid profile email',
    state, nonce, code_challenge: challenge, code_challenge_method: 'S256',
  }).toString();
  return url.toString();
}

/** 잠깐 쓰는 쿠키(state · nonce · 검증자)를 세션 비밀로 봉한다. */
export function sealTransient(value: object, secret: string): string {
  const key = createHash('sha256').update(`oidc:${secret}`).digest();
  const iv = randomBytes(12);
  const cipher = createCipheriv('aes-256-gcm', key, iv);
  const body = Buffer.concat([cipher.update(JSON.stringify(value), 'utf8'), cipher.final()]);
  return [iv, body, cipher.getAuthTag()].map((part) => part.toString('base64url')).join('.');
}

export function openTransient<T>(token: string | undefined, secret: string): T | null {
  if (!token) return null;
  try {
    const [iv, body, tag] = token.split('.').map((part) => Buffer.from(part, 'base64url'));
    const key = createHash('sha256').update(`oidc:${secret}`).digest();
    const decipher = createDecipheriv('aes-256-gcm', key, iv);
    decipher.setAuthTag(tag);
    return JSON.parse(Buffer.concat([decipher.update(body), decipher.final()]).toString('utf8')) as T;
  } catch {
    return null;
  }
}

const ALGORITHMS: Record<string, { hash: string; keyType: string; curve?: string; options?: { padding?: number; dsaEncoding?: 'ieee-p1363' } }> = {
  RS256: { hash: 'sha256', keyType: 'RSA' }, RS384: { hash: 'sha384', keyType: 'RSA' }, RS512: { hash: 'sha512', keyType: 'RSA' },
  PS256: { hash: 'sha256', keyType: 'RSA', options: { padding: 6 } }, PS384: { hash: 'sha384', keyType: 'RSA', options: { padding: 6 } },
  ES256: { hash: 'sha256', keyType: 'EC', curve: 'P-256', options: { dsaEncoding: 'ieee-p1363' } }, ES384: { hash: 'sha384', keyType: 'EC', curve: 'P-384', options: { dsaEncoding: 'ieee-p1363' } },
};

export type IdClaims = Record<string, unknown> & { iss: string; sub: string; aud: string | string[]; exp: number; nonce?: string };

/** id_token 확인 — 서명(JWKS) · iss · aud · exp · nonce. 맞으면 클레임, 아니면 오류. */
export function verifyIdToken(token: string, keys: JsonWebKey[], expected: { issuer: string; audience: string; nonce: string; now?: number }): IdClaims {
  const [rawHeader, rawPayload, rawSignature, ...rest] = token.split('.');
  if (!rawHeader || !rawPayload || !rawSignature || rest.length) throw new Error(k('id_token 꼴이 아닙니다.'));
  const header = JSON.parse(Buffer.from(rawHeader, 'base64url').toString('utf8')) as { alg?: string; kid?: string };
  const algorithm = header.alg ? ALGORITHMS[header.alg] : undefined;
  if (!algorithm) throw new Error(kf('받지 않는 서명 방식입니다({0}).', header.alg ?? k('없음')));
  // crypto.verify 는 키 종류로 실제 연산을 고른다. JWT alg 와 JWK 정책도 먼저 일치시켜야 한다.
  const candidates = keys.filter((key) => (!header.kid || key.kid === header.kid)
    && (!key.use || key.use === 'sig') && key.kty === algorithm.keyType
    && (!algorithm.curve || key.crv === algorithm.curve)
    && (!key.alg || key.alg === header.alg)
    && (!key.key_ops || (Array.isArray(key.key_ops) && key.key_ops.includes('verify'))));
  const signed = Buffer.from(`${rawHeader}.${rawPayload}`);
  const signature = Buffer.from(rawSignature, 'base64url');
  const valid = candidates.some((jwk) => {
    try {
      const key = createPublicKey({ key: jwk, format: 'jwk' });
      return verify(algorithm.hash, signed, { key, ...(algorithm.options ?? {}) } as Parameters<typeof verify>[2], signature);
    } catch { return false; }
  });
  if (!valid) throw new Error(k('id_token 서명이 맞지 않습니다.'));
  const claims = JSON.parse(Buffer.from(rawPayload, 'base64url').toString('utf8')) as IdClaims;
  const now = Math.floor((expected.now ?? Date.now()) / 1000);
  const audiences = Array.isArray(claims.aud) ? claims.aud : [claims.aud];
  if (claims.iss?.replace(/\/+$/, '') !== expected.issuer) throw new Error(k('id_token 발급자가 다릅니다.'));
  if (!audiences.includes(expected.audience)) throw new Error(k('id_token 이 이 콘솔 것이 아닙니다(aud).'));
  if (typeof claims.exp !== 'number' || claims.exp + 60 < now) throw new Error(k('id_token 이 만료되었습니다.'));
  if (claims.nonce !== expected.nonce) throw new Error(k('id_token nonce 가 맞지 않습니다.'));
  if (typeof claims.sub !== 'string' || !claims.sub) throw new Error(k('id_token 에 sub 가 없습니다.'));
  return claims;
}

/** 클레임에서 값 목록 — 점 경로(realm_access.roles), 문자열이나 배열. */
export function claimValues(claims: Record<string, unknown>, path: string): string[] {
  let value: unknown = claims;
  for (const part of path.split('.')) value = value && typeof value === 'object' ? (value as Record<string, unknown>)[part] : undefined;
  if (typeof value === 'string') return value.split(/[\s,]+/).filter(Boolean);
  return Array.isArray(value) ? value.filter((one): one is string => typeof one === 'string') : [];
}

/** 역할 — 관리자 값이 하나라도 있으면 관리자, 다음 편집자, 읽기 전용. 아무것도 안 맞으면 기본 역할(없으면 null = 거부). */
export function roleFromClaims(claims: Record<string, unknown>, config: Pick<OidcConfig, 'roleClaim' | 'values' | 'defaultRole'>): Role | null {
  const values = new Set(claimValues(claims, config.roleClaim));
  for (const role of ['admin', 'editor', 'viewer'] as const) {
    if (config.values[role].some((one) => values.has(one))) return role;
  }
  return config.defaultRole;
}

export function identityFromClaims(claims: IdClaims): { username: string; displayName: string } {
  const text = (key: string) => (typeof claims[key] === 'string' && (claims[key] as string).trim() ? (claims[key] as string).trim() : null);
  const username = (text('preferred_username') ?? text('email') ?? claims.sub).slice(0, 160);
  return { username, displayName: (text('name') ?? username).slice(0, 160) };
}

/** 코드를 토큰으로 바꾸고 id_token 을 확인한다. */
export async function exchangeCode(config: OidcConfig, discovery: Discovery, code: string, verifier: string, nonce: string, fetcher: typeof fetch = fetch): Promise<IdClaims> {
  const body = new URLSearchParams({ grant_type: 'authorization_code', code, redirect_uri: config.redirectUrl, client_id: config.clientId, code_verifier: verifier });
  const headers: Record<string, string> = { 'content-type': 'application/x-www-form-urlencoded', accept: 'application/json' };
  if (config.clientSecret) headers.authorization = `Basic ${Buffer.from(`${encodeURIComponent(config.clientId)}:${encodeURIComponent(config.clientSecret)}`).toString('base64')}`;
  const response = await fetcher(discovery.token_endpoint, { method: 'POST', headers, body, signal: AbortSignal.timeout(15_000) });
  if (!response.ok) throw new Error(kf('IdP 가 코드를 받지 않았습니다(HTTP {0}).', response.status));
  const tokens = await response.json() as { id_token?: string };
  if (!tokens.id_token) throw new Error(k('IdP 응답에 id_token 이 없습니다.'));
  const expected = { issuer: config.issuer, audience: config.clientId, nonce };
  try {
    return verifyIdToken(tokens.id_token, await jwks(discovery.jwks_uri, fetcher), expected);
  } catch (error) {
    // 키를 막 바꾼 IdP — 한 번 새로 받아 다시 본다.
    if (error instanceof Error && error.message.includes(k('서명'))) return verifyIdToken(tokens.id_token, await jwks(discovery.jwks_uri, fetcher, true), expected);
    throw error;
  }
}
