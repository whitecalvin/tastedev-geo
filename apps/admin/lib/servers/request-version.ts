import { getServerStore } from './active';
import { ConnectionConflict } from './connections';
import type { ServerConnection } from './kinds';
import { CONNECTION_HEADER, requestVersion } from './tab-binding';
import { k } from '@/lib/i18n/format';
export function assertConnectionVersion(connection: ServerConnection, headers: Headers, mutating: boolean) {
  const expected = requestVersion(headers, connection.id);
  if (expected === null && !mutating && !headers.has(CONNECTION_HEADER)) return;
  if (!expected) throw new ConnectionConflict(428, 'CONNECTION_VERSION_REQUIRED', k('연결 설정 확인이 필요합니다. 초안을 보존하고 실행 대상을 확인하세요.'));
  const current = getServerStore().get(connection.id);
  if (!current || expected !== current.targetVersion || connection.targetVersion !== current.targetVersion) {
    throw new ConnectionConflict(409, 'CONNECTION_VERSION_CHANGED', k('연결 설정이 변경되었습니다. 초안을 보존하고 현재 연결을 명시적으로 확인하세요.'));
  }
}
export function assertTargetUnchanged(connection: ServerConnection) {
  if (connection.targetVersion && getServerStore().get(connection.id)?.targetVersion !== connection.targetVersion) {
    throw new ConnectionConflict(409, 'CONNECTION_VERSION_CHANGED', k('요청 중 연결 설정이 변경되었습니다. 이전 응답을 사용하지 않았습니다.'));
  }
}
