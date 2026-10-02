import 'server-only';

import { cookies } from 'next/headers';
import { redirect } from 'next/navigation';
import { getAdminAuthConfig } from './config';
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
