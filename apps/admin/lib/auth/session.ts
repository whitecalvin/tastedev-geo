import 'server-only';

import { cookies } from 'next/headers';
import { redirect } from 'next/navigation';
import { getAdminAuthConfig } from './config';
import { credentialTag, effectivePasswordHash } from './credentials';
import { decryptSession, encryptSession, type AdminSessionPayload } from './crypto';
import { loginPath } from './navigation';

export const ADMIN_SESSION_COOKIE = 'tastegeo_admin_session';

export type AdminUser = Pick<AdminSessionPayload, 'userId' | 'username' | 'displayName'>;

export async function getAdminSession(): Promise<AdminUser | null> {
  const token = (await cookies()).get(ADMIN_SESSION_COOKIE)?.value;
  if (!token) return null;
  try {
    const config = getAdminAuthConfig();
    const session = decryptSession(token, config.sessionSecret);
    if (!session) return null;
    // 비밀번호를 바꾼 뒤에는 그 전에 받은 세션(다른 브라우저 포함)을 받지 않는다.
    if (session.credential !== credentialTag(currentPasswordHash())) return null;
    return {
      userId: session.userId,
      username: session.username,
      displayName: session.displayName,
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

export function createAdminSessionToken(now = Date.now()): { token: string; maxAge: number } {
  const config = getAdminAuthConfig();
  const expiresAt = now + config.sessionTtlSeconds * 1_000;
  return {
    token: encryptSession({
      userId: `local:${config.username}`,
      username: config.username,
      displayName: config.displayName,
      issuedAt: now,
      expiresAt,
      credential: credentialTag(currentPasswordHash()),
    }, config.sessionSecret),
    maxAge: config.sessionTtlSeconds,
  };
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
