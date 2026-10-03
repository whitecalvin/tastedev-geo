'use client';

import Link from 'next/link';
import { usePathname, useRouter } from 'next/navigation';
import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import { LogOut, Menu, Search, X } from 'lucide-react';
import { appItems, groupOfPath, isActivePath, itemOfPath, navGroups, navItems } from '@/lib/navigation';
import { Rail, useTheme } from '@/lib/shell/rail';
import { useKeptSize } from '@/lib/shell/sizing';
import { AnnouncementBell } from '@/components/announcements/announcement-bell';
import { ServerExplorer } from '@/components/servers/server-explorer';
import { ServerSwitcher } from '@/components/servers/server-switcher';
import { KindIcon, StatusDot } from '@/components/servers/server-badges';
import { activeServer, useServers, type ServerStatus } from '@/components/servers/server-store';
import { AnnouncementPreferenceToggle } from '@/components/announcements/announcement-preference-toggle';
import { AnnouncementStrip } from '@/components/announcements/announcement-strip';

type Props = { children: React.ReactNode; user: { displayName: string; username: string } };
type ServerState = 'loading' | 'healthy' | 'degraded' | 'offline';

/** 왼쪽 판의 처음 너비와 끌 수 있는 범위(px). */
const SIDE = { start: 248, least: 200, most: 420 } as const;
const RAIL_WIDTH = 48;

const serverLabels: Record<ServerState, string> = { loading: '확인 중', healthy: '정상', degraded: '일부 장애', offline: '연결 안 됨' };

function useServerState() {
  const [state, setState] = useState<ServerState>('loading');
  useEffect(() => {
    let active = true;
    const check = () => fetch('/api/tastegeo/status', { cache: 'no-store' })
      .then((response) => response.json() as Promise<{ state?: ServerState }>)
      .then((data) => { if (active) setState(data.state ?? 'offline'); })
      .catch(() => { if (active) setState('offline'); });
    void check();
    const timer = window.setInterval(check, 60_000);
    return () => { active = false; window.clearInterval(timer); };
  }, []);
  return state;
}

/** 메뉴 찾기 — Ctrl+K(맥 ⌘K) 또는 맨 위 줄의 찾기 단추. ↑↓ 로 고르고 Enter 로 간다. */
function usePalette() {
  const router = useRouter();
  const dialogRef = useRef<HTMLDialogElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const listId = useId();
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const found = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? navItems.filter((item) => `${item.group} ${item.label}`.toLowerCase().includes(q)) : navItems;
  }, [query]);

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
    <dialog ref={dialogRef} aria-label="메뉴 찾기" className="mx-auto mt-[12vh] w-[min(36rem,calc(100vw-2rem))] border border-line bg-surface p-0 text-ink shadow-[var(--shadow-deep)]" onClick={(event) => { if (event.target === dialogRef.current) dialogRef.current?.close(); }}>
      <div className="flex items-center gap-2 border-b border-line px-3">
        <Search size={16} className="text-muted" aria-hidden="true" />
        <input ref={inputRef} role="combobox" aria-expanded="true" aria-controls={listId} aria-activedescendant={found[active] ? `${listId}-${active}` : undefined} value={query} onChange={(event) => { setQuery(event.target.value); setActive(0); }} onKeyDown={onKeyDown} placeholder="화면 찾기 — 레이어, 스타일, WMS …" className="h-12 flex-1 bg-transparent text-sm outline-none" />
        <kbd className="rounded-sm border border-line px-1.5 text-[11px] text-muted">Esc</kbd>
      </div>
      <ul id={listId} role="listbox" className="max-h-80 overflow-y-auto py-1">
        {found.length === 0 ? <li className="px-4 py-3 text-sm text-muted">맞는 화면이 없습니다.</li> : found.map((item, index) => (
          <li key={item.href} id={`${listId}-${index}`} role="option" aria-selected={index === active} onMouseEnter={() => setActive(index)} onClick={() => go(item.href)} className={`flex cursor-pointer items-center gap-3 px-4 py-2 text-sm ${index === active ? 'bg-[var(--bg-chosen)] text-ink' : 'text-[var(--ink-soft)]'}`}>
            <item.icon size={16} className={index === active ? 'text-accent' : 'text-muted'} aria-hidden="true" />
            <span>{item.label}</span>
            <span className="ml-auto text-xs text-muted">{item.group}</span>
          </li>
        ))}
      </ul>
    </dialog>
  );
  return { open, dialog };
}

