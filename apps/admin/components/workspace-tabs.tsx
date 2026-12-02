'use client';

import { useEffect, useRef, useSyncExternalStore } from 'react';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import { CircleGauge, Code2, FileText, Layers3, Wand2 } from 'lucide-react';
import { itemOfPath } from '@/lib/navigation';
import { closed, reordered } from '@/lib/shell/bench';
import { TabBar } from '@/lib/shell/tabs';
import { useServers } from '@/components/servers/server-store';
import { useEditSession } from '@/components/edit-session';
import { useT } from '@/lib/i18n/client';
import { pruneTabState } from '@/lib/tab-state';
import { createTranslator, type Translate } from '@/lib/i18n/format';

import { boundTabHref, tabVersion, unboundParams } from '@/lib/servers/tab-binding';

const KOREAN = createTranslator('ko', null);

/**
 * 본문 위의 탭 줄 — 여러 화면(레이어 · 스타일 · 카탈로그 …)을 열어 두고 오간다(관리 화면 고도화 2단계).
 *
 * - 화면을 열면(트리 · 링크 · Ctrl+K) 언제나 새 탭이 된다(이미 열린 같은 화면이면 그 탭으로). 사용자 결정 2026-10-08.
 *   탭이 24개를 넘으면 저장하지 않은 고침이 없는 가장 오래된 탭부터 닫는다.
 * - 탭은 연결에 딸린다. 탭 전환은 연결을 URL에 고정하며 기본 연결 쿠키를 바꾸지 않는다.
 * - 저장하지 않은 고침은 ●(useTabDirty) — 닫을 때 한 번 묻는다. 편집기는 초안을 따로 남기므로 탭을 오가도 고친 것이 남는다.
 * - 탭마다 화면 상태(고른 값 · 입력 · 지도 위치)는 lib/tab-state.ts 가 남겨, 탭을 오가도 그대로 보인다.
 * - 탭 목록은 이 브라우저 탭(sessionStorage)에 남는다. 가운데 단추로 닫고, 끌어서 차례를 바꾼다.
 * - 오른쪽 클릭 메뉴로 다른 탭 · 오른쪽 · 왼쪽 · 저장된 탭 · 모두를 한 번에 닫는다(고침이 있으면 한 번만 묻는다).
 */

export type WorkspaceTab = { key: string; href: string; serverId: string; targetVersion?: string; title: string; hint: string; section: string; pinned: boolean; dirty: boolean };

const MAX_TABS = 24;
const EMPTY = { tabs: [] as WorkspaceTab[], active: '' };
type TabStore = { storage: string; restored: boolean; snapshot: typeof EMPTY; listeners: Set<() => void> };
const stores = new Map<string, TabStore>();
function storeFor(owner: string): TabStore {
  let store = stores.get(owner);
  if (!store) { store = { storage: `tastegeo-admin.tabs:${owner}`, restored: false, snapshot: EMPTY, listeners: new Set() }; stores.set(owner, store); }
  return store;
}
function publish(store: TabStore, tabs: WorkspaceTab[], active: string) {
  store.snapshot = { tabs, active };
  try { sessionStorage.setItem(store.storage, JSON.stringify(store.snapshot)); } catch { /* Memory still applies. */ }
  pruneTabState(tabs.map(one => one.key));
  for (const listen of store.listeners) listen();
}
function useTabs(owner: string) {
  const store = storeFor(owner);
  const state = useSyncExternalStore(listen => { store.listeners.add(listen); return () => { store.listeners.delete(listen); }; }, () => store.snapshot, () => EMPTY);
  return { store, state };
}
function restore(store: TabStore) {
  if (store.restored) return;
  store.restored = true;
  try {
    // Never adopt the legacy unowned tab list into the currently signed-in account.
    const kept = JSON.parse(sessionStorage.getItem(store.storage) ?? 'null') as { tabs?: WorkspaceTab[]; active?: string } | null;
    if (kept && Array.isArray(kept.tabs)) {
      store.snapshot = normalizeAppTabs(kept.tabs.filter(one => typeof one?.key === 'string' && typeof one.href === 'string' && one.href.startsWith('/admin/') && !one.href.includes('\\')).slice(0, MAX_TABS).map(one => ({ ...one, dirty: false })), typeof kept.active === 'string' ? kept.active : '');
    }
  } catch { /* Start empty. */ }
}

