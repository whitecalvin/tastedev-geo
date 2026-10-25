import { cookies, headers } from 'next/headers';
import { serverStore, type ServerConnection, type ServerStore } from './connections';

// 지금 고른 연결 — 브라우저마다(쿠키 tastegeo_admin_server). DB 관리 도구처럼 사용자가 고르기 전에는 없다:
// 쿠키가 없거나 지워진 연결이면 null 이고, 그동안은 어느 서버에도 묻지 않는다(첫 화면은 연결 고르기).
// 요청 밖(시험 · 상태 점검 route)에서는 쿠키를 읽을 수 없으므로 null — 그런 곳은 연결을 직접 넘긴다.

import { requestBinding } from './tab-binding';

export const SERVER_COOKIE = 'tastegeo_admin_server';

export function getServerStore(): ServerStore {
  return serverStore({
    path: process.env.TASTEGEO_ADMIN_SERVERS_FILE?.trim() || undefined,
    sessionSecret: process.env.TASTEGEO_ADMIN_SESSION_SECRET ?? '',
  });
}

export async function selectedServerId(): Promise<string | null> {
  try {
    return (await cookies()).get(SERVER_COOKIE)?.value || null;
  } catch {
    return null;
  }
}

/** 고른 연결(기본 연결은 화면에서 수정한 값까지 반영). 고르기 전이거나 지워진 연결이면 null. */
export async function activeConnection(): Promise<ServerConnection | null> {
  let binding: string | null = null;
  try { binding = requestBinding(new Headers(await headers())); } catch { /* No request context. */ }
  const id = binding === null ? await selectedServerId() : binding;
  return id ? getServerStore().get(id) ?? null : null;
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