function LogoutButton({ variant }: { variant: 'top' | 'bar' }) {
  return (
    <form action="/api/auth/logout" method="post">
      {variant === 'top'
        ? <button type="submit" className="flex h-[28px] items-center gap-1.5 rounded-md border border-line px-2.5 text-[12px] text-muted hover:border-muted hover:text-ink"><LogOut size={14} aria-hidden="true" />로그아웃</button>
        : <button type="submit" aria-label="로그아웃" className="-mr-2 flex size-11 items-center justify-center text-muted hover:text-ink"><LogOut size={18} aria-hidden="true" /></button>}
    </form>
  );
}

/**
 * AdminShell — tastedev-admin 의 셸 꼴(사용자 결정 2026-10-02 "웹 관리자를 tastedev-admin 처럼").
 *  - 넓은 화면(1024px~): 맨 위 줄(상표 · 찾기 · 서버 상태 · 사용자) → 레일(묶음) · 왼쪽 판(화면 나무) · 무대(본문) → 상태 줄.
 *    무대만 스크롤한다. 빛깔은 app/shell.css(어두운 쪽 기본, 레일 맨 아래에서 밝은 쪽).
 *  - 좁은 화면: 위 막대(심볼 · 지금 화면 · 찾기 · 메뉴 · 로그아웃) + 본문, 메뉴는 아래에서 올라오는 시트.
 */
