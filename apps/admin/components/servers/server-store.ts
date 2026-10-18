'use client';

// 서버 연결의 브라우저 쪽 저장소 — 맨 위 줄의 서버 고르기 · 레일 "서버" 의 탐색기 · 연결 관리 화면이 같은 상태를 본다.
// 목록은 /api/servers, 상태는 연결마다 /api/servers/test 로 묻는다(탐색기 · 관리 화면이 보일 때, 1분마다).

import { createContext, useContext, useEffect, useSyncExternalStore } from 'react';
import type { ServerConnectionView } from '@/lib/servers/kinds';
import { tr } from '@/lib/i18n/client';

export type ServerStatus = { state: 'checking' | 'online' | 'offline'; message: string; version: string | null; ms: number | null; checkedAt?: number };

type State = {
  loaded: boolean;
  servers: ServerConnectionView[];
  /** 고른 연결 — 고르기 전이면 null(어느 서버에도 묻지 않는다). */
  activeId: string | null;
  editable: boolean;
  statuses: Record<string, ServerStatus>;
  error: string | null;
  /** 복사한 연결(이 탭에서만) — 붙여넣으면 서버가 같은 설정 · 비밀 값으로 새 연결을 만든다. */
  copied: { id: string; name: string } | null;
};

const INITIAL: State = { loaded: false, servers: [], activeId: null, editable: false, statuses: {}, error: null, copied: null };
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

// 첫 화면에 실린 목록(app/admin/layout.tsx → AdminShell). 받기 전에도 트리가 「불러오는 중」 없이 바로 그려진다.
export type InitialServers = { servers: ServerConnectionView[]; activeId: string | null; editable: boolean };
export const InitialServersContext = createContext<State>(INITIAL);
export function initialState(initial: InitialServers): State {
  return { ...INITIAL, loaded: true, servers: initial.servers, activeId: initial.activeId, editable: initial.editable };
}

/** 브라우저 저장소를 첫 화면의 목록으로 한 번 채운다(이미 받았으면 그대로). AdminShell 이 부른다. */
export function useSeedServers(seed: State) {
  useEffect(() => {
    if (!state.loaded) set({ loaded: true, servers: seed.servers, activeId: seed.activeId, editable: seed.editable });
  }, [seed]);
}

export function useServers(): State {
  const seed = useContext(InitialServersContext);
  return useSyncExternalStore(subscribe, () => (state.loaded ? state : seed), () => seed);
}

export function activeServer(current: State = state): ServerConnectionView | undefined {
  return current.servers.find((one) => one.id === current.activeId);
}

/** 연결 복사 — 이 탭에 id 만 적어 둔다(비밀 값은 브라우저로 오지 않는다). */
export function copyServer(one: { id: string; name: string }): void {
  set({ copied: { id: one.id, name: one.name } });
}

/** 연결 붙여넣기 — 복사한 연결을 「<이름> 사본」으로 하나 더 만든다(/api/servers/<id>/copy). */
export async function pasteServer(): Promise<{ error: string | null; created?: ServerConnectionView }> {
  const source = state.copied;
  if (!source) return { error: tr('복사한 연결이 없습니다.') };
  const response = await fetch(`/api/servers/${encodeURIComponent(source.id)}/copy`, { method: 'POST' });
  const body = await response.json().catch(() => ({}));
  if (!response.ok) return { error: body?.message ?? tr('붙여넣지 못했습니다.') };
  await refreshServers();
  void probeServer(body.server.id);
  return { error: null, created: body.server as ServerConnectionView };
}

/** 지금 고른 연결 id(렌더 밖에서 읽기). */
export function currentActiveId(): string | null { return state.activeId; }

/** 연결의 종류(렌더 밖에서 — 레이어 그룹 문서 꼴을 고를 때). */
export function connectionKindOf(id: string): ServerConnectionView['kind'] | undefined { return state.servers.find((one) => one.id === id)?.kind; }
export function connectionNameOf(id: string): string | undefined { return state.servers.find((one) => one.id === id)?.name; }

/** 목록을 다시 받는다. */
export function refreshServers(): Promise<void> {
  if (loading) return loading;
  loading = (async () => {
    try {
      const response = await fetch('/api/servers', { cache: 'no-store' });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.message ?? tr('연결 목록을 받지 못했습니다.'));
      set({ loaded: true, servers: body.servers, activeId: body.activeId, editable: body.editable, error: null });
    } catch (error) {
      set({ loaded: true, error: error instanceof Error ? error.message : tr('연결 목록을 받지 못했습니다.') });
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
  set({ statuses: { ...state.statuses, [id]: { state: 'checking', message: tr('확인 중…'), version: before?.version ?? null, ms: before?.ms ?? null, checkedAt: before?.checkedAt } } });
  try {
    const response = await fetch('/api/servers/test', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id }) });
    const body = await response.json();
    const status: ServerStatus = response.ok
      ? { state: body.ok ? 'online' : 'offline', message: body.message, version: body.version, ms: body.ms, checkedAt: Date.now() }
      : { state: 'offline', message: body?.message ?? tr('확인하지 못했습니다.'), version: null, ms: null, checkedAt: Date.now() };
    set({ statuses: { ...state.statuses, [id]: status } });
  } catch {
    set({ statuses: { ...state.statuses, [id]: { state: 'offline', message: tr('확인하지 못했습니다.'), version: null, ms: null, checkedAt: Date.now() } } });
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
    if (!response.ok) return body?.message ?? tr('연결을 바꾸지 못했습니다.');
    set({ activeId: id });
    if (href) router.push(href);
    router.refresh();
    return null;
  }
  if (href) router.push(href);
  return null;
}
