import { createHash, randomUUID } from 'node:crypto';
import { mkdir, open, readFile, realpath, rename, unlink, writeFile } from 'node:fs/promises';
import { dirname, isAbsolute, join } from 'node:path';
import { hostname } from 'node:os';
import { createServer } from 'node:net';
import { PublicationError, type PublicationRecord } from './publication';
import { k } from '@/lib/i18n/format';

export function publicationDirectory(environment: Record<string, string | undefined> = process.env): string {
  const configured = environment.TASTEGEO_ADMIN_PUBLICATIONS_DIR;
  const credentials = environment.TASTEGEO_ADMIN_CREDENTIALS_FILE;
  const path = configured || (credentials ? join(dirname(credentials), 'publications') : '');
  if (!path || !isAbsolute(path)) throw new PublicationError(503, k('절대 경로의 발행 기록 저장 위치를 설정하세요.'));
  return path;
}
const validId = (id: string) => /^[0-9a-f-]{36}$/.test(id);
export const publicationTarget = (value: unknown) => createHash('sha256').update(JSON.stringify(value)).digest('hex');
export async function readPublication(directory: string, id: string, owner: string, serverId: string): Promise<PublicationRecord> {
  if (!validId(id)) throw new PublicationError(404, k('발행 기록이 없습니다.'));
  let record: PublicationRecord;
  try { record = JSON.parse(await readFile(join(directory, id + '.json'), 'utf8')); }
  catch { throw new PublicationError(404, k('발행 기록이 없습니다.')); }
  if (record.owner !== owner || record.serverId !== serverId) throw new PublicationError(404, k('발행 기록이 없습니다.'));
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

/** A client intent id survives a lost create response. Never overwrite an
 * existing owner/target/config, including when a record cannot be decoded. */
export async function createPublication(directory: string, record: PublicationRecord) {
  if (!validId(record.id)) throw new PublicationError(404, k('발행 기록이 없습니다.'));
  const existing = async () => {
    let text: string;
    try { text = await readFile(join(directory, record.id + '.json'), 'utf8'); }
    catch (error) { if ((error as NodeJS.ErrnoException).code === 'ENOENT') return null; throw error; }
    let previous: PublicationRecord;
    try { previous = JSON.parse(text); } catch { throw new PublicationError(409, k('발행 기록을 확인할 수 없습니다. 기존 파일을 보존했습니다.')); }
    if (previous.owner !== record.owner || previous.serverId !== record.serverId) throw new PublicationError(404, k('발행 기록이 없습니다.'));
    if (previous.target !== record.target || JSON.stringify(previous.config) !== JSON.stringify(record.config)) throw new PublicationError(409, k('발행 의도의 연결 또는 입력이 바뀌었습니다. 기존 기록을 확인하세요.'));
    return previous;
  };
  // Ownership is checked before recovering a previous process's lease.
  const found = await existing();
  if (found) return { record: found, created: false };
  return withPublicationLock(directory, record.id, async () => {
    const previous = await existing();
    if (previous) return { record: previous, created: false };
    await savePublication(directory, record);
    return { record, created: true };
  });
}
/** Local OS socket serializes acquisition/recovery; only a provably dead same-host PID is reclaimed. */
export async function withPublicationLock<T>(directory: string, id: string, run: (recovered: boolean) => Promise<T>): Promise<T> {
  if (!validId(id)) throw new PublicationError(404, k('발행 기록이 없습니다.'));
  await mkdir(directory, { recursive: true, mode: 0o700 });
  const path = join(await realpath(directory), id + '.lock');
  const gate = createServer(socket => socket.destroy());
  const digest = createHash('sha256').update(path.toLowerCase()).digest();
  // A named socket: a port of the range outgoing connections use is taken at random. macOS has no such names, so a port below that range.
  const address = process.platform === 'win32' ? { path: `\\\\.\\pipe\\tastegeo-${digest.toString('hex')}` }
    : process.platform === 'linux' ? { path: `\0tastegeo-${digest.toString('hex')}` }
      : { port: 20000 + digest.readUInt16BE(0) % 20000, host: '127.0.0.1' };
  await new Promise<void>((ok, fail) => { gate.once('error', () => fail(new PublicationError(409, k('다른 실행이 진행 중이거나 로컬 잠금을 사용할 수 없습니다.')))); gate.listen({ ...address, exclusive: true }, ok); });
  let acquired = false, recovered = false;
  const nonce = randomUUID();
  try {
    let previous: string | undefined;
    try { previous = await readFile(path, 'utf8'); } catch (error) { if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error; }
    if (previous) {
      let lease;
      try { lease = JSON.parse(previous); } catch { throw new PublicationError(409, k('확인할 수 없는 잠금입니다. 운영자가 확인해야 합니다.')); }
      if (lease.host !== hostname() || !Number.isSafeInteger(lease.pid) || lease.pid <= 0 || typeof lease.nonce !== 'string') throw new PublicationError(409, k('다른 장비 또는 이전 형식의 잠금은 자동 복구하지 않습니다.'));
      let dead = false;
      try { process.kill(lease.pid, 0); } catch (error) { dead = (error as NodeJS.ErrnoException).code === 'ESRCH'; }
      if (!dead || await readFile(path, 'utf8') !== previous) throw new PublicationError(409, k('실행 중이거나 소유권을 확인할 수 없는 잠금입니다.'));
      await unlink(path); recovered = true;
    }
    await writeFile(path, JSON.stringify({ pid: process.pid, host: hostname(), nonce, at: new Date().toISOString() }), { flag: 'wx', mode: 0o600 }); acquired = true;
    return await run(recovered);
  } finally {
    try { if (acquired) { const lease = JSON.parse(await readFile(path, 'utf8')); if (lease.nonce === nonce) await unlink(path); } }
    finally { await new Promise<void>((ok, fail) => gate.close(error => error ? fail(error) : ok())); }
  }
}