/** 주소에서 탭 이름 · 설명 · 묶음을 정한다(이름 매개변수가 있으면 그 이름). */
/** t — 그리는 쪽의 번역 함수(시험 · 기본은 한국어 원문). */
export function describeLocation(pathname: string, search: URLSearchParams, t: Translate = KOREAN): { title: string; hint: string; section: string } {
  const item = itemOfPath(pathname);
  const name = search.get('name');
  const workspace = search.get('workspace');
  const special: Record<string, string> = {
    '/admin/catalog/new-store': t('저장소 마법사'), '/admin/catalog/publish': t('레이어 발행 마법사'), '/admin/catalog/layers/view': t('레이어'), '/admin/catalog/styles/edit': t('스타일'),
    '/admin/servers': t('연결 관리'), '/admin/servers/view': t('서버 연결 요약'), '/admin/servers/compare': t('서버 비교'), '/admin/servers/migration': t('GeoServer 전환'), '/admin/system/account': t('관리자 계정'), '/admin/system/users': t('운영자 계정'), '/admin/system/audit': t('감사 기록'),
  };
  const kind = special[pathname] ?? (item ? t(item.label) : t('화면'));
  const section = pathname.startsWith('/admin/catalog/styles/edit') ? 'style'
    : pathname.startsWith('/admin/catalog/layers/view') ? 'layer'
      : ['/admin/catalog/new-store', '/admin/catalog/publish'].includes(pathname) ? 'wizard'
        : pathname.startsWith('/admin/catalog/') ? 'catalog' : 'page';
  const title = pathname === '/admin/catalog/styles/edit' && search.get('new') === '1' ? t('새 스타일')
    : name ? name
      : workspace && pathname.startsWith('/admin/catalog/') ? `${kind} · ${workspace}` : kind;
  const hint = [kind, workspace ? t('워크스페이스 {0}', workspace) : null, name ? t('이름 {0}', name) : null].filter(Boolean).join(' · ');
  return { title, hint, section };
}

/** 탭 열쇠 — 연결 + 주소(?action= 은 같은 화면 안의 일이므로 뺀다). */
export function tabKey(serverId: string, pathname: string, search: URLSearchParams): { key: string; href: string } {
  const params = unboundParams(search);
  params.delete('action');
  const query = params.toString();
  const href = `${pathname}${query ? `?${query}` : ''}`;
  const owner = appLocation(pathname) ? '' : pathname === '/admin/servers/view' ? params.get('id') || serverId : serverId;
  return { key: `${owner}|${href}`, href };
}

/** Connection management belongs to the application, independently of a chosen server. */
function appLocation(pathname: string): boolean {
  return pathname === '/admin/servers' || (pathname.startsWith('/admin/servers/') && pathname !== '/admin/servers/view');
}

/** Migrate previously server-bound management tabs without losing pin/dirty state. */
export function normalizeAppTabs(current: WorkspaceTab[], activeKey: string): { tabs: WorkspaceTab[]; active: string } {
  const result: WorkspaceTab[] = [];
  let selected = activeKey;
  for (const tab of current) {
    const [pathname, query = ''] = tab.href.split('?');
    const next = appLocation(pathname) ? { ...tab, ...tabKey('', pathname, new URLSearchParams(query)), serverId: '' } : tab;
    if (tab.key === activeKey) selected = next.key;
    const existing = result.find((one) => one.key === next.key);
    if (existing) { existing.pinned ||= next.pinned; existing.dirty ||= next.dirty; }
    else result.push(next);
  }
  return { tabs: result, active: selected };
}

