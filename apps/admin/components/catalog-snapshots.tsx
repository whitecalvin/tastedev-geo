'use client';

import { useEffect, useState, useSyncExternalStore } from 'react';
import { Check, CircleAlert, Download, GitCompareArrows, LoaderCircle, Undo2, X } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import type { SnapshotChanges, SnapshotRecord, SnapshotSummary, UndoResult } from '@/lib/catalog-bundle/snapshot';
import { CATEGORY_LABEL } from '@/lib/catalog-bundle/labels';
import { buttonClass, dangerButtonClass, dialogClass } from '@/lib/ui';
import { connectionHeaders, useServers } from '@/components/servers/server-store';
import { k } from '@/lib/i18n/format';
import { currentTag, useT } from '@/lib/i18n/client';

// 가져오기 기록 · 되돌리기 — 설정 가져오기를 적용할 때 남긴 스냅샷(lib/catalog-bundle/snapshot.ts)을 연결마다 보이고,
// 되돌리기(만든 것 지우기 + 바꾼 것을 전 상태로) · 전 상태 내려받기 · 그 뒤로 달라진 것 보기를 한다.

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 200) || `HTTP ${response.status}`; }
}

/** 가져오기 하나를 되돌린다 — 결과 줄들, 실패면 오류 글. */
export async function undoSnapshot(id: string, serverId: string): Promise<{ results: UndoResult[] } | { error: string }> {
  try {
    const response = await fetch(`/api/bundle/snapshots/${encodeURIComponent(id)}/undo`, { method: 'POST', headers: connectionHeaders(serverId), cache: 'no-store' });
    if (!response.ok) return { error: await errorOf(response) };
    return { results: ((await response.json()) as { results: UndoResult[] }).results };
  } catch (error) { return { error: error instanceof Error ? error.message : String(error) }; }
}

const STEP_LABEL: Record<UndoResult['step'], string> = { delete: k('지움'), restore: k('되돌림') };
const EDIT_LABEL: Record<NonNullable<SnapshotRecord['edit']>['kind'], string> = { create: k('직접 만듦'), update: k('직접 고침'), delete: k('직접 지움') };

/** 되돌리기 결과 목록. */
export function UndoResults({ results }: { results: UndoResult[] }) {
  const t = useT();
  const failed = results.filter((one) => !one.ok).length;
  return (
    <div className="flex flex-col gap-2">
      <ul className="m-0 max-h-60 list-none overflow-y-auto rounded border border-line p-0 text-sm">
        {results.map((one, index) => (
          <li key={`${one.step}|${one.category}|${one.key}|${index}`} className="flex items-start gap-2 border-b border-line px-3 py-1.5 last:border-b-0">
            {one.ok ? <Check size={14} className="mt-0.5 shrink-0 text-[var(--ok)]" aria-hidden="true" /> : <CircleAlert size={14} className="mt-0.5 shrink-0 text-danger" aria-hidden="true" />}
            <span className="w-14 shrink-0 text-xs text-muted">{t(STEP_LABEL[one.step])}</span>
            <span className="w-24 shrink-0 text-xs text-muted">{t(CATEGORY_LABEL[one.category])}</span>
            <span className="min-w-0"><span className="break-all font-mono">{one.key}</span>{one.message ? <span className="block text-xs text-danger">{t(one.message)}</span> : null}</span>
          </li>
        ))}
        {!results.length ? <li className="px-3 py-1.5 text-muted">{t('할 일이 없습니다.')}</li> : null}
      </ul>
      <p className={`text-sm ${failed ? 'text-danger' : 'text-muted'}`}>{failed ? t('{0}개는 되돌렸고 {1}개는 못 했습니다.', results.length - failed, failed) : t('모두 되돌렸습니다.')}</p>
    </div>
  );
}

type Open = { serverId: string } | null;
let current: Open = null;
const listeners = new Set<() => void>();
const emit = () => { for (const listen of listeners) listen(); };
export function openSnapshots(next: NonNullable<Open>) { current = next; emit(); }
function closeSnapshots() { current = null; emit(); }

export function SnapshotsHost() {
  const open = useSyncExternalStore((listen) => { listeners.add(listen); return () => { listeners.delete(listen); }; }, () => current, () => null);
  return open ? <SnapshotsDialog key={open.serverId} serverId={open.serverId} /> : null;
}

