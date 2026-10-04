'use client';

import { useEffect, useState, useSyncExternalStore } from 'react';
import { Check, CircleAlert, LoaderCircle, X } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { extractResourceList } from '@/lib/tastegeo/resources';
import { bulkKind, bulkLabel, deleteRequest, recurseHint, styleChoices, styleRequest, type BulkItem, type BulkRequest } from '@/lib/tastegeo/bulk';
import { buttonClass, dangerSolidButtonClass, dialogClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';

/**
 * 묶음 작업 창 — 여러 카탈로그 객체를 한 번에 지우거나, 레이어의 기본 스타일을 한 번에 바꾼다(관리 화면 고도화 2단계).
 * 트리(Ctrl/Shift+클릭으로 여러 개 고르기)와 카탈로그 목록(체크 칸)이 openBulk 로 연다. 요청은 하나씩 차례로 보내고 줄마다 결과를 보인다.
 * 쓰는 중인 연결의 객체만 다룬다(관리 API 가 고른 연결로 가므로) — 다른 연결이면 연결을 먼저 바꾸라고 알린다.
 */

export type BulkAction = 'delete' | 'style';
type BulkOpen = { action: BulkAction; items: BulkItem[]; serverId: string; onDone?: () => void } | null;

let current: BulkOpen = null;
const listeners = new Set<() => void>();
function emit() { for (const listen of listeners) listen(); }
export function openBulk(next: NonNullable<BulkOpen>) { current = next; emit(); }
function closeBulk() { current = null; emit(); }
function useBulk() { return useSyncExternalStore((listen) => { listeners.add(listen); return () => listeners.delete(listen); }, () => current, () => null); }

type Row = { item: BulkItem; state: 'waiting' | 'running' | 'done' | 'failed'; message?: string };

async function send(request: BulkRequest): Promise<string | null> {
  const response = await fetch(request.url, { method: request.method, headers: request.body ? { 'content-type': 'application/json' } : undefined, body: request.body });
  if (response.ok) return null;
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.replace(/\s+/g, ' ').trim().slice(0, 200) || `HTTP ${response.status}`; }
}

const itemLabel = (item: BulkItem) => [item.workspace, item.store, item.name].filter(Boolean).join(':');

/** 셸에 한 번 둔다(components/admin-shell.tsx). */
export function BulkHost() {
  const bulk = useBulk();
  return bulk ? <BulkDialog key={`${bulk.action}|${bulk.items.map(itemLabel).join(',')}`} bulk={bulk} /> : null;
}