export function AdminShell({ children, user }: Props) {
  const pathname = usePathname();
  const server = useServerState();
  const servers = useServers();
  const currentServer = activeServer(servers);
  const serverName = currentServer?.name ?? '서버';
  const firstConnectionGroup = navGroups.find((entry) => entry.scope === 'connection')?.key;
  // 맨 위 줄 고르기 단추의 점 — 지금 서버의 대시보드 요약 상태.
  const serverStatus: ServerStatus = { state: server === 'healthy' ? 'online' : server === 'offline' ? 'offline' : 'checking', message: serverLabels[server], version: null, ms: null };
  const palette = usePalette();
  const sheetRef = useRef<HTMLDialogElement>(null);
  const [chosen, setChosen] = useState<{ key: string; path: string } | null>(null);
  // 레일에서 고른 묶음은 그 주소에 있는 동안만 — 다른 화면으로 가면 그 화면의 묶음이 다시 앞에 온다.
  const picked = chosen && chosen.path === pathname ? chosen.key : groupOfPath(pathname);
  const group = navGroups.find((entry) => entry.key === picked) ?? navGroups[0];
  const current = itemOfPath(pathname);
  const [theme, toggleTheme] = useTheme('tastegeo-admin-theme');
  const { size: width, handle } = useKeptSize('tastegeo-admin.side-width', SIDE, 'x');

  return (
    <div className="shell min-h-dvh">
      <a href="#main" className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:bg-surface focus:px-3 focus:py-2 focus:text-sm focus:font-semibold">본문으로 건너뛰기</a>

      <header className="topbar">
        <Link href="/admin/dashboard" className="brand" aria-label="TASTEGEO Admin 대시보드">
          {/* eslint-disable-next-line @next/next/no-img-element -- 정적 브랜드 이미지, 테마마다 하나만 보인다(app/shell.css) */}
          <img src="/brand/mark-64-reverse.png" alt="" width={64} height={64} className="theme-dark-only" />
          {/* eslint-disable-next-line @next/next/no-img-element -- 정적 브랜드 이미지 */}
          <img src="/brand/mark-64.png" alt="" width={64} height={64} className="theme-light-only" />
          {/* 상표 글자 — 로그인 화면과 같은 짝: TASTE(먹) · GEO(브랜드 스카이블루 #469BEA) · Admin(흐림). */}
          <span className="brand-word">TASTE<span className="brand-geo">GEO</span></span>
          <span className="font-normal text-muted">Admin</span>
        </Link>
        <button type="button" onClick={palette.open} className="flex h-[30px] w-[320px] items-center gap-2 rounded-md border border-line bg-surface px-2.5 text-left text-[12.5px] text-muted hover:border-muted">
          <Search size={14} aria-hidden="true" />화면 찾기<kbd className="ml-auto rounded-sm border border-line px-1 text-[11px]">Ctrl K</kbd>
        </button>
        <span className="grow" />
        <AnnouncementBell />
        <ServerSwitcher status={serverStatus} />
        <Link href="/admin/system/account" className="truncate text-[var(--ink-soft)] no-underline hover:text-ink" title="관리자 계정 · 비밀번호 바꾸기">{user.displayName}<span className="ml-1.5 text-xs text-muted">{user.username}</span></Link>
        <LogoutButton variant="top" />
      </header>

      <header className="sticky top-0 z-20 border-b border-line bg-[var(--bg-deep)] pt-[env(safe-area-inset-top)] lg:hidden">
        <div className="flex h-14 items-center gap-3 px-4">
          <Link href="/admin/dashboard" aria-label="TASTEGEO Admin 대시보드" className="shrink-0">
            {/* eslint-disable-next-line @next/next/no-img-element -- 정적 브랜드 이미지 */}
            <img src="/brand/mark-64-reverse.png" alt="" width={64} height={64} className="size-7" />
          </Link>
          <p className="min-w-0 truncate text-[15px] font-semibold">{current?.label ?? '관리자'}</p>
          <span className="ml-auto flex items-center gap-1">
            <ServerSwitcher status={serverStatus} compact />
            <AnnouncementBell />
            <button type="button" onClick={palette.open} aria-label="화면 찾기" className="flex size-11 items-center justify-center text-muted hover:text-ink"><Search size={18} /></button>
            <button type="button" onClick={() => sheetRef.current?.showModal()} aria-label="전체 메뉴" className="flex size-11 items-center justify-center text-muted hover:text-ink"><Menu size={18} /></button>
            <LogoutButton variant="bar" />
          </span>
        </div>
      </header>

      <div className="middle" style={{ '--side-width': `${width}px` } as React.CSSProperties}>
        <Rail
          items={navGroups.map((entry) => ({ key: entry.key, label: entry.scope === 'connection' ? `${entry.label} — ${serverName}` : entry.label, icon: <entry.icon size={18} aria-hidden="true" /> }))}
          side={group.key}
          onSide={(key) => setChosen({ key, path: pathname })}
          theme={theme}
          onTheme={toggleTheme}
          before={firstConnectionGroup ? {
            // 앱 단위(서버 연결 목록)와 지금 연결에 딸린 묶음을 나눈다 — 구분선 + 지금 연결 표지(누르면 서버 탐색기).
            [firstConnectionGroup]: (
              <>
                <span className="rail-separator" aria-hidden="true" />
                <button type="button" className="rail-connection" onClick={() => setChosen({ key: 'servers', path: pathname })} title={`지금 연결: ${serverName} — 아래 묶음은 이 서버의 화면입니다`} aria-label={`지금 연결 ${serverName}, 서버 탐색기 열기`}>
                  {currentServer ? <KindIcon kind={currentServer.kind} size={16} /> : null}
                  <span className="rail-connection-dot"><StatusDot status={serverStatus} /></span>
                </button>
              </>
            ),
          } : undefined}
          footer={appItems.map((item) => (
            <Link key={item.href} href={item.href} className={`rail-link${isActivePath(item.href, pathname) ? ' on' : ''}`} title={item.label} aria-label={item.label}>
              <item.icon size={18} aria-hidden="true" />
            </Link>
          ))}
        />

        <aside className="panel-side" aria-label="화면 나무">
          <div className="head">
            <span>{group.key === 'servers' ? `${group.label} (연결 ${servers.servers.length}개)` : group.label}</span>
            {group.scope === 'connection' && currentServer ? (
              <span className="flex min-w-0 items-center gap-1.5 normal-case tracking-normal" title={`${serverName} · ${currentServer.baseUrl}`}>
                <KindIcon kind={currentServer.kind} size={12} />
                <span className="truncate font-normal">{serverName}</span>
              </span>
            ) : null}
          </div>
          <nav className="tree" aria-label="관리 메뉴">
            {group.key === 'servers' ? <ServerExplorer /> : null}
            {group.items.map((item) => {
              const here = isActivePath(item.href, pathname);
              return (
                <Link key={item.href} href={item.href} className={`group${here ? ' chosen' : ''}`} aria-current={here ? 'page' : undefined}>
                  <item.icon size={16} aria-hidden="true" />
                  <span className="name">{item.label}</span>
                </Link>
              );
            })}
          </nav>
          <p className="foot">Ctrl K 로 화면을 찾습니다</p>
        </aside>

        <main id="main" tabIndex={-1} className="stage min-w-0 px-4 py-5 outline-none sm:px-6 lg:px-8 lg:py-6 lg:pb-10">
          {/* 앱 안 공지 띠(규격 2-13) — 보일 공지가 없으면 아무것도 그리지 않는다. */}
          <AnnouncementStrip />
          {children}
        </main>

        <div
          className="side-grip"
          role="separator"
          aria-orientation="vertical"
          aria-label="왼쪽 판 너비"
          aria-valuenow={width}
          aria-valuemin={SIDE.least}
          aria-valuemax={SIDE.most}
          title="끌어서 왼쪽 판의 너비를 바꿉니다 · 두 번 누르면 처음 너비"
          style={{ left: RAIL_WIDTH + width - 3 }}
          {...handle}
        />
      </div>

      <footer className="status">
        <span className={server === 'offline' ? 'bad' : undefined}>● {serverName} — {serverLabels[server]}</span>
        <span>{current ? `${group.label} › ${current.label}` : '관리자'}</span>
        <span className="grow" />
        <AnnouncementPreferenceToggle />
        <span>Ctrl K 화면 찾기</span>
      </footer>

      {palette.dialog}

      <dialog ref={sheetRef} aria-label="전체 메뉴" className="mb-0 mt-auto w-full max-w-none border-t border-line bg-surface p-0 pb-[env(safe-area-inset-bottom)] text-ink" onClick={(event) => { if (event.target === sheetRef.current) sheetRef.current?.close(); }}>
        <div className="flex items-center justify-between border-b border-line px-4 py-3">
          <p className="text-sm font-semibold">전체 메뉴</p>
          <button type="button" onClick={() => sheetRef.current?.close()} aria-label="닫기" className="flex size-9 items-center justify-center text-muted"><X size={18} /></button>
        </div>
        <div className="max-h-[70dvh] overflow-y-auto px-4 py-3">
          {navGroups.map((entry) => (
            <section key={entry.key} className="mb-4">
              <h2 className="mb-1 text-[11px] font-semibold tracking-[0.08em] text-muted">{entry.label}</h2>
              <div className="grid grid-cols-2 gap-px border border-line bg-line">
                {entry.items.map((item) => (
                  <Link key={item.href} href={item.href} onClick={() => sheetRef.current?.close()} className={`flex min-h-11 items-center gap-2 bg-surface px-3 text-sm ${isActivePath(item.href, pathname) ? 'text-accent' : ''}`}>
                    <item.icon size={16} aria-hidden="true" />{item.label}
                  </Link>
                ))}
                {entry.items.length % 2 ? <span className="bg-surface" aria-hidden="true" /> : null}
              </div>
            </section>
          ))}
          <AnnouncementPreferenceToggle className="mb-2 min-h-11 w-full border border-line text-sm" />
          <button type="button" onClick={toggleTheme} className="min-h-11 w-full border border-line text-sm text-muted">{theme === 'light' ? '어두운 테마로' : '밝은 테마로'}</button>
        </div>
      </dialog>
    </div>
  );
}
