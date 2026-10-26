'use client';

import { ConnectionBoundary } from '@/components/servers/connection-boundary';

import Link from 'next/link';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import { BookOpen, LogOut, Menu, Moon, Search, Sun, X } from 'lucide-react';
import { groupOfPath, isActivePath, itemOfPath, navGroups, navItems } from '@/lib/navigation';
import { ROLE_LABEL, type Role } from '@/lib/auth/roles';
import { useTheme } from '@/lib/shell/rail';
import { useKeptSize } from '@/lib/shell/sizing';
import { AnnouncementBell } from '@/components/announcements/announcement-bell';
import { LanguagePicker } from '@/components/language-picker';
import { ServerExplorer } from '@/components/servers/server-explorer';
import { WorkspaceTabs } from '@/components/workspace-tabs';
import { BottomDrawer } from '@/components/bottom-drawer';
import { PropertyPanel } from '@/components/property-panel';
import { installRequestLog } from '@/components/request-log';
import { BulkHost } from '@/components/bulk-actions';
import { BundleImportHost } from '@/components/catalog-bundle';
import { SnapshotsHost } from '@/components/catalog-snapshots';
import { ServerSwitcher } from '@/components/servers/server-switcher';
import { activeServer, useServers, useSelectionNavigation, type ServerStatus, initialState, InitialServersContext, type InitialServers, useSeedServers } from '@/components/servers/server-store';
import { AnnouncementPreferenceToggle } from '@/components/announcements/announcement-preference-toggle';
import { AnnouncementStrip } from '@/components/announcements/announcement-strip';
import { useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';

type Props = { children: React.ReactNode; user: { displayName: string; username: string; role: Role }; initialServers: InitialServers };
type ServerState = 'none' | 'loading' | 'healthy' | 'degraded' | 'offline';

/** 왼쪽 판의 처음 너비와 끌 수 있는 범위(px). */
const SIDE = { start: 248, least: 200, most: 420 } as const;
/** 오른쪽 속성 판의 처음 너비와 끌 수 있는 범위(px). */
const PROPS = { start: 300, least: 240, most: 560 } as const;

/** 켜고 끄는 판(속성 · 서랍) — 브라우저에 남긴다. 처음 그림은 서버와 같게(닫힘) 하고 붙은 뒤 되살린다. */
function useKeptToggle(key: string, fallback: boolean): [boolean, () => void] {
  const [value, setValue] = useState(fallback);
  useEffect(() => {
    queueMicrotask(() => { try { const kept = localStorage.getItem(key); if (kept !== null) setValue(kept === '1'); } catch { /* 처음 값 */ } });
  }, [key]);
  const toggle = useCallback(() => setValue((current) => {
    try { localStorage.setItem(key, current ? '0' : '1'); } catch { /* 남기지 못해도 그대로 */ }
    return !current;
  }), [key]);
  return [value, toggle];
}

const serverLabels: Record<ServerState, string> = { none: k('연결을 고르세요'), loading: k('확인 중'), healthy: k('정상'), degraded: k('일부 장애'), offline: k('연결 안 됨') };

function useServerState(activeId: string | null) {
  const [state, setState] = useState<ServerState>('loading');
  useEffect(() => {
    // 고른 연결이 없으면 묻지 않는다(첫 화면은 연결 고르기).
    if (!activeId) return;
    let active = true;
    const check = () => fetch('/api/tastegeo/status', { cache: 'no-store' })
      .then((response) => response.json() as Promise<{ state?: ServerState }>)
      .then((data) => { if (active) setState(data.state ?? 'offline'); })
      .catch(() => { if (active) setState('offline'); });
    void check();
    const timer = window.setInterval(check, 60_000);
    return () => { active = false; window.clearInterval(timer); };
  }, [activeId]);
  return activeId ? state : 'none';
}

/** 메뉴 찾기 — Ctrl+K(맥 ⌘K) 또는 맨 위 줄의 찾기 단추. ↑↓ 로 고르고 Enter 로 간다. */
function usePalette() {
  const t = useT();
  const router = useRouter();
  const dialogRef = useRef<HTMLDialogElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const listId = useId();
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const found = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? navItems.filter((item) => `${item.group} ${item.label} ${t(item.group)} ${t(item.label)}`.toLowerCase().includes(q)) : navItems;
  }, [query, t]);

  const open = useCallback(() => {
    setQuery(''); setActive(0);
    dialogRef.current?.showModal();
    inputRef.current?.focus();
  }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        if (dialogRef.current?.open) dialogRef.current.close(); else open();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open]);

  const go = (href: string) => { dialogRef.current?.close(); router.push(href); };
  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === 'ArrowDown') { event.preventDefault(); setActive((value) => Math.min(found.length - 1, value + 1)); }
    if (event.key === 'ArrowUp') { event.preventDefault(); setActive((value) => Math.max(0, value - 1)); }
    if (event.key === 'Enter' && found[active]) { event.preventDefault(); go(found[active].href); }
  };

  const dialog = (
    <dialog ref={dialogRef} aria-label={t('메뉴 찾기')} className="mx-auto mt-[12vh] w-[min(36rem,calc(100vw-2rem))] border border-line bg-surface p-0 text-ink shadow-[var(--shadow-deep)]" onClick={(event) => { if (event.target === dialogRef.current) dialogRef.current?.close(); }}>
      <div className="flex items-center gap-2 border-b border-line px-3">
        <Search size={16} className="text-muted" aria-hidden="true" />
        <input ref={inputRef} role="combobox" aria-expanded="true" aria-controls={listId} aria-activedescendant={found[active] ? `${listId}-${active}` : undefined} value={query} onChange={(event) => { setQuery(event.target.value); setActive(0); }} onKeyDown={onKeyDown} placeholder={t('화면 찾기 — 레이어, 스타일, WMS …')} className="h-12 flex-1 bg-transparent text-sm outline-none" />
        <kbd className="rounded-sm border border-line px-1.5 text-[11px] text-muted">Esc</kbd>
      </div>
      <ul id={listId} role="listbox" className="max-h-80 overflow-y-auto py-1">
        {found.length === 0 ? <li className="px-4 py-3 text-sm text-muted">{t('맞는 화면이 없습니다.')}</li> : found.map((item, index) => (
          <li key={item.href} id={`${listId}-${index}`} role="option" aria-selected={index === active} onMouseEnter={() => setActive(index)} onClick={() => go(item.href)} className={`flex cursor-pointer items-center gap-3 px-4 py-2 text-sm ${index === active ? 'bg-[var(--bg-chosen)] text-ink' : 'text-[var(--ink-soft)]'}`}>
            <item.icon size={16} className={index === active ? 'text-accent' : 'text-muted'} aria-hidden="true" />
            <span>{t(item.label)}</span>
            <span className="ml-auto text-xs text-muted">{t(item.group)}</span>
          </li>
        ))}
      </ul>
    </dialog>
  );
  return { open, dialog };
}