function BulkDialog({ bulk }: { bulk: NonNullable<BulkOpen> }) {
  const t = useT();
  const servers = useServers();
  const kind = bulkKind(bulk.items);
  const sameServer = bulk.serverId === servers.activeId;
  const serverName = servers.servers.find((one) => one.id === bulk.serverId)?.name ?? bulk.serverId;
  const [recurse, setRecurse] = useState(false);
  const [confirm, setConfirm] = useState('');
  const [style, setStyle] = useState('');
  const [choices, setChoices] = useState<Array<{ value: string; label: string }> | null>(null);
  const [rows, setRows] = useState<Row[] | null>(null);
  const [running, setRunning] = useState(false);

  // 기본 스타일 고르기 — 고른 레이어들의 워크스페이스 스타일과 전역 스타일.
  useEffect(() => {
    if (bulk.action !== 'style' || !sameServer) return;
    let alive = true;
    const workspaces = [...new Set(bulk.items.map((one) => one.workspace).filter((one): one is string => Boolean(one)))];
    Promise.all([
      ...workspaces.map((workspace) => fetch(`/api/tastegeo/catalog/styles?${new URLSearchParams({ workspace })}`, { cache: 'no-store' }).then((response) => (response.ok ? response.json() : null)).then((payload) => ({ workspace, names: payload ? extractResourceList('styles', payload).map((one) => one.name) : [] }))),
    ]).then(async (groups) => {
      const global = await fetch('/api/tastegeo/catalog/global-styles', { cache: 'no-store' }).then((response) => (response.ok ? response.json() : null)).catch(() => null);
      if (alive) setChoices(styleChoices(groups, global ? extractResourceList('global-styles', global).map((one) => one.name) : []));
    }).catch(() => { if (alive) setChoices([]); });
    return () => { alive = false; };
  }, [bulk, sameServer]);

  useEffect(() => {
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape' && !running) closeBulk(); };
    window.addEventListener('keydown', escape);
    return () => window.removeEventListener('keydown', escape);
  }, [running]);

  if (!kind) {
    return <Frame title={t('묶음 작업')} onClose={closeBulk}><p className="text-sm text-muted">{t('한 종류의 객체만 함께 다룰 수 있습니다. 같은 종류끼리 고르세요.')}</p></Frame>;
  }

  const label = bulkLabel(kind);
  const count = bulk.items.length;
  const hint = recurseHint(kind);
  const ready = sameServer && (bulk.action === 'delete' ? confirm.trim() === String(count) : Boolean(style));
  const finished = rows !== null && !running;
  const failed = rows?.filter((one) => one.state === 'failed').length ?? 0;

  const run = async () => {
    setRunning(true);
    const plan: Row[] = bulk.items.map((item) => ({ item, state: 'waiting' }));
    setRows([...plan]);
    for (let index = 0; index < plan.length; index += 1) {
      plan[index] = { ...plan[index], state: 'running' }; setRows([...plan]);
      const request = bulk.action === 'delete' ? deleteRequest(plan[index].item, recurse) : styleRequest(plan[index].item, style);
      const error = await send(request);
      plan[index] = { ...plan[index], state: error ? 'failed' : 'done', message: error ?? undefined };
      setRows([...plan]);
    }
    setRunning(false);
    bulk.onDone?.();
  };

  return (
    <Frame
      title={bulk.action === 'delete' ? t('{0} {1}개 지우기', label, count) : t('레이어 {0}개의 기본 스타일 바꾸기', count)}
      danger={bulk.action === 'delete'}
      onClose={running ? undefined : closeBulk}
    >
      {!sameServer ? <p className="text-sm text-danger">{t('이 객체들은 「')}{serverName}{t('」 연결의 것입니다. 그 연결을 먼저 사용한 뒤 다시 하세요.')}</p> : null}
      <ul className="m-0 max-h-48 list-none overflow-y-auto rounded border border-line p-0 text-sm">
        {(rows ?? bulk.items.map((item) => ({ item, state: 'waiting' as const }))).map((row) => (
          <li key={itemLabel(row.item)} className="flex items-start gap-2 border-b border-line px-3 py-1.5 last:border-b-0">
            {row.state === 'done' ? <Check size={14} className="mt-0.5 shrink-0 text-[var(--ok)]" aria-hidden="true" />
              : row.state === 'failed' ? <CircleAlert size={14} className="mt-0.5 shrink-0 text-danger" aria-hidden="true" />
                : row.state === 'running' ? <LoaderCircle size={14} className="mt-0.5 shrink-0 animate-spin text-muted" aria-hidden="true" />
                  : <span className="mt-0.5 size-[14px] shrink-0" aria-hidden="true" />}
            <span className="min-w-0"><span className="break-all font-mono">{itemLabel(row.item)}</span>{'message' in row && row.message ? <span className="block text-xs text-danger">{t(row.message)}</span> : null}</span>
          </li>
        ))}
      </ul>

      {!finished && bulk.action === 'delete' ? (
        <>
          {hint ? (
            <label className="flex items-start gap-2 text-sm"><input type="checkbox" checked={recurse} onChange={(event) => setRecurse(event.target.checked)} disabled={running} className="mt-1" />
              <span>{t('딸린 것까지 지우기(recurse)')}<span className="block text-xs text-muted">{t(hint)}</span></span>
            </label>
          ) : null}
          <label className={labelClass}><span>{t('확인을 위해 지울 개수')} <code className="rounded-sm bg-head px-1 font-mono">{count}</code> {t('를 입력하세요')}</span>
            <input value={confirm} onChange={(event) => setConfirm(event.target.value)} inputMode="numeric" autoComplete="off" disabled={running} className={`${inputClass} font-mono`} autoFocus />
          </label>
        </>
      ) : null}
      {!finished && bulk.action === 'style' ? (
        <label className={labelClass}>{t('새 기본 스타일')}<select value={style} onChange={(event) => setStyle(event.target.value)} disabled={running || !choices} className={inputClass}>
            <option value="">{choices === null ? t('스타일 목록을 받는 중…') : choices.length ? t('고르세요') : t('고를 스타일이 없습니다')}</option>
            {(choices ?? []).map((one) => <option key={one.value} value={one.value}>{t(one.label)}</option>)}
          </select>
        </label>
      ) : null}

      {finished ? <p className={`text-sm ${failed ? 'text-danger' : 'text-muted'}`}>{failed ? t('{0}개는 했고 {1}개는 못 했습니다.', count - failed, failed) : t('{0}개 모두 했습니다.', count)}</p> : null}

      <div className="flex justify-end gap-2">
        {finished ? <button type="button" onClick={closeBulk} className={primaryButtonClass}>{t('닫기')}</button> : (
          <>
            <button type="button" onClick={closeBulk} disabled={running} className={buttonClass}>{t('취소')}</button>
            <button type="button" onClick={() => void run()} disabled={!ready || running} className={bulk.action === 'delete' ? dangerSolidButtonClass : primaryButtonClass}>
              {running ? <><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('하는 중…')}</> : bulk.action === 'delete' ? t('{0}개 지우기', count) : t('{0}개 바꾸기', count)}
            </button>
          </>
        )}
      </div>
    </Frame>
  );
}

function Frame({ title, danger = false, onClose, children }: { title: string; danger?: boolean; onClose?: () => void; children: React.ReactNode }) {
  const t = useT();
  return (
    <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4" onMouseDown={() => onClose?.()}>
      <section role="dialog" aria-modal="true" aria-label={title} className={`${dialogClass} ${danger ? 'border-danger' : 'border-accent'} w-[min(36rem,calc(100vw-2rem))]`} onMouseDown={(event) => event.stopPropagation()}>
        <div className="flex flex-col gap-4 p-5">
          <div className="flex items-start justify-between gap-3">
            <h2 className="text-lg font-bold">{title}</h2>
            {onClose ? <button type="button" onClick={onClose} aria-label={t('닫기')} className="grid size-8 place-items-center rounded text-muted hover:text-ink"><X size={16} /></button> : null}
          </div>
          {children}
        </div>
      </section>
    </div>
  );
}
