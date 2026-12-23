import { createHash } from 'node:crypto';
import { dirname, join } from 'node:path';
import { withPublicationLock } from '@/lib/help/publication-store';
import { PublicationError } from '@/lib/help/publication';
import { ConnectionConflict } from './connections';
import { k } from '@/lib/i18n/format';
export async function connectionLease<T>(scope: string, run: () => Promise<T>): Promise<T> {
  const file = process.env.TASTEGEO_ADMIN_SERVERS_FILE || process.env.TASTEGEO_ADMIN_CREDENTIALS_FILE;
  if (!file) throw new ConnectionConflict(503, 'CONNECTION_LOCK_UNAVAILABLE', k('연결 잠금 저장 위치를 확인하세요.'));
  const hex = createHash('sha256').update(scope).digest('hex').slice(0, 32);
  const id = `${hex.slice(0,8)}-${hex.slice(8,12)}-${hex.slice(12,16)}-${hex.slice(16,20)}-${hex.slice(20)}`;
  try { return await withPublicationLock(join(dirname(file), 'connection-leases'), id, run); }
  catch (error) { if (error instanceof PublicationError) throw new ConnectionConflict(error.status, 'CONNECTION_BUSY', k('다른 요청이 연결을 사용하거나 변경하고 있습니다. 현재 상태를 확인한 뒤 다시 시도하세요.')); throw error; }
}
