'use client';

import { useEffect } from 'react';
import { RefreshCw } from 'lucide-react';
import { KIND_LABELS } from '@/lib/servers/kinds';
import { KindIcon, StatusDot } from './server-badges';
import { probeAllServers, refreshServers, selectServer, useServers } from './server-store';

/**
 * 서버 탐색기 — 레일 "서버" 묶음의 왼쪽 판. DB 도구의 접속 나무처럼 등록된 연결을 늘어놓고 상태 점을 보인다.
 * 누르면 그 서버로 바꾼다(이 브라우저에서만). 보이는 동안 1분마다 상태를 다시 묻는다.
 */
export function ServerExplorer() {
  const servers = useServers();

  useEffect(() => {
    void refreshServers().then(probeAllServers);
    const timer = window.setInterval(probeAllServers, 60_000);
    return () => window.clearInterval(timer);
  }, []);

  return (
    <div className="mb-2 border-b border-line pb-2">
      <div className="flex items-center justify-between px-2 pb-1 pt-1">
        <span className="text-[11px] font-semibold tracking-[0.08em] text-muted">연결 {servers.servers.length}개</span>
        <button type="button" onClick={() => { void refreshServers().then(probeAllServers); }} title="상태 다시 묻기" aria-label="상태 다시 묻기" className="grid size-6 place-items-center rounded text-muted hover:bg-[var(--bg-row)] hover:text-ink">
          <RefreshCw size={12} aria-hidden="true" />
        </button>
      </div>
      {!servers.loaded ? <p className="px-2 py-1 text-xs text-muted">불러오는 중…</p> : null}
      {servers.error ? <p role="alert" className="px-2 py-1 text-xs text-danger">{servers.error}</p> : null}
      <ul aria-label="서버 연결" className="m-0 list-none p-0">
        {servers.servers.map((one) => {
          const chosen = one.id === servers.activeId;
          const status = servers.statuses[one.id];
          return (
            <li key={one.id}>
              <button
                type="button"
                onClick={() => { void selectServer(one.id); }}
                aria-current={chosen ? 'true' : undefined}
                title={`${one.name} · ${KIND_LABELS[one.kind]} · ${one.baseUrl}${status ? `\n${status.message}` : ''}`}
                className={`flex w-full items-center gap-2 rounded px-2 py-1.5 text-left ${chosen ? 'bg-[var(--bg-chosen)] text-ink' : 'text-[var(--ink-soft)] hover:bg-[var(--bg-row)] hover:text-ink'}`}
              >
                <KindIcon kind={one.kind} />
                <span className="min-w-0 flex-1">
                  <span className={`block truncate ${chosen ? 'font-semibold text-accent' : ''}`}>{one.name}</span>
                  <span className="block truncate font-mono text-[10.5px] text-muted">{one.baseUrl.replace(/^https?:\/\//, '')}</span>
                </span>
                <StatusDot status={status} />
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