/** 주소가 바뀌면 그 화면을 탭으로 — 이미 열려 있으면 그 탭, 아니면 새 탭. 순수 함수(시험용). */
export function openLocation(current: WorkspaceTab[], _activeKey: string, next: Omit<WorkspaceTab, 'pinned' | 'dirty'>): { tabs: WorkspaceTab[]; active: string } {
  if (current.some((one) => one.key === next.key)) return { tabs: current, active: next.key };
  const fresh: WorkspaceTab = { ...next, pinned: true, dirty: false };
  // 연결을 고르기 전에 연 같은 화면(연결 없음)은 고른 뒤의 탭이 그 자리를 이어받는다 — 같은 화면이 둘 생기지 않게.
  const unbound = current.findIndex((one) => one.href === next.href && (one.serverId === '' || next.serverId === '') && !one.dirty);
  if (unbound >= 0) {
    const list = current.slice();
    list[unbound] = fresh;
    return { tabs: list, active: fresh.key };
  }
  const list = [...current, fresh];
  // 너무 많으면 고침이 남지 않은 가장 오래된 것부터 뺀다.
  while (list.length > MAX_TABS) {
    const drop = list.findIndex((one) => !one.dirty && one.key !== fresh.key);
    if (drop < 0) break;
    list.splice(drop, 1);
  }
  return { tabs: list, active: fresh.key };
}

/** 여러 탭을 닫는다. 지금 탭이 닫히면 메뉴를 연 탭(`focus`)으로, 그것도 닫히면 가까운 왼쪽 · 오른쪽 탭으로. 순수 함수(시험용). */
export function closedMany(current: WorkspaceTab[], activeKey: string, closing: Set<string>, focus: string): { tabs: WorkspaceTab[]; active: string } {
  const rest = current.filter((one) => !closing.has(one.key));
  if (!closing.has(activeKey)) return { tabs: rest, active: activeKey };
  if (rest.some((one) => one.key === focus)) return { tabs: rest, active: focus };
  const at = current.findIndex((one) => one.key === activeKey);
  const left = current.slice(0, at).reverse().find((one) => !closing.has(one.key));
  const right = current.slice(at + 1).find((one) => !closing.has(one.key));
  return { tabs: rest, active: (left ?? right)?.key ?? '' };
}

const ICONS: Record<string, typeof FileText> = { style: Code2, layer: Layers3, wizard: Wand2, catalog: FileText, page: CircleGauge };

/** 화면이 「저장하지 않은 고침」을 알린다 — 그 화면의 탭에 ● 를 달고 고정한다. */
export function useTabDirty(dirty: boolean) {
  const pathname = usePathname();
  const search = useSearchParams();
  const servers = useServers();
  const { owner } = useEditSession();
  const { store, state } = useTabs(owner);
  useEffect(() => {
    const { tabs, active } = store.snapshot;
    if (servers.switchingId || servers.awaitingId || servers.selectionBlocked) return;
    const { key } = tabKey(servers.activeId ?? '', pathname, new URLSearchParams(search.toString()));
    const index = tabs.findIndex((one) => one.key === key);
    if (index < 0 || tabs[index].dirty === dirty) return;
    publish(store, tabs.map((one, at) => (at === index ? { ...one, dirty, pinned: one.pinned || dirty } : one)), active);
  }, [store, state.tabs, dirty, pathname, search, servers.activeId, servers.switchingId, servers.awaitingId, servers.selectionBlocked]);
}

