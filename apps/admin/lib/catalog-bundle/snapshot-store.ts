import { randomBytes } from 'node:crypto';
import { mkdir, readdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { dirname, isAbsolute, join } from 'node:path';
import { bundleSize } from './model';
import type { SnapshotRecord, SnapshotSummary } from './snapshot';

// 가져오기 스냅샷 보관 — 자격 증명 파일 옆 import-snapshots/ 에 하나씩 JSON 으로(TASTEGEO_ADMIN_SNAPSHOTS_DIR 로 바꿈).
// 새것부터 KEEP 개만 남긴다. 둘 곳이 없으면(자격 증명 파일 없음) 스냅샷 없이 가져온다.

const KEEP = 50;
const ID = /^[0-9]{13}-[0-9a-f]{8}$/;

export function snapshotsDir(environment: Record<string, string | undefined> = process.env): string | null {
  const explicit = environment.TASTEGEO_ADMIN_SNAPSHOTS_DIR?.trim();
  if (explicit) return isAbsolute(explicit) ? explicit : null;
  const credentials = environment.TASTEGEO_ADMIN_CREDENTIALS_FILE?.trim();
  return credentials ? join(dirname(credentials), 'import-snapshots') : null;
}

export const newSnapshotId = (now = Date.now()) => `${String(now).padStart(13, '0')}-${randomBytes(4).toString('hex')}`;
export const validSnapshotId = (id: string) => ID.test(id);

async function writeAtomic(path: string, text: string) {
  const temporary = `${path}.${randomBytes(4).toString('hex')}.tmp`;
  await writeFile(temporary, text, { mode: 0o600 });
  await rename(temporary, path);
}

export async function saveSnapshot(record: SnapshotRecord, directory = snapshotsDir()): Promise<boolean> {
  if (!directory || !validSnapshotId(record.id)) return false;
  await mkdir(directory, { recursive: true, mode: 0o700 });
  await writeAtomic(join(directory, `${record.id}.json`), JSON.stringify(record));
  const ids = (await readdir(directory)).filter((name) => name.endsWith('.json')).map((name) => name.slice(0, -5)).filter(validSnapshotId).sort();
  for (const old of ids.slice(0, Math.max(0, ids.length - KEEP))) await rm(join(directory, `${old}.json`), { force: true });
  return true;
}

export async function readSnapshot(id: string, directory = snapshotsDir()): Promise<SnapshotRecord | null> {
  if (!directory || !validSnapshotId(id)) return null;
  try { return JSON.parse(await readFile(join(directory, `${id}.json`), 'utf8')) as SnapshotRecord; } catch { return null; }
}

/** 새것부터 — 한 연결의 것만(serverId), 묶음 본문은 빼고. */
export async function listSnapshots(serverId: string | null, directory = snapshotsDir()): Promise<SnapshotSummary[]> {
  if (!directory) return [];
  let names: string[];
  try { names = await readdir(directory); } catch { return []; }
  const ids = names.filter((name) => name.endsWith('.json')).map((name) => name.slice(0, -5)).filter(validSnapshotId).sort().reverse();
  const out: SnapshotSummary[] = [];
  for (const id of ids) {
    const record = await readSnapshot(id, directory);
    if (!record || (serverId && record.server.id !== serverId)) continue;
    const { before, ...rest } = record;
    out.push({ ...rest, changed: bundleSize(before) });
  }
  return out;
}

export async function markUndone(id: string, at: string, directory = snapshotsDir()): Promise<void> {
  const record = await readSnapshot(id, directory);
  if (!record || !directory) return;
  await writeAtomic(join(directory, `${id}.json`), JSON.stringify({ ...record, undoneAt: at }));
}
