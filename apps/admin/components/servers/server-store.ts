'use client';

// 서버 연결의 브라우저 쪽 저장소 — 맨 위 줄의 서버 고르기 · 레일 "서버" 의 탐색기 · 연결 관리 화면이 같은 상태를 본다.
// 목록은 /api/servers, 상태는 연결마다 /api/servers/test 로 묻는다(탐색기 · 관리 화면이 보일 때, 1분마다).

import { useSyncExternalStore } from 'react';
import type { ServerConnectionView } from '@/lib/servers/kinds';

export type ServerStatus = { state: 'checking' | 'online' | 'offline'; message: string; version: string | null; ms: number | null };

type State = {
  loaded: boolean;
  servers: ServerConnectionView[];
  activeId: string;
  editable: boolean;
  statuses: Record<string, ServerStatus>;
  error: string | null;
};

const INITIAL: State = { loaded: false, servers: [], activeId: 'default', editable: false, statuses: {}, error: null };
let state: State = INITIAL;
const listeners = new Set<() => void>();
let loading: Promise<void> | null = null;

function set(next: Partial<State>) {
  state = { ...state, ...next };
  for (const listen of listeners) listen();
}

function subscribe(listen: () => void) {
  listeners.add(listen);
  return () => listeners.delete(listen);
}

export function useServers(): State {
  return useSyncExternalStore(subscribe, () => state, () => INITIAL);
}

export function activeServer(current: State = state): ServerConnectionView | undefined {
  return current.servers.find((one) => one.id === current.activeId) ?? current.servers[0];
}

/** 목록을 다시 받는다. */
export function refreshServers(): Promise<void> {
  if (loading) return loading;
  loading = (async () => {
    try {
      const response = await fetch('/api/servers', { cache: 'no-store' });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.message ?? '서버 목록을 받지 못했습니다.');
      set({ loaded: true, servers: body.servers, activeId: body.activeId, editable: body.editable, error: null });
    } catch (error) {
      set({ loaded: true, error: error instanceof Error ? error.message : '서버 목록을 받지 못했습니다.' });
    } finally {
      loading = null;
    }
  })();
  return loading;
}

const probing = new Set<string>();

/** 연결 하나의 상태를 묻는다(저장된 연결). */
export async function probeServer(id: string): Promise<void> {
  if (probing.has(id)) return;
  probing.add(id);
  const before = state.statuses[id];
  set({ statuses: { ...state.statuses, [id]: { state: 'checking', message: '확인 중…', version: before?.version ?? null, ms: before?.ms ?? null } } });
  try {
    const response = await fetch('/api/servers/test', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id }) });
    const body = await response.json();
    const status: ServerStatus = response.ok
      ? { state: body.ok ? 'online' : 'offline', message: body.message, version: body.version, ms: body.ms }
      : { state: 'offline', message: body?.message ?? '확인하지 못했습니다.', version: null, ms: null };
    set({ statuses: { ...state.statuses, [id]: status } });
  } catch {
    set({ statuses: { ...state.statuses, [id]: { state: 'offline', message: '확인하지 못했습니다.', version: null, ms: null } } });
  } finally {
    probing.delete(id);
  }
}

export function probeAllServers(): void {
  for (const one of state.servers) void probeServer(one.id);
}

type Navigator = { push: (href: string) => void; refresh: () => void };

/**
 * 쓸 서버를 바꾼다 — 이 브라우저에서만. 페이지를 새로 읽지 않고 앱 안에서 옮긴다:
 * 본문은 쓰는 서버가 바뀌면 다시 그려진다(components/admin-shell.tsx 의 main key) — 화면들이 새 서버로 다시 받는다.
 * 서버 쪽 화면도 새 쿠키로 다시 그리도록 refresh 한다. 이미 그 서버면 `href` 로만 간다(객체 나무에서 누른 항목).
 */
export async function selectServer(id: string, router: Navigator, href?: string): Promise<string | null> {
  if (id !== state.activeId) {
    const response = await fetch('/api/servers/select', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id }) });
    const body = await response.json().catch(() => ({}));
    if (!response.ok) return body?.message ?? '서버를 바꾸지 못했습니다.';
    set({ activeId: id });
    if (href) router.push(href);
    router.refresh();
    return null;
  }
  if (href) router.push(href);
  return null;
}
