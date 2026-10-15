'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import Image from 'next/image';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { useServers } from '@/components/servers/server-store';
import { useEditSession } from '@/components/edit-session';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { roleAtLeast, type Role } from '@/lib/auth/roles';
import { nextPublicationStep, publicationLabels, publicationRequest, publicationSteps, type PublicationConfig, type PublicationRecord } from '@/lib/help/publication';

type RecordView = Omit<PublicationRecord, 'owner' | 'target'>;
const fields = { workspace: '발행 워크스페이스', store: 'PostGIS 저장소 이름', layer: '발행 레이어 이름', schema: 'DB 스키마', table: 'DB 테이블' };
export function RestPublicationHelp({ role }: { role: Role }) {
  const servers = useServers(), session = useEditSession(), serverId = servers.activeId;
  const [config, setConfig] = useState<PublicationConfig>({ workspace: 'publish_sample', store: 'postgis', layer: 'features', schema: 'public', table: 'features', geometry: 'point' });
  const [records, setRecords] = useState<RecordView[]>([]), [record, setRecord] = useState<RecordView | null>(null);
  const [boundServer, setBoundServer] = useState<string | null>(null), [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState(false), [error, setError] = useState(''), [currentLayer, setCurrentLayer] = useState(''), [image, setImage] = useState('');
  const controller = useRef<AbortController | null>(null);
  const headers = useCallback(() => ({ 'content-type': 'application/json', 'x-tastegeo-server-id': serverId ?? '', 'x-tastegeo-draft-owner': session.owner }), [serverId, session.owner]);
  const load = useCallback(async (id?: string) => {
    const current = new AbortController(); controller.current?.abort(); controller.current = current;
    setBusy(true); setConfirmed(false); setError('');
    try {
      if (!await session.check()) return;
      const response = await fetch(`/api/help/publication${id ? `?id=${encodeURIComponent(id)}` : ''}`, { headers: headers(), cache: 'no-store', signal: current.signal });
      if (response.status === 401) { session.expired(); return; }
      const body = await response.json(); if (!response.ok) throw Error(body.message);
      if (!current.signal.aborted) { setBoundServer(serverId); if (id) { setRecord(body.record); setCurrentLayer(body.currentLayer ?? ''); setImage(''); } else { setRecords(body.records); setRecord(null); setCurrentLayer(''); setImage(''); } }
    } catch (caught) { if (!current.signal.aborted) setError(caught instanceof Error ? caught.message : '기록을 조회하지 못했습니다.'); }
    finally { if (controller.current === current) setBusy(false); }
  }, [headers, serverId, session]);
  useEffect(() => { queueMicrotask(() => { if (serverId) void load(); }); return () => controller.current?.abort(); }, [serverId, load]);
  const shown = boundServer === serverId ? record : null;
  const next = shown ? nextPublicationStep(shown as PublicationRecord) : undefined;
  const preview = shown && next ? publicationRequest(shown.config, next) : null;
  const permitted = roleAtLeast(role, 'editor');
  const execute = async (action: 'create' | 'next' | 'refresh-layer') => {
    const current = new AbortController(); controller.current?.abort(); controller.current = current;
    setBusy(true); setError(''); setImage('');
    try {
      if (!await session.check()) return;
      const response = await fetch('/api/help/publication', { method: 'POST', headers: headers(), signal: current.signal, body: JSON.stringify({ action, confirm: confirmed, config, id: shown?.id, revision: shown?.revision }) });
      if (response.status === 401) { session.expired(); return; }
      const body = await response.json();
      if (!response.ok) throw Error(body.message ?? `HTTP ${response.status}`);
      if (!current.signal.aborted) { setBoundServer(serverId); setRecord(body.record); setCurrentLayer(body.currentLayer ?? ''); if (body.image) setImage(body.image); }
    } catch (caught) { if (!current.signal.aborted) setError(caught instanceof Error ? caught.message : '발행 단계를 실행하지 못했습니다.'); }
    finally { if (controller.current === current) { setBusy(false); setConfirmed(false); } }
  };
  return <Section title="REST 레이어 발행" description="새 워크스페이스에 PostGIS 레이어를 단계별로 발행합니다. 기존 DB 테이블의 데이터와 기존 카탈로그는 보존합니다.">
    <div className="space-y-3 text-sm">
      <p>Server에 POSTGIS_URL 연결 참조가 설정돼 있어야 합니다. 비밀번호·연결 문자열은 입력하지 않습니다. 기존 테이블의 EPSG:4326 공간 데이터를 사용하며 원본 테이블을 생성·수정·삭제하지 않습니다.</p>
      <p>발행 기록은 계정·연결별로 서버에 저장합니다. 재로그인 후 기록을 조회해 이어갈 수 있습니다. 응답 유실·프로세스 재시작 후에는 같은 멱등성 키로 원래 결과를 확인하고 재시도합니다. 완료된 리소스를 자동 삭제하거나 같은 이름만으로 채택하지 않습니다. 중단된 같은 장비의 실행 잠금은 프로세스 종료를 확인한 경우에만 복구합니다.</p>
      <p>미리보기는 각 단계와 동등한 REST 요청입니다. 실제 쓰기는 Server의 /rest/publication-operations/{'{key}'}에서 변경과 처리 결과를 함께 저장합니다. 멱등성 키와 계정 범위는 서버가 관리합니다.</p>
      <div className="flex flex-wrap gap-2">
        <button className={buttonClass} disabled={busy || !serverId} onClick={() => void load()}>발행 기록 목록</button>
        {shown ? <button className={buttonClass} disabled={busy} onClick={() => void load(shown.id)}>현재 기록 다시 조회</button> : null}
      </div>
      {!shown ? <>
        <label className={labelClass}>이전 발행 기록<select aria-label="이전 발행 기록" className={inputClass} value="" disabled={busy || boundServer !== serverId} onChange={event => { if (event.target.value) void load(event.target.value); }}><option value="">기록 선택</option>{records.map(item => <option key={item.id} value={item.id}>{item.config.workspace} · {item.createdAt}</option>)}</select></label>
        <div className="grid gap-3 md:grid-cols-2">{Object.entries(fields).map(([key, label]) => <label className={labelClass} key={key}>{label}<input aria-label={label} className={inputClass} value={config[key as keyof typeof fields]} disabled={busy || !permitted} onChange={event => { setConfig(value => ({ ...value, [key]: event.target.value })); setConfirmed(false); }} /></label>)}
          <label className={labelClass}>도형 종류<select aria-label="도형 종류" className={inputClass} value={config.geometry} disabled={busy || !permitted} onChange={event => { setConfig(value => ({ ...value, geometry: event.target.value as PublicationConfig['geometry'] })); setConfirmed(false); }}><option value="point">점</option><option value="line">선</option><option value="polygon">면</option></select></label>
        </div>
      </> : <>
        <p className="break-all font-mono text-xs" data-testid="publication-id">{shown.id} · 버전 {shown.revision} · {shown.config.workspace}:{shown.config.layer}</p>
        {shown.lockRecoveries ? <p>중단된 실행 잠금 복구: {shown.lockRecoveries}회</p> : null}
        <ol className="space-y-1" aria-label="발행 진행 상태">{publicationSteps.map(step => <li key={step}>{publicationLabels[step]}: <strong>{shown.steps[step]?.state ?? '대기'}</strong>{shown.steps[step]?.message ? <span className="ml-2 text-muted">{shown.steps[step]?.message}</span> : null}</li>)}</ol>
        {preview ? <pre className="overflow-auto border border-line p-3 text-xs">{preview.method} {preview.path}{preview.body ? `\nContent-Type: ${preview.media}\n\n${preview.body}` : ''}{next === 'apply' ? '\nIf-Match: 현재 레이어의 ETag (서버에서 자동 첨부)' : ''}</pre> : <Notice tone="ok">발행과 조회·지도 확인이 완료됐습니다.</Notice>}
        {currentLayer ? <details open><summary>현재 레이어 내용</summary><pre className="overflow-auto whitespace-pre-wrap break-all text-xs">{currentLayer}</pre></details> : null}
      </>}
      <label className="flex items-start gap-2"><input type="checkbox" aria-label="발행 변경 확인" disabled={busy || !permitted} checked={confirmed} onChange={event => setConfirmed(event.target.checked)} />선택한 연결의 실제 변경과 요청 내용을 확인했습니다. 기준 갱신은 위의 현재 레이어 내용을 검토하고 스타일을 적용할 때 사용합니다.</label>
      {!permitted ? <p className="text-danger">편집자 이상만 발행 단계를 실행할 수 있습니다.</p> : null}
      {error ? <Notice tone="danger">{error} 기록을 다시 조회한 뒤 실패한 단계부터 재개하세요.</Notice> : null}
      <div className="flex flex-wrap gap-2">
        <button className={primaryButtonClass} disabled={busy || !serverId || !permitted || !confirmed || (!!shown && !next)} onClick={() => void execute(shown ? 'next' : 'create')}>{busy ? '처리 중…' : shown ? '다음 발행 단계 실행' : '새 발행 기록 만들기'}</button>
        {shown?.steps.featuretype?.state === 'done' && shown.steps.apply?.state !== 'done' ? <button className={buttonClass} disabled={busy || !permitted || !confirmed || !currentLayer} onClick={() => void execute('refresh-layer')}>현재 레이어 기준 갱신</button> : null}
      </div>
      {boundServer === serverId && image ? <div><p>지도 예제 범위: 126,36,128,38 (EPSG:4326). 범위 밖의 데이터는 기존 지도 미리보기에서 확인하세요.</p><Image unoptimized src={`data:image/png;base64,${image}`} alt="발행한 PostGIS 레이어 지도" width={512} height={320} className="max-w-full border border-line" /></div> : null}
    </div>
  </Section>;
}
