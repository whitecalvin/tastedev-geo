'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import { useRouter } from 'next/navigation';
import { useEditSession } from '@/components/edit-session';
import { currentActiveId, selectServer, useServers } from '@/components/servers/server-store';
import { initialRecoveryStatus, recoveryRequest, recoveryStatus, type RecoveryStatus } from '@/lib/workspace-recovery';
import { workspaceDrafts, type WorkspaceDraft } from '@/lib/workspace-drafts';
import { removeDraftKeys } from '@/lib/tab-state';
import { useT } from '@/lib/i18n/client';
import { buttonClass } from '@/lib/ui';
import { k } from '@/lib/i18n/format';

export function WorkspaceDrafts() {
  const { owner } = useEditSession();
  const servers = useServers();
  return <DraftList key={JSON.stringify([owner, servers.activeId])} />;
}

function DraftList() {
  const t = useT(), router = useRouter(), { owner, check } = useEditSession(), servers = useServers();
  const [drafts, setDrafts] = useState<WorkspaceDraft[]>([]), [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [statuses, setStatuses] = useState<Record<string, { snapshots: string; status: RecoveryStatus }>>({});
  const request = useRef<AbortController | null>(null);
  useEffect(() => () => request.current?.abort(), []);
  const serverId = servers.activeId ?? '';
  const blocked = busy || !!servers.switchingId || !!servers.awaitingId || servers.selectionBlocked;
  const refresh = useCallback(() => {
    try { setDrafts(workspaceDrafts(sessionStorage, owner, serverId)); setError(''); }
    catch { setError(t('브라우저에서 초안 목록을 읽지 못했습니다.')); }
  }, [owner, serverId, t]);
  useEffect(() => { queueMicrotask(refresh); }, [refresh]);
  const probe = async (draft: WorkspaceDraft) => {
    if (blocked) return;
    setBusy(true);
    const controller = new AbortController(); request.current = controller;
    try {
      if (!await check() || currentActiveId() !== serverId || controller.signal.aborted) return;
      const current = workspaceDrafts(sessionStorage, owner, serverId).find(one => one.id === draft.id);
      if (!current || JSON.stringify(current.snapshots) !== JSON.stringify(draft.snapshots)) { refresh(); return; }
      const spec = recoveryRequest(current, owner, serverId); if (!spec) return;
      const response = await fetch(spec.url, { method: 'GET', headers: spec.headers, cache: 'no-store', signal: controller.signal });
      if (response.status === 401) { await check(); return; }
      const body = await response.json().catch(() => null);
      if (!controller.signal.aborted && currentActiveId() === serverId) setStatuses(old => ({ ...old, [draft.id]: { snapshots: JSON.stringify(draft.snapshots), status: recoveryStatus(draft, response.status, body) } }));
    } catch { if (!controller.signal.aborted) setStatuses(old => ({ ...old, [draft.id]: { snapshots: JSON.stringify(draft.snapshots), status: recoveryStatus(draft, 503, null) } })); }
    finally { if (!controller.signal.aborted) setBusy(false); }
  };
  const act = async (draft: WorkspaceDraft, discard: boolean) => {
    if (blocked) return;
    setBusy(true);
    try {
      if (!await check() || currentActiveId() !== serverId) return;
      const current = workspaceDrafts(sessionStorage, owner, serverId).find(one => one.id === draft.id);
      if (!current || JSON.stringify(current.snapshots) !== JSON.stringify(draft.snapshots)) { refresh(); setError(t('초안이 바뀌었습니다. 목록을 확인한 뒤 다시 선택하세요.')); return; }
      if (discard) {
        if (!current.canDiscard) return;
        if (!window.confirm(t('「{0}」 초안을 삭제할까요? 이 동작은 되돌릴 수 없습니다.', current.name || t(current.label)))) return;
        removeDraftKeys(current.keys); refresh();
      } else {
        await selectServer(serverId, router, current.href);
      }
    } catch { setError(t('초안을 처리하지 못했습니다. 목록을 새로고침해 확인하세요.')); }
    finally { setBusy(false); }
  };
  return <section className="mt-8 border-t border-line pt-5" aria-labelledby="recoverable-drafts">
    <div className="flex items-center justify-between gap-3">
      <h2 id="recoverable-drafts" className="text-sm font-semibold">{t('복구 가능한 내 초안')}</h2>
      <button type="button" className={buttonClass} disabled={blocked} onClick={async () => { if (await check()) refresh(); }}>{t('새로고침')}</button>
    </div>
    <p className="mt-2 text-sm text-muted">{t('현재 계정과 선택한 연결의 초안입니다. 탭을 닫아도 보존되며, 복원 후 현재 데이터와 비교하세요.')}</p>
    {error ? <p role="alert" className="mt-3 text-sm text-danger">{error}</p> : null}
    {drafts.length === 0 ? <p className="mt-4 text-sm text-muted">{t('이 연결에 보관된 초안이 없습니다.')}</p> : <ul className="mt-4 divide-y divide-line">
      {drafts.map(draft => {
        const kept = statuses[draft.id];
        const status = kept?.snapshots === JSON.stringify(draft.snapshots) ? kept.status : initialRecoveryStatus(draft);
        return <li key={draft.id} className="flex flex-wrap items-center justify-between gap-3 py-3" data-draft={draft.id} data-recovery-state={status.state}>
        <div className="min-w-0"><p className="break-all text-sm">{t(draft.label)}{draft.name ? ` · ${draft.name}` : ''}</p>
          <p className="mt-1 text-xs font-semibold" role="status">{t(status.title)}</p><p className="mt-1 text-xs text-muted">{t(status.note)}</p></div>
        <div className="flex flex-wrap gap-2">{recoveryRequest(draft, owner, serverId) ? <button type="button" className={buttonClass} disabled={blocked} onClick={() => void probe(draft)}>{t('작업 상태 조회')}</button> : null}<button type="button" className={buttonClass} disabled={blocked} onClick={() => void act(draft, false)}>{t(draft.recovery ? status.action : k('복원'))}</button>
          <button type="button" className={buttonClass} disabled={blocked || !draft.canDiscard} onClick={() => void act(draft, true)}>{t('초안 삭제')}</button></div>
      </li>; })}
    </ul>}
  </section>;
}
