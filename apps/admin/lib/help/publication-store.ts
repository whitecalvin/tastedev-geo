import { createHash, randomUUID } from 'node:crypto';
import { mkdir, open, readFile, rename, unlink, writeFile } from 'node:fs/promises';
import { dirname, isAbsolute, join } from 'node:path';
import { PublicationError, type PublicationRecord } from './publication';

export function publicationDirectory(environment: Record<string, string | undefined> = process.env): string {
  const configured = environment.TASTEGEO_ADMIN_PUBLICATIONS_DIR;
  const credentials = environment.TASTEGEO_ADMIN_CREDENTIALS_FILE;
  const path = configured || (credentials ? join(dirname(credentials), 'publications') : '');
  if (!path || !isAbsolute(path)) throw new PublicationError(503, '절대 경로의 발행 기록 저장 위치를 설정하세요.');
  return path;
}
const validId = (id: string) => /^[0-9a-f-]{36}$/.test(id);
export const publicationTarget = (value: unknown) => createHash('sha256').update(JSON.stringify(value)).digest('hex');
export async function readPublication(directory: string, id: string, owner: string, serverId: string): Promise<PublicationRecord> {
  if (!validId(id)) throw new PublicationError(404, '발행 기록이 없습니다.');
  let record: PublicationRecord;
  try { record = JSON.parse(await readFile(join(directory, id + '.json'), 'utf8')); }
  catch { throw new PublicationError(404, '발행 기록이 없습니다.'); }
  if (record.owner !== owner || record.serverId !== serverId) throw new PublicationError(404, '발행 기록이 없습니다.');
  return record;
}
export async function savePublication(directory: string, record: PublicationRecord) {
  await mkdir(directory, { recursive: true, mode: 0o700 });
  const path = join(directory, record.id + '.json'), temporary = path + '.' + randomUUID() + '.tmp';
  const file = await open(temporary, 'wx', 0o600);
  try { await file.writeFile(JSON.stringify(record)); await file.sync(); }
  finally { await file.close(); }
  await rename(temporary, path);
}
/** Exclusive file lease across Admin workers. A crashed worker's lease is never stolen automatically. */
export async function withPublicationLock<T>(directory: string, id: string, run: () => Promise<T>): Promise<T> {
  if (!validId(id)) throw new PublicationError(404, '발행 기록이 없습니다.');
  await mkdir(directory, { recursive: true, mode: 0o700 });
  const path = join(directory, id + '.lock');
  try { await writeFile(path, JSON.stringify({ pid: process.pid, at: new Date().toISOString() }), { flag: 'wx', mode: 0o600 }); }
  catch (error) { if ((error as NodeJS.ErrnoException).code === 'EEXIST') throw new PublicationError(409, '다른 실행이 진행 중입니다. 기록을 다시 조회하세요. 중단된 실행의 잠금은 운영자가 확인해야 합니다.'); throw error; }
  try { return await run(); } finally { await unlink(path); }
}