type Detail = { id: string; kind: 'undo'; results: UndoResult[] } | { id: string; kind: 'changes'; changes: SnapshotChanges } | { id: string; kind: 'error'; message: string };

function SnapshotsDialog({ serverId }: { serverId: string }) {
  const t = useT();
  const servers = useServers();
  const name = servers.servers.find((one) => one.id === serverId)?.name ?? serverId;
  const [list, setList] = useState<{ enabled: boolean; snapshots: SnapshotSummary[] } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [detail, setDetail] = useState<Detail | null>(null);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    let alive = true;
    fetch(`/api/bundle/snapshots?server=${encodeURIComponent(serverId)}`, { cache: 'no-store' })
      .then(async (response) => { if (!alive) return; if (!response.ok) { setError(await errorOf(response)); return; } setList(await response.json()); })
      .catch((failure: unknown) => { if (alive) setError(failure instanceof Error ? failure.message : String(failure)); });
    return () => { alive = false; };
  }, [serverId, version]);

  useEffect(() => {
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape' && !busy) closeSnapshots(); };
    window.addEventListener('keydown', escape);
    return () => window.removeEventListener('keydown', escape);
  }, [busy]);

  const undo = async (id: string) => {
    setBusy(id); setConfirm(null);
    const outcome = await undoSnapshot(id, serverId);
    setDetail('error' in outcome ? { id, kind: 'error', message: outcome.error } : { id, kind: 'undo', results: outcome.results });
    setBusy(null); setVersion((one) => one + 1);
  };
  const changes = async (id: string) => {
    setBusy(id);
    try {
      const response = await fetch(`/api/bundle/snapshots/${encodeURIComponent(id)}/diff`, { cache: 'no-store' });
      setDetail(response.ok ? { id, kind: 'changes', changes: await response.json() } : { id, kind: 'error', message: await errorOf(response) });
    } catch (failure) { setDetail({ id, kind: 'error', message: failure instanceof Error ? failure.message : String(failure) }); }
    finally { setBusy(null); }
  };
  const download = async (id: string) => {
    const response = await fetch(`/api/bundle/snapshots/${encodeURIComponent(id)}`, { cache: 'no-store' });
    if (!response.ok) { setDetail({ id, kind: 'error', message: await errorOf(response) }); return; }
    const record = await response.json() as SnapshotRecord;
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([`${JSON.stringify(record.before, null, 2)}\n`], { type: 'application/json' }));
    link.download = `tastegeo-before-import-${id}.json`;
    document.body.append(link); link.click(); link.remove();
    window.setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
  };

  const title = t('가져오기 기록 — {0}', name);
  return (
    <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4" onMouseDown={() => { if (!busy) closeSnapshots(); }}>
      <section role="dialog" aria-modal="true" aria-label={title} className={`${dialogClass} border-accent w-[min(48rem,calc(100vw-2rem))]`} onMouseDown={(event) => event.stopPropagation()}>
        <div className="flex max-h-[calc(100vh-2rem)] flex-col gap-4 overflow-y-auto p-5">
          <div className="flex items-start justify-between gap-3">
            <h2 className="text-lg font-bold">{title}</h2>
            {!busy ? <button type="button" onClick={closeSnapshots} aria-label={t('닫기')} className="grid size-8 place-items-center rounded text-muted hover:text-ink"><X size={16} /></button> : null}
          </div>
          <p className="text-xs text-muted">{t('설정 가져오기를 적용할 때마다 바뀔 것의 이전 상태와 새로 만든 것을 남깁니다(새것 50개). 되돌리면 만든 것을 지우고 바꾼 것을 이전 상태로 덮어씁니다. 저장소 연결 정보는 비밀 값이 없어 되돌리지 못합니다.')}</p>
          {error ? <p role="alert" className="text-sm text-danger">{error}</p> : null}
          {!list && !error ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : null}
          {list && !list.enabled ? <p className="text-sm text-muted">{t('스냅샷을 둘 곳이 없는 설치입니다(TASTEGEO_ADMIN_CREDENTIALS_FILE 또는 TASTEGEO_ADMIN_SNAPSHOTS_DIR).')}</p> : null}
          {list?.enabled && !list.snapshots.length ? <p className="text-sm text-muted">{t('이 연결에 가져온 기록이 없습니다.')}</p> : null}
          {list?.snapshots.length ? (
            <ul aria-label={t('가져오기 기록')} className="m-0 list-none divide-y divide-line rounded border border-line p-0 text-sm">
              {list.snapshots.map((one) => (
                <li key={one.id} className="flex flex-col gap-2 px-3 py-2">
                  <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                    <span className="tabular-nums">{new Date(one.createdAt).toLocaleString(currentTag())}</span>
                    {one.edit ? (
                      <span className="text-xs"><span className="font-semibold">{t(EDIT_LABEL[one.edit.kind])}</span> · {t(CATEGORY_LABEL[one.edit.category])} <span className="break-all font-mono">{one.edit.key}</span></span>
                    ) : <span className="break-all font-mono text-xs">{one.label}</span>}
                    {one.user ? <span className="text-xs text-muted">{one.user}</span> : null}
                    {!one.edit ? <span className="text-xs text-muted">{t('만든 것 {0} · 바꾼 것 {1} · 실패 {2}', one.created.length, one.changed, one.summary.failed)}</span> : null}
                    {one.undoneAt ? <span className="text-xs font-semibold text-muted">{t('되돌림 {0}', new Date(one.undoneAt).toLocaleString(currentTag()))}</span> : null}
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <button type="button" onClick={() => void changes(one.id)} disabled={busy !== null} className={`${buttonClass} !h-8`}><GitCompareArrows size={13} aria-hidden="true" />{t('그 뒤로 달라진 것')}</button>
                    <button type="button" onClick={() => void download(one.id)} disabled={busy !== null || one.changed === 0} className={`${buttonClass} !h-8`}><Download size={13} aria-hidden="true" />{t('이전 상태 내려받기')}</button>
                    {!one.undoneAt ? (confirm === one.id ? (
                      <>
                        <button type="button" onClick={() => void undo(one.id)} disabled={busy !== null} className={`${dangerButtonClass} !h-8`}>{busy === one.id ? <LoaderCircle size={13} className="animate-spin" aria-hidden="true" /> : <Undo2 size={13} aria-hidden="true" />}{t('정말 되돌리기')}</button>
                        <button type="button" onClick={() => setConfirm(null)} className={`${buttonClass} !h-8`}>{t('취소')}</button>
                      </>
                    ) : <button type="button" onClick={() => setConfirm(one.id)} disabled={busy !== null} className={`${dangerButtonClass} !h-8`}><Undo2 size={13} aria-hidden="true" />{t('되돌리기…')}</button>) : null}
                    {busy === one.id && confirm !== one.id ? <LoaderCircle size={14} className="self-center animate-spin text-muted" aria-hidden="true" /> : null}
                  </div>
                  {detail?.id === one.id ? (
                    detail.kind === 'error' ? <p role="alert" className="text-sm text-danger">{detail.message}</p>
                      : detail.kind === 'undo' ? <UndoResults results={detail.results} />
                        : <SnapshotChangesView changes={detail.changes} />
                  ) : null}
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      </section>
    </div>
  );
}

function SnapshotChangesView({ changes }: { changes: SnapshotChanges }) {
  const t = useT();
  const changed = changes.diff.filter((one) => one.state !== 'same');
  const remaining = changes.created.filter((one) => one.exists);
  return (
    <div className="flex flex-col gap-1 rounded bg-[var(--bg-row)] px-3 py-2 text-[13px]">
      <p>{t('바꾼 것 {0}개 가운데 가져오기 전과 다른 것 {1}개, 만든 것 {2}개 가운데 남아 있는 것 {3}개', changes.diff.length, changed.length, changes.created.length, remaining.length)}</p>
      {changed.map((one) => (
        <p key={`${one.category}|${one.key}`} className="font-mono text-xs">
          {t(CATEGORY_LABEL[one.category])} {one.key} — {one.state === 'missing' ? t('지금은 없음') : one.fields.join(', ')}
        </p>
      ))}
      {changes.warnings.length ? <p className="text-xs text-muted">{t('읽지 못한 것 {0}개', changes.warnings.length)}</p> : null}
    </div>
  );
}
