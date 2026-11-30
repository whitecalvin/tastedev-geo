import 'server-only';

import { createHash } from 'node:crypto';
import { cookies } from 'next/headers';
import { redirect } from 'next/navigation';
import { getAdminAuthConfig } from './config';
import { credentialTag, effectivePasswordHash } from './credentials';
import { decryptSession, encryptSession, type AdminSessionPayload } from './crypto';
import { loginPath } from './navigation';
import { isRole, type Role } from './roles';
import { readUsers, usersFilePath, type StoredUser } from './users';

function currentSsoBinding(): string | null {
  const issuer = process.env.TASTEGEO_OIDC_ISSUER?.trim().replace(/\/+$/, '');
  const clientId = process.env.TASTEGEO_OIDC_CLIENT_ID?.trim();
  return issuer && clientId ? createHash('sha256').update(JSON.stringify([issuer, clientId])).digest('base64url') : null;
}

export const ADMIN_SESSION_COOKIE = 'tastegeo_admin_session';

export type AdminUser = Pick<AdminSessionPayload, 'userId' | 'username' | 'displayName'> & {
  role: Role;
  /** admin.env 의 주 관리자(지울 수 없고 역할이 늘 관리자). */
  builtin: boolean;
  /** SSO(OpenID Connect)로 들어온 사람 — 비밀번호는 IdP 에서 바꾼다. */
  sso?: boolean;
};

/** 계정 파일의 운영자 — 세션의 user:<id> 로 찾는다. 지웠거나 막았으면 null. */
export function storedUserOf(userId: string): StoredUser | null {
  if (!userId.startsWith('user:')) return null;
  const id = userId.slice('user:'.length);
  const user = readUsers(usersFilePath()).find((one) => one.id === id);
  return user && !user.disabled ? user : null;
}

export async function getAdminSession(): Promise<AdminUser | null> {
  const token = (await cookies()).get(ADMIN_SESSION_COOKIE)?.value;
  if (!token) return null;
  try {
    const config = getAdminAuthConfig();
    const session = decryptSession(token, config.sessionSecret);
    if (!session) return null;
    if (session.userId.startsWith('oidc:')) {
      // SSO — 역할은 로그인 때 IdP 클레임으로 정해 세션에 담았다(lib/auth/oidc.ts). SSO 를 끄면 그 세션도 끝난다.
      const binding = currentSsoBinding();
      if (!binding || session.ssoBinding !== binding || !isRole(session.role)) return null;
      return { userId: session.userId, username: session.username, displayName: session.displayName, role: session.role, builtin: false, sso: true };
    }
    if (session.userId.startsWith('user:')) {
      // 운영자 — 역할 · 이름은 요청마다 계정 파일에서 읽는다(바꾸면 바로 듣는다). 비밀번호를 바꿨거나 막았으면 세션이 끝난다.
      const user = storedUserOf(session.userId);
      if (!user || session.credential !== credentialTag(user.passwordHash)) return null;
      return { userId: session.userId, username: user.username, displayName: user.displayName, role: user.role, builtin: false };
    }
    // 비밀번호를 바꾼 뒤에는 그 전에 받은 세션(다른 브라우저 포함)을 받지 않는다.
    if (session.credential !== credentialTag(currentPasswordHash())) return null;
    return {
      userId: session.userId,
      username: session.username,
      displayName: session.displayName,
      role: 'admin',
      builtin: true,
    };
  } catch {
    return null;
  }
}

export async function requireAdminSession(returnTo: string): Promise<AdminUser> {
  const user = await getAdminSession();
  if (user) return user;
  redirect(loginPath(returnTo));
}

/** 지금 로그인에 쓰는 비밀번호 해시 — 화면에서 바꾼 것(TASTEGEO_ADMIN_CREDENTIALS_FILE)이 있으면 그것. */
export function currentPasswordHash(): string {
  const config = getAdminAuthConfig();
  return effectivePasswordHash(config.passwordHash, config.credentialsFile);
}

/** SSO 세션 — 역할은 IdP 클레임으로 정한 것. */
export function createSsoSessionToken(input: { subject: string; username: string; displayName: string; role: Role }, now = Date.now()): { token: string; maxAge: number } {
  const config = getAdminAuthConfig();
  const ssoBinding = currentSsoBinding();
  if (!ssoBinding) throw new Error('SSO is not configured.');
  return {
    token: encryptSession({
      userId: `oidc:${createHash('sha256').update(input.subject).digest('base64url').slice(0, 32)}`,
      username: input.username, displayName: input.displayName, issuedAt: now, expiresAt: now + config.sessionTtlSeconds * 1_000, role: input.role, ssoBinding,
    }, config.sessionSecret),
    maxAge: config.sessionTtlSeconds,
  };
}

/** 세션 만들기 — user 가 없으면 주 관리자, 있으면 그 운영자. */
export function createAdminSessionToken(now = Date.now(), user?: StoredUser): { token: string; maxAge: number } {
  const config = getAdminAuthConfig();
  const expiresAt = now + config.sessionTtlSeconds * 1_000;
  const payload: AdminSessionPayload = user
    ? { userId: `user:${user.id}`, username: user.username, displayName: user.displayName, issuedAt: now, expiresAt, credential: credentialTag(user.passwordHash), role: user.role }
    : { userId: `local:${config.username}`, username: config.username, displayName: config.displayName, issuedAt: now, expiresAt, credential: credentialTag(currentPasswordHash()), role: 'admin' };
  return { token: encryptSession(payload, config.sessionSecret), maxAge: config.sessionTtlSeconds };
}

export function adminSessionCookieOptions(maxAge: number) {
  return {
    httpOnly: true,
    sameSite: 'strict' as const,
    secure: process.env.NODE_ENV === 'production',
    path: '/',
    maxAge,
  };
}
