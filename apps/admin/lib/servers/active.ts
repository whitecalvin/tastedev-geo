import { cookies } from 'next/headers';
import { DEFAULT_SERVER_ID, defaultConnection, serverStore, type ServerConnection, type ServerStore } from './connections';

// 지금 고른 서버 — 브라우저마다(쿠키 tastegeo_admin_server). 없거나 지워진 연결이면 기본 서버.
// 요청 밖(시험 · 상태 점검 route)에서 부르면 쿠키를 읽을 수 없으므로 기본 서버를 쓴다.

export const SERVER_COOKIE = 'tastegeo_admin_server';

export function getServerStore(): ServerStore {
  return serverStore({
    path: process.env.TASTEGEO_ADMIN_SERVERS_FILE?.trim() || undefined,
    sessionSecret: process.env.TASTEGEO_ADMIN_SESSION_SECRET ?? '',
  });
}

export async function selectedServerId(): Promise<string> {
  try {
    return (await cookies()).get(SERVER_COOKIE)?.value || DEFAULT_SERVER_ID;
  } catch {
    return DEFAULT_SERVER_ID;
  }
}

export async function activeConnection(): Promise<ServerConnection> {
  const id = await selectedServerId();
  if (id === DEFAULT_SERVER_ID) return defaultConnection();
  return getServerStore().get(id) ?? defaultConnection();
}

export function serverCookieOptions() {
  return {
    httpOnly: true,
    sameSite: 'strict' as const,
    secure: process.env.NODE_ENV === 'production',
    path: '/',
    maxAge: 60 * 60 * 24 * 365,
  };
}
