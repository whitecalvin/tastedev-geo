import { nextPublicationStep, type PublicationRecord } from './publication';
import { k } from '@/lib/i18n/format';

export type PublicationRecovery = { state: 'complete' | 'ready' | 'applied' | 'receipt_missing' | 'unavailable' | 'conflict'; label: string; message: string; action: string; blocked: boolean };
export function publicationRecovery(record: Pick<PublicationRecord, 'steps'>, results: Record<string, { status: number; found: boolean }>): PublicationRecovery {
  const step = nextPublicationStep(record as PublicationRecord);
  if (!step) return { state: 'complete', label: k('완료'), message: k('발행과 확인 단계의 완료 기록이 보존되어 있습니다.'), action: k('새 발행은 새 작업으로 준비하세요.'), blocked: false };
  const receipt = record.steps[step];
  if (!receipt?.operationKey) return { state: 'ready', label: k('진행 가능'), message: k('다음 단계 또는 확인 단계를 진행할 수 있습니다.'), action: k('현재 대상과 변경을 확인한 뒤 진행하세요.'), blocked: false };
  const result = results[step];
  if (result?.found && result.status >= 200 && result.status < 300) return { state: 'applied', label: k('서버 반영 확인'), message: k('원래 키의 처리 결과를 서버에서 확인했습니다. 새로 생성하지 않습니다.'), action: k('같은 키로 결과와 현재 리소스를 대조해 이 단계를 마무리하세요.'), blocked: false };
  if (result?.status === 404) return { state: 'receipt_missing', label: k('처리 결과 없음'), message: k('원래 키의 처리 결과가 없습니다. 기존 리소스를 자동 채택하지 않습니다.'), action: k('같은 키로만 재시도하고 충돌하면 현재 리소스를 확인하세요.'), blocked: false };
  if (result?.status === 409 || result?.status === 412) return { state: 'conflict', label: k('충돌 확인 필요'), message: k('원래 처리 결과 또는 현재 리소스와 충돌합니다.'), action: k('키와 기록을 보존하고 현재 변경을 비교하세요. 자동 재실행하지 않습니다.'), blocked: true };
  return { state: 'unavailable', label: k('저장 결과 확인 불가'), message: k('저장소 읽기 실패 또는 Server 복구 상태 때문에 반영 여부를 확정할 수 없습니다.'), action: k('원래 키를 보존하세요. Server 저장소·재시작 복구 상태를 확인한 뒤 현재 기록을 다시 조회하세요.'), blocked: true };
}