function LogoutButton({ variant }: { variant: 'top' | 'bar' }) {
  const t = useT();
  return (
    <form action="/api/auth/logout" method="post">
      {variant === 'top'
        ? <button type="submit" className="flex h-[28px] items-center gap-1.5 rounded-md border border-line px-2.5 text-[12px] text-muted hover:border-muted hover:text-ink"><LogOut size={14} aria-hidden="true" />{t('로그아웃')}</button>
        : <button type="submit" aria-label={t('로그아웃')} className="-mr-2 flex size-11 items-center justify-center text-muted hover:text-ink"><LogOut size={18} aria-hidden="true" /></button>}
    </form>
  );
}

/**
 * AdminShell — tastedev-admin 의 셸 꼴(사용자 결정 2026-10-02 "웹 관리자를 tastedev-admin 처럼").
 *  - 넓은 화면(1024px~): 맨 위 줄(상표 · 찾기 · 서버 상태 · 사용자) → 레일(묶음) · 왼쪽 판(화면 나무) · 무대(본문) → 상태 줄.
 *    무대만 스크롤한다. 빛깔은 app/shell.css(어두운 쪽 기본, 레일 맨 아래에서 밝은 쪽).
 *  - 좁은 화면: 위 막대(심볼 · 지금 화면 · 찾기 · 메뉴 · 로그아웃) + 본문, 메뉴는 아래에서 올라오는 시트.
 */
export function AdminShell({ children, user, initialServers }: Props) {
  // 첫 화면에 실린 연결 목록 — 트리 · 고르기가 「불러오는 중」 없이 바로 그려지고, 브라우저 저장소도 이것으로 시작한다.
  const seed = useMemo(() => initialState(initialServers), [initialServers]);
  useSeedServers(seed);
  return (
    <InitialServersContext.Provider value={seed}>
      <Shell user={user}>{children}</Shell>
    </InitialServersContext.Provider>
  );
}

