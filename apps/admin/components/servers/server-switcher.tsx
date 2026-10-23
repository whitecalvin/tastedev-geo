'use client';

import { useRouter } from 'next/navigation';
import Link from 'next/link';
import { useEffect, useRef, useState } from 'react';
import { Check, ChevronDown, Settings2 } from 'lucide-react';
import { KIND_LABELS } from '@/lib/servers/kinds';
import { KindIcon, StatusDot } from './server-badges';
import { activeServer, refreshServers, selectServer, useServers, type ServerStatus } from './server-store';
import { useT } from '@/lib/i18n/client';

/**
 * 맨 위 줄의 서버 고르기 — DB 도구의 "접속" 고르기처럼 지금 쓰는 서버 이름 · 종류 · 상태를 보이고, 누르면 등록된 연결을 고른다.
 * `status` 는 셸이 1분마다 묻는 지금 서버의 상태(대시보드 요약)다.
 */
export function ServerSwitcher({ status, compact = false }: { status: ServerStatus | undefined; compact?: boolean }) {
  const t = useT();
  const router = useRouter();
  const servers = useServers();
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const areaRef = useRef<HTMLDivElement>(null);
  const current = activeServer(servers);

  useEffect(() => { void refreshServers(); }, []);
  useEffect(() => {
    if (!open) return;
    // 펼쳐도 다른 연결에는 묻지 않는다 — 상태는 고른 연결만(탐색기) · 연결 관리의 「상태 다시 묻기」.
    const close = (event: PointerEvent) => { if (event.target instanceof Node && !areaRef.current?.contains(event.target)) setOpen(false); };
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape') setOpen(false); };
    document.addEventListener('pointerdown', close);
    document.addEventListener('keydown', escape);
    return () => { document.removeEventListener('pointerdown', close); document.removeEventListener('keydown', escape); };
  }, [open]);

  return (
    <div className={compact ? 'relative min-w-0 flex-1' : 'relative'} ref={areaRef}>
      <button
        type="button"
        onClick={() => setOpen((was) => !was)}
        aria-haspopup="listbox"
        aria-expanded={open}
        title={current ? t('{0} · {1} — 눌러 연결 바꾸기', current.name, current.baseUrl) : t('연결 고르기')}
        className={`flex items-center gap-2 rounded-md border border-[var(--line-soft)] bg-[var(--bg)] px-2.5 text-[13px] ${compact ? 'h-9 w-full min-w-0' : 'h-[28px]'} hover:border-muted`}
      >
        <StatusDot status={status} />
        {current ? <KindIcon kind={current.kind} size={14} /> : null}
        <span className={`truncate ${compact ? 'min-w-0 flex-1 text-left' : 'max-w-[14rem]'}`}>{current?.name ?? t('연결')}</span>
        <ChevronDown size={13} aria-hidden="true" className="text-muted" />
      </button>
      {open ? (
        <div role="listbox" aria-label={t('연결 고르기')} className={`${compact ? 'fixed left-3 right-3 top-[calc(3.5rem+env(safe-area-inset-top)+6px)]' : 'absolute right-0 top-[calc(100%+6px)] w-[min(26rem,calc(100vw-24px))]'} z-40 border border-line bg-[var(--bg-panel)] py-1 text-[13px] shadow-[var(--shadow-deep)]`}>
          <p className="px-3 pb-1 pt-2 text-[11px] font-semibold tracking-[0.08em] text-muted">{t('연결')}</p>
          {servers.servers.map((one) => {
            const chosen = one.id === servers.activeId;
            return (
              <button
                key={one.id}
                type="button"
                role="option"
                aria-selected={chosen}
                onClick={async () => { const problem = await selectServer(one.id, router); setError(problem); if (!problem) setOpen(false); }}
                className={`flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-[var(--bg-row)] ${chosen ? 'bg-[var(--bg-chosen)]' : ''}`}
              >
                <StatusDot status={servers.statuses[one.id]} />
                <KindIcon kind={one.kind} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-semibold text-ink">{one.name}</span>
                  <span className="block truncate font-mono text-[11px] text-muted">{KIND_LABELS[one.kind]} · {one.baseUrl}</span>
                </span>
                {chosen ? <Check size={14} aria-hidden="true" className="text-accent" /> : null}
              </button>
            );
          })}
          {error ? <p role="alert" className="px-3 py-1 text-xs text-danger">{t(error)}</p> : null}
          <Link href="/admin/servers" onClick={() => setOpen(false)} className="mt-1 flex items-center gap-2 border-t border-line px-3 py-2 text-muted no-underline hover:bg-[var(--bg-row)] hover:text-ink">
            <Settings2 size={14} aria-hidden="true" />{t('연결 관리 · 더하기')}</Link>
        </div>
      ) : null}
    </div>
  );
}
