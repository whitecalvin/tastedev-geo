'use client';

import { useCallback, useState, useSyncExternalStore, type Dispatch, type SetStateAction } from 'react';
import { usePathname, useSearchParams } from 'next/navigation';
import { currentActiveId, useServers } from '@/components/servers/server-store';
import { useEditSession } from '@/components/edit-session';
import { editStorageKey, isEditFieldKey } from '@/lib/edit-storage';

// 탭마다의 화면 상태 — 탭을 오가면 화면이 새로 그려지므로(페이지가 내려갔다 올라옴), 고른 값 · 입력한 값을 탭 열쇠
// (연결 + 주소, components/workspace-tabs.tsx 의 tabKey)별로 메모리와 sessionStorage 에 남겨 돌아오면 그대로 보인다.
// 탭을 닫으면 그 탭의 상태도 지운다(dropTabState). 비밀번호 같은 비밀 값은 남기지 않는다(쓰는 쪽이 이 훅을 쓰지 않는다).

import { unboundParams } from '@/lib/servers/tab-binding';
import { tr } from '@/lib/i18n/client';

const PREFIX = 'tastegeo-admin.tab:';
const MAX_VALUE_CHARS = 200_000;

const values = new Map<string, unknown>();
// 열쇠마다 듣는 화면 — 한 값이 바뀌면 그 값을 쓰는 화면만 다시 그린다(다른 칸이 덩달아 다시 그려지며 입력이 되돌아가지 않게).
const listeners = new Map<string, Set<() => void>>();
function subscribeKey(storageKey: string, listen: () => void) {
  const set = listeners.get(storageKey) ?? new Set<() => void>();
  set.add(listen);
  listeners.set(storageKey, set);
  return () => { set.delete(listen); if (set.size === 0) listeners.delete(storageKey); };
}
function emit(storageKey: string) { for (const listen of [...(listeners.get(storageKey) ?? [])]) listen(); }

/** 탭 열쇠 — workspace-tabs.tsx 의 tabKey 와 같은 꼴(?action= 은 뺀다). */
export function tabStateKey(serverId: string, pathname: string, search: URLSearchParams): string {
  const params = unboundParams(search);
  params.delete('action');
  const query = params.toString();
  return `${serverId}|${pathname}${query ? `?${query}` : ''}`;
}

function load(storageKey: string): unknown {
  try {
    const raw = sessionStorage.getItem(storageKey);
    return raw === null ? undefined : JSON.parse(raw) as unknown;
  } catch { return undefined; }
}

/** 연결이 아직 정해지지 않았을 때(첫 화면) 고른 값의 열쇠 — 연결이 정해지면 그 연결의 열쇠로 옮긴다. */
function pendingKey(storageKey: string): string | null {
  if (!storageKey.startsWith(PREFIX)) return null;
  const rest = storageKey.slice(PREFIX.length);
  const cut = rest.indexOf('|');
  return cut > 0 ? `${PREFIX}${rest.slice(cut)}` : null;
}

function read(storageKey: string): unknown {
  if (values.has(storageKey) && values.get(storageKey) !== undefined) return values.get(storageKey);
  let value = load(storageKey);
  const pending = pendingKey(storageKey);
  if (value === undefined && pending) {
    const early = values.has(pending) ? values.get(pending) : load(pending);
    if (early !== undefined) {
      value = early;
      values.delete(pending);
      try { sessionStorage.removeItem(pending); sessionStorage.setItem(storageKey, JSON.stringify(early)); } catch { /* 메모리에는 남는다 */ }
    }
  }
  values.set(storageKey, value);
  return value;
}

function write(storageKey: string, value: unknown, strict = false) {
  if (strict) {
    const text = JSON.stringify(value);
    if (text === undefined || text.length > MAX_VALUE_CHARS) throw new Error(tr('저장 의도 보관 한도를 초과했습니다. 변경을 나누어 저장하세요.'));
    try { sessionStorage.setItem(storageKey, text); }
    catch { throw new Error(tr('저장 의도를 브라우저에 보관하지 못했습니다. 저장 요청을 보내지 않았습니다.')); }
    values.set(storageKey, value); emit(storageKey); return;
  }
  values.set(storageKey, value);
  try {
    const text = JSON.stringify(value);
    if (text === undefined || text.length > MAX_VALUE_CHARS) {
      sessionStorage.removeItem(storageKey);
      if (text !== undefined) window.dispatchEvent(new CustomEvent('tastegeo-draft-storage-failed', { detail: storageKey }));
    }
    else sessionStorage.setItem(storageKey, text);
  } catch { window.dispatchEvent(new CustomEvent('tastegeo-draft-storage-failed', { detail: storageKey })); }
  emit(storageKey);
}