function Shell({ children, user }: Omit<Props, 'initialServers'>) {
  const t = useT();
  const pathname = usePathname();
  const servers = useServers();
  const selectionRouter = useRouter();
  const selectionSearch = useSearchParams().toString();
  useSelectionNavigation(selectionRouter, pathname, selectionSearch);
  const server = useServerState(servers.activeId);
  // 본문은 쓰는 서버나 주소의 물음(?workspace= …)이 바뀌면 새로 그린다 — 앱 안에서 옮겨도 화면들이 새로 받는다(페이지를 다시 읽지 않고).
  // ?action=(만들기 · 수정 · 삭제 창 열기)은 같은 화면 안의 일이므로 다시 그리지 않는다.
  const searchParams = useSearchParams();
  const query = useMemo(() => { const params = new URLSearchParams(searchParams.toString()); params.delete('action'); return params.toString(); }, [searchParams]);
  const currentServer = activeServer(servers);
  const serverName = currentServer?.name ?? t('서버');
  // 아이콘 레일은 두지 않는다 — 왼쪽 판은 늘 서버 탐색기이고, 연결에 딸린 화면은 그 나무의 마디다(사용자 지적 2026-10-03).
  // 맨 위 줄 고르기 단추의 점 — 지금 서버의 대시보드 요약 상태.
  const serverStatus: ServerStatus = { state: server === 'healthy' ? 'online' : server === 'offline' ? 'offline' : 'checking', message: t(serverLabels[server]), version: null, ms: null };
  const palette = usePalette();
  const sheetRef = useRef<HTMLDialogElement>(null);
  // 아래 상태 줄의 「묶음 › 화면」.
  const group = navGroups.find((entry) => entry.key === groupOfPath(pathname)) ?? navGroups[0];
  const current = itemOfPath(pathname);
  const [theme, toggleTheme] = useTheme('tastegeo-admin-theme');
  const { size: width, handle } = useKeptSize('tastegeo-admin.side-width', SIDE, 'x');
  // 오른쪽 속성 판(Alt+Enter) · 아래 서랍(Ctrl+J) — 관리 화면 고도화 2단계.
  const [propsOpen, toggleProps] = useKeptToggle('tastegeo-admin.props-open', false);
  const [drawerOpen, toggleDrawer] = useKeptToggle('tastegeo-admin.drawer-open', false);
  const { size: propsWidth, handle: propsHandle } = useKeptSize('tastegeo-admin.props-width', PROPS, '-x');
  useEffect(() => { installRequestLog(); }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 'j') { event.preventDefault(); toggleDrawer(); }
      else if (event.altKey && !event.ctrlKey && !event.metaKey && event.key === 'Enter') { event.preventDefault(); toggleProps(); }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [toggleDrawer, toggleProps]);

  return (
    <div className="shell min-h-dvh">
      <a href="#main" className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:bg-surface focus:px-3 focus:py-2 focus:text-sm focus:font-semibold">{t('본문으로 건너뛰기')}</a>

      <header className="topbar">
        <Link href="/admin/dashboard" className="brand" aria-label={t('TASTEGEO Admin 대시보드')}>
          {/* eslint-disable-next-line @next/next/no-img-element -- 정적 브랜드 이미지, 테마마다 하나만 보인다(app/shell.css) */}
          <img src="/brand/mark-64-reverse.png" alt="" width={64} height={64} className="theme-dark-only" />
          {/* eslint-disable-next-line @next/next/no-img-element -- 정적 브랜드 이미지 */}
          <img src="/brand/mark-64.png" alt="" width={64} height={64} className="theme-light-only" />
          {/* 상표 글자 — 로그인 화면과 같은 짝: TASTE(먹) · GEO(브랜드 스카이블루 #469BEA) · Admin(흐림). */}
          <span className="brand-word">TASTE<span className="brand-geo">GEO</span></span>
          <span className="font-normal text-muted">Admin</span>
        </Link>
        <button type="button" onClick={palette.open} className="flex h-[30px] w-[320px] items-center gap-2 rounded-md border border-line bg-surface px-2.5 text-left text-[12.5px] text-muted hover:border-muted">
          <Search size={14} aria-hidden="true" />{t('화면 찾기')}<kbd className="ml-auto rounded-sm border border-line px-1 text-[11px]">Ctrl K</kbd>
        </button>
        <span className="grow" />
        <AnnouncementBell />
        <LanguagePicker />
        <Link href="/admin/help" title={t('도움말')} aria-label={t('도움말')} className="grid size-[30px] place-items-center rounded-md text-muted hover:bg-[var(--bg-row)] hover:text-ink"><BookOpen size={15} aria-hidden="true" /></Link>
        <button type="button" onClick={toggleTheme} title={theme === 'light' ? t('어두운 테마로') : t('밝은 테마로')} aria-label={theme === 'light' ? t('어두운 테마로') : t('밝은 테마로')} className="grid size-[30px] place-items-center rounded-md text-muted hover:bg-[var(--bg-row)] hover:text-ink">
          {theme === 'light' ? <Moon size={15} aria-hidden="true" /> : <Sun size={15} aria-hidden="true" />}
        </button>
        <ServerSwitcher status={serverStatus} />
        <Link href="/admin/system/account" className="truncate text-[var(--ink-soft)] no-underline hover:text-ink" title={t('관리자 계정 · 비밀번호 바꾸기')}>{user.displayName}<span className="ml-1.5 text-xs text-muted">{user.username}</span>{user.role !== 'admin' ? <span className="ml-1.5 rounded-sm border border-line px-1 text-[11px] text-muted">{t(ROLE_LABEL[user.role])}</span> : null}</Link>
        <LogoutButton variant="top" />
      </header>

      <header className="sticky top-0 z-40 border-b border-line bg-[var(--bg-deep)] pt-[env(safe-area-inset-top)] lg:hidden">
        <div className="flex h-14 items-center gap-3 px-4">
          <Link href="/admin/dashboard" aria-label={t('TASTEGEO Admin 대시보드')} className="shrink-0">
            {/* eslint-disable-next-line @next/next/no-img-element -- 정적 브랜드 이미지 */}
            <img src="/brand/mark-64-reverse.png" alt="" width={64} height={64} className="size-7" />
          </Link>
          <p className="hidden min-w-0 truncate text-[15px] font-semibold sm:block">{current ? t(current.label) : t('관리자')}</p>
          <span className="ml-auto flex min-w-0 flex-1 items-center justify-end gap-1">
            <ServerSwitcher status={serverStatus} compact />
            <AnnouncementBell />
            <button type="button" onClick={palette.open} aria-label={t('화면 찾기')} className="flex size-11 items-center justify-center text-muted hover:text-ink"><Search size={18} /></button>
            <button type="button" onClick={() => sheetRef.current?.showModal()} aria-label={t('전체 메뉴')} className="flex size-11 items-center justify-center text-muted hover:text-ink"><Menu size={18} /></button>
            <LogoutButton variant="bar" />
          </span>
        </div>
      </header>

      <div className="middle" style={{ '--side-width': `${width}px`, '--props-width': propsOpen ? `${propsWidth}px` : '0px' } as React.CSSProperties}>
        <aside className="panel-side" aria-label={t('연결 탐색기')}>
          {/* 왼쪽 판은 늘 연결 탐색기 — 대시보드 · 카탈로그 · 서비스 · 시스템은 연결마다 나무의 마디다(components/servers/server-explorer.tsx). */}
          <nav className="tree" aria-label={t('관리 메뉴')}>
            <ServerExplorer />
          </nav>
          <p className="foot">{t('Ctrl K 로 화면을 찾습니다')}</p>
        </aside>

        {/* 본문 — 위에 탭 줄(components/workspace-tabs.tsx), 아래에 지금 탭의 화면. */}
        <div className="stage-column">
          <WorkspaceTabs />
          <main key={`${servers.activeId}|${query}`} id="main" tabIndex={-1} className="stage min-w-0 px-4 py-5 outline-none sm:px-6 lg:px-8 lg:py-6 lg:pb-10">
            {/* 앱 안 공지 띠(규격 2-13) — 보일 공지가 없으면 아무것도 그리지 않는다. */}
            <AnnouncementStrip />
            {servers.selectionBlocked ? <div role="alert">
              <p>{t('연결 상태를 확인하지 못했습니다. 연결을 다시 고르거나 로그인해 주세요.')}</p>
              <Link href="/login">{t('로그인')}</Link>
            </div> : null}
            {(servers.switchingId || servers.awaitingId) && !servers.keepView ? <p role="status">{t('연결을 바꾸는 중…')}</p> : null}
            <div inert={Boolean(servers.switchingId || servers.awaitingId || servers.selectionBlocked)} hidden={Boolean(servers.selectionBlocked || ((servers.switchingId || servers.awaitingId) && !servers.keepView))}><ConnectionBoundary>{children}</ConnectionBoundary></div>
          </main>
          <BottomDrawer shut={!drawerOpen} onToggle={toggleDrawer} />
        </div>

        {propsOpen ? (
          <>
            <div
              className="props-grip"
              role="separator"
              aria-orientation="vertical"
              aria-label={t('속성 판 너비')}
              aria-valuenow={propsWidth}
              aria-valuemin={PROPS.least}
              aria-valuemax={PROPS.most}
              title={t('끌어서 속성 판의 너비를 바꿉니다 · 두 번 누르면 처음 너비')}
              style={{ right: propsWidth - 4 }}
              {...propsHandle}
            />
            <PropertyPanel onClose={toggleProps} />
          </>
        ) : null}

        <div
          className="side-grip"
          role="separator"
          aria-orientation="vertical"
          aria-label={t('왼쪽 판 너비')}
          aria-valuenow={width}
          aria-valuemin={SIDE.least}
          aria-valuemax={SIDE.most}
          title={t('끌어서 왼쪽 판의 너비를 바꿉니다 · 두 번 누르면 처음 너비')}
          style={{ left: width - 3 }}
          {...handle}
        />
      </div>

      <footer className="status">
        <span className={server === 'offline' ? 'bad' : undefined}>● {serverName} — {t(serverLabels[server])}</span>
        <span>{current ? `${t(group.label)} › ${t(current.label)}` : t('관리자')}</span>
        <span className="grow" />
        <AnnouncementPreferenceToggle />
        <button type="button" onClick={toggleDrawer} aria-pressed={drawerOpen} className={`status-toggle${drawerOpen ? ' on' : ''}`} title={t('요청 기록 서랍(Ctrl+J)')}>{t('서랍')}</button>
        <button type="button" onClick={toggleProps} aria-pressed={propsOpen} className={`status-toggle${propsOpen ? ' on' : ''}`} title={t('속성 판(Alt+Enter)')}>{t('속성')}</button>
        <span>{t('Ctrl K 화면 찾기')}</span>
      </footer>

      {palette.dialog}
      <BulkHost />
      <BundleImportHost />
      <SnapshotsHost />

      <dialog ref={sheetRef} aria-label={t('전체 메뉴')} className="mb-0 mt-auto w-full max-w-none border-t border-line bg-surface p-0 pb-[env(safe-area-inset-bottom)] text-ink" onClick={(event) => { if (event.target === sheetRef.current) sheetRef.current?.close(); }}>
        <div className="flex items-center justify-between border-b border-line px-4 py-3">
          <p className="text-sm font-semibold">{t('전체 메뉴')}</p>
          <button type="button" onClick={() => sheetRef.current?.close()} aria-label={t('닫기')} className="flex size-9 items-center justify-center text-muted"><X size={18} /></button>
        </div>
        <div className="max-h-[70dvh] overflow-y-auto px-4 py-3">
          {navGroups.map((entry) => (
            <section key={entry.key} className="mb-4">
              <h2 className="mb-1 text-[11px] font-semibold tracking-[0.08em] text-muted">{t(entry.label)}</h2>
              <div className="grid grid-cols-2 gap-px border border-line bg-line">
                {entry.items.map((item) => (
                  <Link key={item.href} href={item.href} onClick={() => sheetRef.current?.close()} className={`flex min-h-11 items-center gap-2 bg-surface px-3 text-sm ${isActivePath(item.href, pathname) ? 'text-accent' : ''}`}>
                    <item.icon size={16} aria-hidden="true" />{t(item.label)}
                  </Link>
                ))}
                {entry.items.length % 2 ? <span className="bg-surface" aria-hidden="true" /> : null}
              </div>
            </section>
          ))}
          <AnnouncementPreferenceToggle className="mb-2 min-h-11 w-full border border-line text-sm" />
          <button type="button" onClick={toggleTheme} className="min-h-11 w-full border border-line text-sm text-muted">{theme === 'light' ? t('어두운 테마로') : t('밝은 테마로')}</button>
        </div>
      </dialog>
    </div>
  );
}
