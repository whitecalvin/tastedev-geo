'use client';

import { useState } from 'react';
import { Trash2 } from 'lucide-react';
import { DrawerFrame } from '@/lib/shell/drawer';
import { clearRequestLog, useRequestLog, type RequestEntry } from './request-log';

/**
 * 아래 서랍 — 이 화면이 관리 API 에 보낸 요청(components/request-log.ts)을 본다(관리 화면 고도화 2단계).
 *   요청: 모든 요청 · 오류: 실패한 것(4xx · 5xx · 연결 실패) · 변경: 서버를 바꾸는 요청(POST · PUT · PATCH · DELETE)
 * 줄을 누르면 오른쪽에 보낸 문서(비밀 값은 가림)와 실패한 응답의 앞부분이 나온다. 접고 펴기는 셸(Ctrl+J).
 */

const MUTATING = new Set(['POST', 'PUT', 'PATCH', 'DELETE']);
type Which = 'all' | 'failed' | 'changes';

const time = (at: number) => { const date = new Date(at); return [date.getHours(), date.getMinutes(), date.getSeconds()].map((one) => String(one).padStart(2, '0')).join(':'); };

export function BottomDrawer({ shut, onToggle }: { shut: boolean; onToggle: () => void }) {
  const log = useRequestLog();
  const [which, setWhich] = useState<Which>('all');
  const [filter, setFilter] = useState('');
  const [picked, setPicked] = useState<number | null>(null);

  const failed = log.filter((one) => one.failed);
  const changes = log.filter((one) => MUTATING.has(one.method));
  const base = which === 'failed' ? failed : which === 'changes' ? changes : log;
  const needle = filter.trim().toLowerCase();
  const rows = (needle ? base.filter((one) => `${one.method} ${one.url} ${one.status ?? ''}`.toLowerCase().includes(needle)) : base).slice().reverse();
  const chosen = log.find((one) => one.id === picked) ?? null;

  return (
    <DrawerFrame
      tabs={[
        { key: 'all', label: '요청', badge: log.length || undefined },
        { key: 'failed', label: '오류', badge: failed.length || undefined },
        { key: 'changes', label: '변경', badge: changes.length || undefined },
      ]}
      which={which}
      onWhich={(next) => { setWhich(next as Which); }}
      shut={shut}
      onToggle={onToggle}
      aside={shut ? null : (
        <span className="flex items-center gap-2">
          <input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder="주소 · 상태로 거르기" aria-label="요청 거르기" className="h-6 w-48 rounded border border-line bg-[var(--bg)] px-2 text-[11.5px] focus:border-accent focus:outline-none" />
          <button type="button" onClick={() => { clearRequestLog(); setPicked(null); }} title="기록 지우기" aria-label="기록 지우기" className="grid size-6 place-items-center rounded text-muted hover:text-ink"><Trash2 size={13} aria-hidden="true" /></button>
        </span>
      )}
    >
      <div className="body split !p-0">
        <div className="min-w-0 overflow-auto border-r border-line">
          {rows.length === 0 ? <p className="px-4 py-3 text-xs text-muted">{which === 'failed' ? '실패한 요청이 없습니다.' : which === 'changes' ? '서버를 바꾼 요청이 없습니다.' : '아직 요청이 없습니다.'}</p> : (
            <table className="w-full border-collapse text-left text-[11.5px]">
              <thead className="sticky top-0 bg-[var(--bg-panel)] text-muted">
                <tr><th className="px-3 py-1 font-normal">시각</th><th className="px-2 py-1 font-normal">방법</th><th className="px-2 py-1 font-normal">상태</th><th className="px-2 py-1 text-right font-normal">ms</th><th className="px-2 py-1 font-normal">주소</th></tr>
              </thead>
              <tbody>
                {rows.map((one) => (
                  <tr key={one.id} onClick={() => setPicked(one.id)} aria-selected={picked === one.id} className={`cursor-pointer ${picked === one.id ? 'bg-[var(--bg-chosen)]' : 'hover:bg-[var(--bg-row)]'}`}>
                    <td className="whitespace-nowrap px-3 py-0.5 tabular-nums text-muted">{time(one.at)}</td>
                    <td className={`px-2 py-0.5 font-mono ${MUTATING.has(one.method) ? 'text-accent' : ''}`}>{one.method}</td>
                    <td className={`px-2 py-0.5 tabular-nums ${one.failed ? 'text-danger' : 'text-[var(--ink-soft)]'}`}>{one.status ?? (one.error ? '실패' : '…')}</td>
                    <td className="px-2 py-0.5 text-right tabular-nums text-muted">{one.ms ?? ''}</td>
                    <td className="max-w-0 truncate px-2 py-0.5 font-mono" title={one.url}>{one.url}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
        <div className="min-w-0 overflow-auto px-4 py-3 text-xs">
          {chosen ? <RequestDetail entry={chosen} /> : <p className="text-muted">왼쪽에서 요청을 고르면 보낸 문서와 응답이 나옵니다.</p>}
        </div>
      </div>
    </DrawerFrame>
  );
}

function RequestDetail({ entry }: { entry: RequestEntry }) {
  return (
    <dl className="grid grid-cols-[5.5rem_minmax(0,1fr)] gap-x-3 gap-y-1.5">
      <dt className="text-muted">요청</dt><dd className="break-all font-mono">{entry.method} {entry.url}</dd>
      <dt className="text-muted">결과</dt><dd className={entry.failed ? 'text-danger' : ''}>{entry.status ?? '—'}{entry.ms !== null ? ` · ${entry.ms}ms` : ''}{entry.error ? ` · ${entry.error}` : ''}</dd>
      <dt className="text-muted">시각</dt><dd className="tabular-nums">{new Date(entry.at).toLocaleString('ko-KR', { hour12: false })}</dd>
      {entry.requestBody ? <><dt className="text-muted">보낸 문서</dt><dd><pre className="max-h-40 overflow-auto whitespace-pre-wrap break-all rounded bg-[var(--bg-deep)] p-2 font-mono">{entry.requestBody}</pre></dd></> : null}
      {entry.responseText ? <><dt className="text-muted">응답</dt><dd><pre className="max-h-40 overflow-auto whitespace-pre-wrap break-all rounded bg-[var(--bg-deep)] p-2 font-mono text-danger">{entry.responseText}</pre></dd></> : null}
    </dl>
  );
}