export function WorkspaceTabs() {
  const t = useT();
  const router = useRouter();
  const pathname = usePathname();
  const search = useSearchParams();
  const servers = useServers();
  const { owner, check } = useEditSession();
  const { store, state } = useTabs(owner);
  const leaving = useRef<string | null>(null);
  const location = pathname + '?' + search.toString();

  // 지금 주소를 탭으로.
  useEffect(() => {
    if (servers.switchingId || servers.awaitingId || servers.selectionBlocked) return;
    restore(store);
    const { tabs, active } = store.snapshot;
    // Closing must not register the outgoing screen again while navigation settles.
    if (leaving.current === location) return;
    leaving.current = null;
    if (pathname === '/admin/workspace') {
      publish(store, tabs, '');
      return;
    }
    const params = new URLSearchParams(search.toString());
    const owner = appLocation(pathname) ? '' : pathname === '/admin/servers/view' ? params.get('id') || servers.activeId || '' : servers.activeId || '';
    const { key, href } = tabKey(owner, pathname, params);
    const { title, hint, section } = describeLocation(pathname, params, t);
    const serverName = servers.servers.find((one) => one.id === owner)?.name;
    const next = openLocation(tabs, active, { key, href, serverId: owner, targetVersion: tabVersion(params), title: pathname === '/admin/servers/view' && serverName ? `${title} · ${serverName}` : title, hint: serverName ? t('{0}\n연결: {1}', hint, serverName) : hint, section });
    publish(store, next.tabs, next.active);
  }, [store, pathname, search, location, servers.activeId, servers.servers, servers.switchingId, servers.awaitingId, servers.selectionBlocked, t]);

  const go = (tab: WorkspaceTab) => {
    if (tab.serverId && !appLocation(tab.href.split('?')[0])) router.push(boundTabHref(tab.href, tab.serverId, tab.targetVersion ?? ''));
    else router.push(tab.href);
  };

  const onActive = async (key: string) => { if (!await check()) return; const { tabs, active } = store.snapshot; const tab = tabs.find((one) => one.key === key); if (tab && key !== active) go(tab); };
  const onClose = async (key: string) => {
    if (!await check()) return;
    const { tabs, active } = store.snapshot;
    const tab = tabs.find((one) => one.key === key);
    if (!tab) return;
    if (tab.dirty && !window.confirm(t('「{0}」에 저장하지 않은 고침이 있습니다. 닫을까요? (초안은 보존합니다)', tab.title))) return;
    const wasActive = key === active;
    if (wasActive) leaving.current = location;
    const next = closed(tabs, active, key);
    publish(store, next.tabs, next.active);
    if (wasActive) {
      const neighbour = next.tabs.find((one) => one.key === next.active);
      if (neighbour) go(neighbour); else router.replace('/admin/workspace');
    }
  };
  const onCloseMany = async (keys: string[], focus: string) => {
    if (!await check()) return;
    const { tabs, active } = store.snapshot;
    const doomed = tabs.filter((one) => keys.includes(one.key));
    const dirty = doomed.filter((one) => one.dirty);
    // 고침이 있는 탭은 한 번에 묻고, 아니라면 그것들은 남긴다.
    const dropDirty = dirty.length > 0 && window.confirm(t('저장하지 않은 고침이 있는 탭 {0}개도 닫을까요? (초안은 보존합니다)', dirty.length));
    const closing = new Set(doomed.filter((one) => !one.dirty || dropDirty).map((one) => one.key));
    if (closing.size === 0) return;
    const next = closedMany(tabs, active, closing, focus);
    const activeChanged = next.active !== active;
    if (activeChanged) leaving.current = location;
    publish(store, next.tabs, next.active);
    if (activeChanged) {
      const shown = next.tabs.find((one) => one.key === next.active);
      if (shown) go(shown); else router.replace('/admin/workspace');
    }
  };
  const onPin = (key: string) => { const { tabs, active } = store.snapshot; publish(store, tabs.map((one) => (one.key === key ? { ...one, pinned: true } : one)), active); };
  const onReorder = (from: string, to: string) => { const { tabs, active } = store.snapshot; publish(store, reordered(tabs, from, to), active); };

  if (state.tabs.length === 0) return null;
  return (
    <TabBar
      tabs={state.tabs.map((one) => {
        const Icon = ICONS[one.section] ?? FileText;
        return { key: one.key, title: one.title, hint: one.hint, preview: !one.pinned, dirty: one.dirty, icon: <Icon size={13} aria-hidden="true" />, tone: one.serverId === servers.activeId || !one.serverId ? 'var(--accent)' : 'var(--muted)' };
      })}
      active={state.active}
      onActive={onActive}
      onClose={onClose}
      onCloseMany={onCloseMany}
      onPin={onPin}
      onReorder={onReorder}
    />
  );
}