export function discardEditFields(owner: string, ids?: readonly string[]) {
  const tab = tabStateKey(currentActiveId() ?? '', window.location.pathname, new URLSearchParams(window.location.search));
  const keys = new Set(values.keys());
  try { for (let i = 0; i < sessionStorage.length; i++) { const key = sessionStorage.key(i); if (key) keys.add(key); } } catch { /* memory still applies */ }
  for (const key of keys) if (isEditFieldKey(key, owner, tab, ids)) write(key, null);
}

/** Explicit draft removal must clear both persistence and the mounted app's cache. */
export function removeDraftKeys(keys: readonly string[]) {
  for (const key of keys) {
    sessionStorage.removeItem(key);
    values.delete(key);
    emit(key);
  }
}

/** 열린 탭 열쇠에 없는 탭의 상태를 지운다(탭을 닫거나 오래된 탭이 밀려났을 때). */
export function pruneTabState(openKeys: Iterable<string>) {
  const open = new Set(openKeys);
  if (open.size === 0) return;
  const belongs = (storageKey: string) => {
    const rest = storageKey.slice(PREFIX.length);
    // 연결이 정해지기 전에 남긴 값은 옮겨 갈 때까지 둔다.
    if (rest.startsWith('|')) return true;
    const cut = rest.lastIndexOf('#');
    return open.has(cut < 0 ? rest : rest.slice(0, cut));
  };
  for (const storageKey of [...values.keys()]) if (storageKey.startsWith(PREFIX) && !belongs(storageKey)) values.delete(storageKey);
  try {
    const stale: string[] = [];
    for (let index = 0; index < sessionStorage.length; index += 1) {
      const storageKey = sessionStorage.key(index);
      if (storageKey?.startsWith(PREFIX) && !belongs(storageKey)) stale.push(storageKey);
    }
    for (const storageKey of stale) sessionStorage.removeItem(storageKey);
  } catch { /* 없음 */ }
}

/**
 * useState 와 같은 꼴이되 값이 이 탭에 남는다 — 다른 탭에 갔다 돌아와도 그대로. name 은 화면 안에서 겹치지 않게.
 * 처음 그릴 때(서버 · 수화)는 initial, 그 뒤 남은 값이 있으면 그 값.
 */
export function useTabState<T>(name: string, initial: T, requestedOwner?: string, strict = false): [T, Dispatch<SetStateAction<T>>] {
  const session = useEditSession();
  const owner = requestedOwner ?? session.owner;
  const [fallback] = useState(() => initial);
  const pathname = usePathname();
  const search = useSearchParams();
  const servers = useServers();
  const makeKey = (server: string, query: string) => {
    const tab = tabStateKey(server, pathname, new URLSearchParams(query));
    return owner ? editStorageKey(owner, tab, name) : `${PREFIX}${tab}#${name}`;
  };
  const storageKey = makeKey(servers.activeId ?? '', search.toString());
  const subscribe = useCallback((listen: () => void) => subscribeKey(storageKey, listen), [storageKey]);
  const stored = useSyncExternalStore(subscribe, () => read(storageKey), () => undefined);
  const value = stored === undefined ? fallback : stored as T;
  const renderedServer = servers.activeId ?? '';
  const renderedQuery = search.toString();
  const setValue = useCallback<Dispatch<SetStateAction<T>>>((next) => {
    // 수화 전에 바꾼 값(React 가 수화 때 다시 알린다)은 그린 때의 열쇠가 아직 덜 정해져 있다(연결 · 물음 없음).
    // 그때만 지금 주소와 연결로 열쇠를 정한다 — 늦게 끝난 요청이 다른 탭에 쓰지 않도록 평소에는 그린 때의 열쇠.
    let key = storageKey;
    if (typeof window !== 'undefined' && window.location.pathname === pathname && (!renderedServer || (!renderedQuery && window.location.search))) {
      const tab = tabStateKey(renderedServer || currentActiveId() || '', pathname, new URLSearchParams(window.location.search));
      key = owner ? editStorageKey(owner, tab, name) : `${PREFIX}${tab}#${name}`;
    }
    const current = read(key);
    const base = current === undefined ? fallback : current as T;
    const resolved = typeof next === 'function' ? (next as (previous: T) => T)(base) : next;
    if (Object.is(resolved, base)) return;
    write(key, resolved, strict);
  // initial 은 처음 값으로만 쓴다(바뀌어도 남은 값이 앞선다).
  }, [storageKey, pathname, renderedServer, renderedQuery, name, owner, strict, fallback]);
  return [value, setValue];
}
