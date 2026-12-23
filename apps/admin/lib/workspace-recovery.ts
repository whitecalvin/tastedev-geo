import type { WorkspaceDraft } from './workspace-drafts';
import { publicationLabels, publicationSteps } from './help/publication';
import { k } from '@/lib/i18n/format';

export type RecoveryStatus = { state: 'draft' | 'required' | 'unconfirmed' | 'progress' | 'completed' | 'conflict' | 'unavailable'; title: string; action: string; note: string };
const unavailable = (): RecoveryStatus => ({ state: 'unavailable', title: k('상태 조회 불가'), action: k('원래 화면 열기'), note: k('복구 키를 보존했습니다. 연결과 로그인 상태를 확인한 뒤 다시 조회하세요.') });
const conflict = (): RecoveryStatus => ({ state: 'conflict', title: k('현재 데이터 비교 필요'), action: k('현재 데이터 비교'), note: k('세대·연결 또는 서버 데이터가 바뀌었습니다. 자동 재전송이나 기준 갱신을 하지 않습니다.') });
export function initialRecoveryStatus(draft: WorkspaceDraft): RecoveryStatus {
  if (draft.recovery?.kind === 'feature' && draft.recovery.key || draft.recovery?.kind === 'publication' && draft.recovery.id) return { state: 'required', title: k('처리 결과 확인 필요'), action: k('원래 작업 열기'), note: k('작업 상태 조회는 저장·발행을 실행하지 않습니다.') };
  return { state: 'draft', title: k('미저장 초안'), action: k('편집 복원'), note: k('원래 화면에서 현재 데이터와 비교한 뒤 저장하세요.') };
}
/** A probe is always an Admin GET; never prepare a new key or execute an operation. */
export function recoveryRequest(draft: WorkspaceDraft, owner: string, serverId: string) {
  const headers = { 'x-tastegeo-draft-owner': owner, 'x-tastegeo-server-id': serverId };
  const pointer = draft.recovery;
  if (pointer?.kind === 'feature' && pointer.key) return { url: '/api/tastegeo/features/operations?' + new URLSearchParams({ key: pointer.key, layer: pointer.layer, ...(pointer.generation ? { generation: pointer.generation } : {}) }), headers };
  if (pointer?.kind === 'publication' && pointer.id) return { url: '/api/help/publication?' + new URLSearchParams({ id: pointer.id }), headers };
  return null;
}
export function recoveryStatus(draft: WorkspaceDraft, status: number, body: unknown): RecoveryStatus {
  if ([409, 412, 428].includes(status)) return conflict();
  const pointer = draft.recovery;
  if (status === 404) return { state: 'unconfirmed', title: k('처리 기록 없음'), action: k('원래 요청 확인'), note: k('기록 없음은 미실행의 증명이 아닙니다. 원래 복구 키를 보존하고 작업 화면에서 확인하세요.') };
  if (status !== 200 || !body || typeof body !== 'object') return unavailable();
  const data = body as Record<string, unknown>;
  if (pointer?.kind === 'feature') {
    if (data.key !== pointer.key) return unavailable();
    if (data.state === 'blocked') return conflict();
    if (data.state === 'unconfirmed') return { state: 'unconfirmed', title: k('완료 결과 미확정'), action: k('원래 요청 확인'), note: k('조회만 수행했습니다. 재시도가 필요하면 편집 화면에서 같은 요청으로 명시적으로 실행하세요.') };
    if (data.state === 'completed' && data.result && typeof data.result === 'object') {
      const result = data.result as Record<string, unknown>;
      if (!['inserted', 'updated', 'deleted'].every(key => Number.isSafeInteger(result[key]) && (result[key] as number) >= 0)) return unavailable();
      return { state: 'completed', title: k('저장 완료'), action: k('완료 결과 반영'), note: k('편집 화면에서 저장 결과 확인을 눌러 완료 결과를 반영하세요. 새 저장 요청은 보내지 않습니다.') };
    }
    return unavailable();
  }
  if (pointer?.kind !== 'publication') return unavailable();
  if (pointer.targetRevision && pointer.targetRevision !== data.targetRevision) return conflict();
  const record = data.record as { id?: unknown; steps?: Record<string, { state?: unknown; status?: unknown }> } | undefined;
  if (!record || record.id !== pointer.id || !record.steps || typeof record.steps !== 'object') return unavailable();
  if (data.currentLayerChanged === true) return conflict();
  if (data.currentLayerStatus === 404 || data.currentLayerStatus === 409 || data.currentLayerStatus === 412) return conflict();
  if (typeof data.currentLayerStatus === 'number' && data.currentLayerStatus !== 200) return unavailable();
  const next = publicationSteps.find(step => record.steps![step]?.state !== 'done');
  if (!next) return { state: 'completed', title: k('발행 완료'), action: k('발행 결과 열기'), note: k('완료된 단계와 서버 결과를 원래 발행 기록에서 확인하세요.') };
  const receipt = record.steps[next];
  const result = (data.operationResults as Record<string, { status?: number; found?: boolean }> | undefined)?.[next];
  if ([404, 409, 412, 428].includes(Number(receipt?.status)) || [409, 412].includes(Number(result?.status))) return conflict();
  if (result?.found && typeof result.status === 'number' && result.status >= 200 && result.status < 300) return { state: 'progress', title: k('서버 처리 완료 · 단계 확인 필요'), action: k('완료 단계 확인'), note: k('원래 발행 화면에서 같은 복구 키의 결과를 반영한 뒤 남은 단계를 진행하세요.') };
  if (receipt?.state === 'pending' || receipt?.state === 'applied') return { state: 'unconfirmed', title: k('발행 단계 미확정'), action: k('원래 요청 확인'), note: k('완료 단계와 복구 키를 보존했습니다. 조회 결과를 확인한 뒤 명시적으로 계속하세요.') };
  return { state: 'progress', title: receipt?.state === 'failed' ? k('발행 중단 · 조치 후 재개') : k('발행 진행 중'), action: k('발행 계속'), note: publicationLabels[next] };
}
