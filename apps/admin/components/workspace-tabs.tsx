'use client';

import { useEffect, useSyncExternalStore } from 'react';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import { CircleGauge, Code2, FileText, Layers3, Wand2 } from 'lucide-react';
import { itemOfPath } from '@/lib/navigation';
import { closed, reordered } from '@/lib/shell/bench';
import { TabBar } from '@/lib/shell/tabs';
import { selectServer, useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { createTranslator, type Translate } from '@/lib/i18n/format';

const KOREAN = createTranslator('ko', null);

/**
 * 본문 위의 탭 줄 — 여러 화면(레이어 · 스타일 · 카탈로그 …)을 열어 두고 오간다(관리 화면 고도화 2단계).
 *
 * - 화면을 열면(트리 · 링크 · Ctrl+K) 탭이 된다. VS Code 처럼 처음엔 미리보기 탭(기울임)이라 다른 화면을 열면 그 자리가 바뀌고,
 *   탭을 두 번 누르거나 그 화면에서 고치기 시작하면 고정된다.
 * - 레이어 · 스타일 상세(목록에서 고른 하나)는 고를 때마다 새 고정 탭으로 연다 — 목록 탭은 그대로 남는다.
 * - 탭은 연결에 딸린다. 다른 연결의 탭을 누르면 그 연결로 바꾸고 연다.
 * - 저장하지 않은 고침은 ●(useTabDirty) — 닫을 때 한 번 묻는다. 편집기는 초안을 따로 남기므로 탭을 오가도 고친 것이 남는다.
 * - 탭 목록은 이 브라우저 탭(sessionStorage)에 남는다. 가운데 단추로 닫고, 끌어서 차례를 바꾼다.
 */

export type WorkspaceTab = { key: string; href: string; serverId: string; title: string; hint: string; section: string; pinned: boolean; dirty: boolean };

const STORAGE = 'tastegeo-admin.tabs';
const MAX_TABS = 24;

let tabs: WorkspaceTab[] = [];
let active = '';
let restored = false;
const listeners = new Set<() => void>();
let snapshot = { tabs, active };

function emit() {
  snapshot = { tabs, active };
  try { sessionStorage.setItem(STORAGE, JSON.stringify(snapshot)); } catch { /* 남기지 못해도 이번 화면은 그대로 */ }
  for (const listen of listeners) listen();
}
function subscribe(listen: () => void) { listeners.add(listen); return () => listeners.delete(listen); }
const EMPTY = { tabs: [] as WorkspaceTab[], active: '' };
function useTabs() { return useSyncExternalStore(subscribe, () => snapshot, () => EMPTY); }

function restore() {
  if (restored) return;
  restored = true;
  try {
    const kept = JSON.parse(sessionStorage.getItem(STORAGE) ?? 'null') as { tabs?: WorkspaceTab[]; active?: string } | null;
    if (kept && Array.isArray(kept.tabs)) {
      tabs = kept.tabs.filter((one) => typeof one?.key === 'string' && typeof one.href === 'string').slice(0, MAX_TABS).map((one) => ({ ...one, dirty: false }));
      active = typeof kept.active === 'string' ? kept.active : '';
    }
  } catch { /* 처음처럼 */ }
}

/** 주소에서 탭 이름 · 설명 · 묶음을 정한다(이름 매개변수가 있으면 그 이름). */
/** t — 그리는 쪽의 번역 함수(시험 · 기본은 한국어 원문). */
export function describeLocation(pathname: string, search: URLSearchParams, t: Translate = KOREAN): { title: string; hint: string; section: string } {
  const item = itemOfPath(pathname);
  const name = search.get('name');
  const workspace = search.get('workspace');
  const special: Record<string, string> = {
    '/admin/catalog/new-store': t('저장소 마법사'), '/admin/catalog/layers/view': t('레이어'), '/admin/catalog/styles/edit': t('스타일'),
    '/admin/servers': t('연결 관리'), '/admin/servers/compare': t('서버 비교'), '/admin/servers/migration': t('마이그레이션 점검'), '/admin/system/account': t('관리자 계정'), '/admin/system/users': t('운영자 계정'), '/admin/system/audit': t('감사 기록'),
  };
  const kind = special[pathname] ?? (item ? t(item.label) : t('화면'));
  const section = pathname.startsWith('/admin/catalog/styles/edit') ? 'style'
    : pathname.startsWith('/admin/catalog/layers/view') ? 'layer'
      : pathname === '/admin/catalog/new-store' ? 'wizard'
        : pathname.startsWith('/admin/catalog/') ? 'catalog' : 'page';
  const title = pathname === '/admin/catalog/styles/edit' && search.get('new') === '1' ? t('새 스타일')
    : name ? name
      : workspace && pathname.startsWith('/admin/catalog/') ? `${kind} · ${workspace}` : kind;
  const hint = [kind, workspace ? t('워크스페이스 {0}', workspace) : null, name ? t('이름 {0}', name) : null].filter(Boolean).join(' · ');
  return { title, hint, section };
}

/** 탭 열쇠 — 연결 + 주소(?action= 은 같은 화면 안의 일이므로 뺀다). */
export function tabKey(serverId: string, pathname: string, search: URLSearchParams): { key: string; href: string } {
  const params = new URLSearchParams(search);
  params.delete('action');
  const query = params.toString();
  const href = `${pathname}${query ? `?${query}` : ''}`;
  return { key: `${serverId}|${href}`, href };
}

/** 고를 때마다 새 탭으로 여는 상세 화면 — 레이어 · 스타일. */
const DETAIL_SECTIONS = new Set(['layer', 'style']);

/** 주소가 바뀌면 그 화면을 탭으로 — 있으면 그 탭, 상세 화면은 새 고정 탭, 아니면 미리보기 탭 자리를 바꾸거나 새로. 순수 함수(시험용). */
export function openLocation(current: WorkspaceTab[], activeKey: string, next: Omit<WorkspaceTab, 'pinned' | 'dirty'>): { tabs: WorkspaceTab[]; active: string } {
  if (current.some((one) => one.key === next.key)) return { tabs: current, active: next.key };
  const detail = DETAIL_SECTIONS.has(next.section);
  const fresh: WorkspaceTab = { ...next, pinned: detail, dirty: false };
  const preview = detail ? -1 : current.findIndex((one) => one.key === activeKey && !one.pinned && !one.dirty);
  if (preview >= 0) {
    const list = current.slice();
    list[preview] = fresh;
    return { tabs: list, active: fresh.key };
  }
  const list = [...current, fresh];
  // 너무 많으면 고정하지 않은 가장 오래된 것부터 뺀다.
  while (list.length > MAX_TABS) {
    const drop = list.findIndex((one) => !one.pinned && !one.dirty && one.key !== fresh.key);
    if (drop < 0) break;
    list.splice(drop, 1);
  }
  return { tabs: list, active: fresh.key };
}

const ICONS: Record<string, typeof FileText> = { style: Code2, layer: Layers3, wizard: Wand2, catalog: FileText, page: CircleGauge };

/** 화면이 「저장하지 않은 고침」을 알린다 — 그 화면의 탭에 ● 를 달고 고정한다. */
export function useTabDirty(dirty: boolean) {
  const pathname = usePathname();
  const search = useSearchParams();
  const servers = useServers();
  useEffect(() => {
    const { key } = tabKey(servers.activeId ?? '', pathname, new URLSearchParams(search.toString()));
    const index = tabs.findIndex((one) => one.key === key);
    if (index < 0 || tabs[index].dirty === dirty) return;
    tabs = tabs.map((one, at) => (at === index ? { ...one, dirty, pinned: one.pinned || dirty } : one));
    emit();
  }, [dirty, pathname, search, servers.activeId]);
}

export function WorkspaceTabs() {
  const t = useT();
  const router = useRouter();
  const pathname = usePathname();
  const search = useSearchParams();
  const servers = useServers();
  const state = useTabs();

  // 지금 주소를 탭으로.
  useEffect(() => {
    restore();
    const params = new URLSearchParams(search.toString());
    const { key, href } = tabKey(servers.activeId ?? '', pathname, params);
    const { title, hint, section } = describeLocation(pathname, params, t);
    const serverName = servers.servers.find((one) => one.id === servers.activeId)?.name;
    const next = openLocation(tabs, active, { key, href, serverId: servers.activeId ?? '', title, hint: serverName ? t('{0}\n연결: {1}', hint, serverName) : hint, section });
    tabs = next.tabs; active = next.active;
    emit();
  }, [pathname, search, servers.activeId, servers.servers, t]);

  const go = (tab: WorkspaceTab) => {
    if (tab.serverId && tab.serverId !== servers.activeId && servers.servers.some((one) => one.id === tab.serverId)) void selectServer(tab.serverId, router, tab.href);
    else router.push(tab.href);
  };

  const onActive = (key: string) => { const tab = tabs.find((one) => one.key === key); if (tab && key !== active) go(tab); };
  const onClose = (key: string) => {
    const tab = tabs.find((one) => one.key === key);
    if (!tab) return;
    if (tab.dirty && !window.confirm(t('「{0}」에 저장하지 않은 고침이 있습니다. 닫을까요? (초안은 지웁니다)', tab.title))) return;
    if (tab.dirty) { try { sessionStorage.removeItem(`tastegeo-admin.draft:${tab.serverId}|${tab.href}`); } catch { /* 없음 */ } }
    const wasActive = key === active;
    const next = closed(tabs, active, key);
    tabs = next.tabs; active = next.active;
    emit();
    if (wasActive) {
      const neighbour = tabs.find((one) => one.key === active);
      if (neighbour) go(neighbour); else router.push('/admin/dashboard');
    }
  };
  const onPin = (key: string) => { tabs = tabs.map((one) => (one.key === key ? { ...one, pinned: true } : one)); emit(); };
  const onReorder = (from: string, to: string) => { tabs = reordered(tabs, from, to); emit(); };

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
      onPin={onPin}
      onReorder={onReorder}
    />
  );
}
