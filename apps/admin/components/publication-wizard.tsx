'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import Image from 'next/image';
import { useServers } from '@/components/servers/server-store';
import { useEditSession } from '@/components/edit-session';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { roleAtLeast, type Role } from '@/lib/auth/roles';
import { nextPublicationStep, publicationConfig, publicationLabels, publicationRequest, publicationSteps, type PublicationConfig, type PublicationRecord } from '@/lib/help/publication';
import { archivePublicationProgress, readPublicationHistory, publicationProgress, publicationProgressKey, publicationServerProgress, type PublicationProgress } from '@/lib/help/publication-progress';
import type { PublicationRecovery } from '@/lib/help/publication-recovery';
import { tr, useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';

type RecordView = Omit<PublicationRecord, 'owner' | 'target'> & { targetChanged?: boolean };
const fields = { workspace: k('발행 워크스페이스'), store: k('PostGIS 저장소 이름'), layer: k('발행 레이어 이름'), schema: k('DB 스키마'), table: k('DB 테이블') };
const defaults: PublicationConfig = { workspace: 'publish_sample', store: 'postgis', layer: 'features', schema: 'public', table: 'features', geometry: 'point' };
export function PublicationWizard({ role, samples = false }: { role: Role; samples?: boolean }) {
  const { owner } = useEditSession();
  const { activeId } = useServers();
  return <PublicationPanel key={JSON.stringify([owner, activeId])} role={role} samples={samples} serverId={activeId ?? ''} />;
}

function PublicationPanel({ role, samples, serverId }: { role: Role; samples: boolean; serverId: string }) {
  const t = useT();
  const { owner, check, expired } = useEditSession();
  const initial: PublicationProgress = { owner, serverId, config: defaults, recordId: null, createKey: null, targetRevision: null };
  const [progress, setProgress] = useState(initial), progressRef = useRef(initial);
  const [record, setRecord] = useState<RecordView | null>(null), [records, setRecords] = useState<RecordView[]>([]);
  const [target, setTarget] = useState<string | null>(null), [targetChanged, setTargetChanged] = useState(false);
  const [confirmed, setConfirmed] = useState(false), [busy, setBusy] = useState(false), [needsRead, setNeedsRead] = useState(false);
  const [error, setError] = useState(''), [restored, setRestored] = useState(false), [currentLayer, setCurrentLayer] = useState(''), [image, setImage] = useState('');
  const [results, setResults] = useState<Record<string, { status: number; found: boolean }>>({});
  const [recovery, setRecovery] = useState<PublicationRecovery | null>(null);
  const controller = useRef<AbortController | null>(null);
  const [history, setHistory] = useState<PublicationProgress[]>([]);
  useEffect(() => { try { const rows = readPublicationHistory(sessionStorage, owner, serverId); queueMicrotask(() => setHistory(rows)); } catch { queueMicrotask(() => setError(tr('이전 진행 기록을 확인할 수 없습니다. 원본을 보존했습니다.'))); } }, [owner, serverId]);
  const key = publicationProgressKey(owner, serverId);
  const persist = useCallback((next: PublicationProgress) => {
    const safe = publicationProgress(next, owner, serverId);
    if (!safe) { setError(tr('입력은 한글·영문·숫자·밑줄 63자 이하로 작성하세요. 비밀번호·연결 문자열은 보관하지 않습니다.')); return false; }
    setProgress(safe); progressRef.current = safe;
    try { sessionStorage.setItem(key, JSON.stringify(safe)); return true; }
    catch { setError(tr('진행 상태를 브라우저에 보관하지 못했습니다. 요청을 보내지 않았습니다. 서버 기록 목록에서 확인하세요.')); return false; }
  }, [key, owner, serverId]);
  const headers = useCallback(() => ({ 'content-type': 'application/json', 'x-tastegeo-server-id': serverId, 'x-tastegeo-draft-owner': owner }), [serverId, owner]);
  const load = useCallback(async (id?: string) => {
    if (!serverId) return;
    const current = new AbortController(); controller.current?.abort(); controller.current = current;
    setBusy(true); setConfirmed(false); setError(''); setRecovery(null);
    try {
      if (!await check()) return;
      let response = await fetch(`/api/help/publication${id ? `?id=${encodeURIComponent(id)}` : ''}`, { headers: headers(), cache: 'no-store', signal: current.signal });
      if (response.status === 401) { expired(); return; }
      // A lost create may not have reached Admin. Confirm absence/read the
      // current target, then offer the original create key rather than a new id.
      let loadedId = id;
      if (response.status === 404 && id === progressRef.current.createKey) {
        response = await fetch('/api/help/publication', { headers: headers(), cache: 'no-store', signal: current.signal });
        if (response.status === 401) { expired(); return; }
        loadedId = undefined;
      }
      const body = await response.json();
      if (!response.ok) throw Error(body.message);
      if (current.signal.aborted) return;
      const recovered = loadedId && body.record
        ? publicationServerProgress(owner, serverId, body.record, body.recordTargetRevision ?? body.targetRevision)
        : { ...progressRef.current, targetRevision: progressRef.current.targetRevision ?? body.targetRevision };
      const previous = progressRef.current;
      // An intent whose create never reached Admin has no server record yet.
      // Selecting another record must not discard its only recovery key.
      if (recovered.recordId && (previous.createKey || previous.recordId) && recovered.recordId !== (previous.recordId ?? previous.createKey)) {
        setHistory(archivePublicationProgress(sessionStorage, previous));
      }
      const binding = recovered.targetRevision;
      const changed = body.targetChanged === true || !!binding && binding !== body.targetRevision;
      setTarget(body.targetRevision); setTargetChanged(changed); setNeedsRead(changed || body.recovery?.blocked === true);
      persist(recovered);
      if (changed) { setRecord(body.record ?? null); setRecords([]); setResults({}); setCurrentLayer(''); setImage(''); setError(tr('연결 설정이 바뀌었습니다. 이전 진행을 다른 대상으로 이어가지 않습니다.')); return; }
      setRecovery(body.recovery ?? null);
      setRecord(loadedId ? body.record : null); setRecords(body.records ?? []); setCurrentLayer(body.currentLayer ?? ''); setResults(body.operationResults ?? {}); setImage('');
    } catch (caught) { if (!current.signal.aborted) { setNeedsRead(true); setError(caught instanceof Error ? caught.message : tr('기록을 조회하지 못했습니다.')); } }
    finally { if (controller.current === current) setBusy(false); }
  }, [serverId, owner, headers, check, expired, persist]);
  useEffect(() => {
    let saved: PublicationProgress | null = null;
    try { saved = publicationProgress(JSON.parse(sessionStorage.getItem(key) ?? 'null'), owner, serverId); } catch { /* Ignore malformed/legacy state. */ }
    if (saved) { progressRef.current = saved; queueMicrotask(() => { setProgress(saved); setRestored(true); }); }
    queueMicrotask(() => { void load(saved?.recordId ?? undefined); });
    return () => controller.current?.abort();
  }, [key, owner, serverId, load]);
  const next = record ? nextPublicationStep(record as PublicationRecord) : undefined;
  const preview = record && next ? publicationRequest(record.config, next) : null;
  const permitted = roleAtLeast(role, 'editor');
  const execute = async (action: 'create' | 'next' | 'refresh-layer') => {
    if (busy || !confirmed || !target || targetChanged || needsRead || !await check()) return;
    setRecovery(null);
    let intent = progress;
    if (action === 'create') {
      try { publicationConfig(progress.config); } catch (caught) { setError(caught instanceof Error ? caught.message : tr('입력을 확인하세요.')); return; }
      const id = progress.createKey ?? crypto.randomUUID();
      intent = { ...progress, createKey: id, recordId: id, targetRevision: target };
    }
    // Durable local pointer precedes dispatch, including record creation.
    if (!persist(intent)) return;
    const current = new AbortController(); controller.current?.abort(); controller.current = current;
    setBusy(true); setError(''); setImage(''); setConfirmed(false);
    try {
      const response = await fetch('/api/help/publication', { method: 'POST', headers: { ...headers(), 'x-tastegeo-publication-wizard': '1', 'x-tastegeo-publication-target': target }, signal: current.signal, body: JSON.stringify({ action, confirm: true, config: intent.config, createKey: intent.createKey, id: record?.id, revision: record?.revision }) });
      if (response.status === 401) { expired(); return; }
      const body = await response.json();
      if (!response.ok) throw Error(body.message ?? `HTTP ${response.status}`);
      if (!current.signal.aborted) { setRecord(body.record); setNeedsRead(false); setCurrentLayer(body.currentLayer ?? ''); setResults({}); if (body.image) setImage(body.image); persist({ ...intent, recordId: body.record.id }); }
    } catch (caught) { if (!current.signal.aborted) { setNeedsRead(true); setError(caught instanceof Error ? caught.message : tr('응답을 확인하지 못했습니다.')); } }
    finally { if (controller.current === current) setBusy(false); }
  };
  const archiveCurrent = () => {
    const value = progressRef.current;
    if (!value.recordId && !value.createKey && JSON.stringify(value.config) === JSON.stringify(defaults)) return true;
    try { setHistory(archivePublicationProgress(sessionStorage, value)); return true; }
    catch (caught) { setError(caught instanceof Error ? caught.message : tr('기존 진행을 보관하지 못했습니다. 새 작업을 시작하지 않았습니다.')); return false; }
  };
  const restoreHistory = (value: PublicationProgress) => {
    if (!archiveCurrent() || !persist(value)) return;
    setConfirmed(false); setRecord(null); setRestored(true); setNeedsRead(true);
    void load(value.recordId ?? undefined);
  };
  const reset = () => {
    if (!archiveCurrent()) return;
    if (!persist({ ...initial, targetRevision: null })) return;
    setRecord(null); setRestored(false); setNeedsRead(false); setTargetChanged(false); setConfirmed(false); setError(''); setResults({}); setCurrentLayer(''); setImage('');
    void load();
  };
  return <div className="flex flex-col gap-4">
    {!samples ? <PageHeader eyebrow={t('카탈로그')} title={t('레이어 발행 마법사')} description={t('새 워크스페이스에 PostGIS 레이어를 발행하고 중단한 단계부터 안전하게 이어갑니다.')} /> : null}
    <Section title={samples ? t('REST 레이어 발행') : t('발행 준비와 진행')}>
      <div className="space-y-3 text-sm">
        <p>{t('Server에 설정된 POSTGIS_URL 참조와 기존 EPSG:4326 테이블을 사용합니다. 비밀번호·연결 문자열을 입력하거나 원본 테이블을 변경하지 않습니다.')}</p>
        <p>{t('완료된 단계는 서버 기록으로 보존합니다. 응답이 불명확하면 기록을 다시 조회하고 원래 처리 결과를 확인한 뒤 재개하세요. 기존 리소스는 자동 채택·삭제하지 않습니다.')}</p>
        {restored ? <Notice tone="warning">{t('본인 계정과 연결의 진행 상태를 복원했습니다. 서버 기록과 다음 단계를 확인하세요.')}</Notice> : null}
        <div className="flex flex-wrap gap-2">
          <button className={buttonClass} disabled={busy || !serverId} onClick={() => void load()}>{t('발행 기록 목록')}</button>
          {progress.recordId ? <button className={buttonClass} disabled={busy} onClick={() => void load(progress.recordId!)}>{t('현재 기록 다시 조회')}</button> : null}
          <button className={buttonClass} disabled={busy || !target} onClick={reset}>{t('새 발행 준비')}</button>
        </div>
        {history.length ? <details><summary>{t('보관된 이전 진행 {0}개', history.length)}</summary><ul>{history.map((value, index) => <li key={value.recordId ?? value.createKey ?? index} className="mt-2 flex flex-wrap items-center gap-2"><span>{value.config.workspace} · {value.config.layer}</span><code>{value.recordId ?? value.createKey ?? t('미전송 초안')}</code><button className={buttonClass} disabled={busy} onClick={() => restoreHistory(value)}>{t('이전 진행 보기')}</button></li>)}</ul></details> : null}
        {targetChanged ? <Notice tone="warning">{t('이전 대상의 발행 기록입니다. 완료 단계와 작업 키는 보존하며 이 연결에서는 읽기 전용입니다. 새 발행은 새 작업 키로 준비하세요.')}</Notice> : null}
        {!record ? <>
          {progress.recordId ? <p className="break-all text-xs">{t('보관된 발행 기록')}: <code>{progress.recordId}</code></p> : null}
          <label className={labelClass}>{t('이전 발행 기록')}<select aria-label={t('이전 발행 기록')} className={inputClass} value="" disabled={busy || targetChanged} onChange={event => { if (event.target.value) void load(event.target.value); }}><option value="">{t('기록 선택')}</option>{records.map(item => <option key={item.id} value={item.id}>{item.config.workspace} · {item.createdAt}{item.targetChanged ? ` · ${t('이전 대상 (조회 전용)')}` : ''}</option>)}</select></label>
          <div className="grid gap-3 md:grid-cols-2">{Object.entries(fields).map(([field, label]) => <label className={labelClass} key={field}>{t(label)}<input aria-label={t(label)} className={inputClass} value={progress.config[field as keyof typeof fields]} disabled={busy || !permitted || !!progress.createKey || targetChanged} onChange={event => { setConfirmed(false); persist({ ...progress, config: { ...progress.config, [field]: event.target.value } }); }} /></label>)}
            <label className={labelClass}>{t('도형 종류')}<select aria-label={t('도형 종류')} className={inputClass} value={progress.config.geometry} disabled={busy || !permitted || !!progress.createKey || targetChanged} onChange={event => { setConfirmed(false); persist({ ...progress, config: { ...progress.config, geometry: event.target.value as PublicationConfig['geometry'] } }); }}><option value="point">{t('점')}</option><option value="line">{t('선')}</option><option value="polygon">{t('면')}</option></select></label>
          </div>
        </> : <>
          <p className="break-all font-mono text-xs" data-testid="publication-id">{record.id} · {t('버전 {0}', record.revision)} · {record.config.workspace}:{record.config.layer}</p>
          {record.lockRecoveries ? <p>{t('중단된 실행 잠금 복구: {0}회', record.lockRecoveries)}</p> : null}
          <ol className="space-y-1" aria-label={t('발행 진행 상태')}>{publicationSteps.map(step => <li key={step}>{t(publicationLabels[step])}: <strong>{record.steps[step]?.state ?? t('대기')}</strong>{record.steps[step]?.message ? <span className="ml-2 text-muted">{t(record.steps[step]?.message ?? '')}</span> : null}{results[step] ? <span> · {t('서버 결과')} {results[step].found ? t('확인됨') : t('미확정(HTTP {0})', results[step].status)}</span> : null}</li>)}</ol>
          {recovery ? <Notice tone={recovery.blocked ? 'warning' : recovery.state === 'complete' || recovery.state === 'applied' ? 'ok' : 'warning'} title={t('저장 복구 상태: {0}', t(recovery.label))}><p data-testid="publication-recovery-state" data-state={recovery.state}>{t(recovery.message)}</p><p>{t('후속 조치')}: {t(recovery.action)}</p></Notice> : null}
          {samples && preview ? <pre className="overflow-auto border border-line p-3 text-xs">{preview.method} {preview.path}{preview.body ? `\nContent-Type: ${preview.media}\n\n${preview.body}` : ''}</pre> : null}
          {!next ? <Notice tone="ok">{t('발행과 피처·지도 확인이 완료됐습니다.')}</Notice> : null}
          {currentLayer ? <details open><summary>{t('현재 레이어 내용')}</summary><pre className="overflow-auto whitespace-pre-wrap break-all text-xs">{currentLayer}</pre></details> : null}
        </>}
        <label className="flex items-start gap-2"><input type="checkbox" aria-label={t('발행 변경 확인')} disabled={busy || !permitted || targetChanged || needsRead} checked={confirmed} onChange={event => setConfirmed(event.target.checked)} />{t('선택한 연결과 다음 변경을 확인했습니다. 기준 갱신은 현재 레이어 내용을 검토한 뒤 실행합니다.')}</label>
        {!permitted ? <p className="text-danger">{t('편집자 이상만 발행 단계를 실행할 수 있습니다.')}</p> : null}
        {error ? <Notice tone="danger">{t(error)} {t('기록을 다시 조회한 뒤 재개하세요.')}</Notice> : null}
        <div className="flex flex-wrap gap-2">
          <button className={primaryButtonClass} disabled={busy || !serverId || !target || targetChanged || needsRead || !permitted || !confirmed || (!!record && !next)} onClick={() => void execute(record ? 'next' : 'create')}>{busy ? t('처리 중…') : record ? t('다음 발행 단계 실행') : progress.createKey ? t('발행 기록 생성 재확인') : t('새 발행 기록 만들기')}</button>
          {record?.steps.featuretype?.state === 'done' && record.steps.apply?.state !== 'done' ? <button className={buttonClass} disabled={busy || !permitted || !confirmed || needsRead || !currentLayer} onClick={() => void execute('refresh-layer')}>{t('현재 레이어 기준 갱신')}</button> : null}
        </div>
        {image ? <div><p>{t('지도 예제 범위')}: 126,36,128,38 (EPSG:4326)</p><Image unoptimized src={`data:image/png;base64,${image}`} alt={t('발행한 PostGIS 레이어 지도')} width={512} height={320} className="max-w-full border border-line" /></div> : null}
      </div>
    </Section>
  </div>;
}
