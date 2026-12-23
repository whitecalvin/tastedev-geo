import { editStorageKey } from '../edit-storage';
import type { PublicationConfig, PublicationRecord } from './publication';
import { k } from '@/lib/i18n/format';

export type PublicationProgress = {
  owner: string; serverId: string; config: PublicationConfig;
  createKey: string | null; recordId: string | null; targetRevision: string | null;
};
const uuid = (value: unknown) => value === null || typeof value === 'string' && /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(value);
export const publicationProgressKey = (owner: string, serverId: string) => editStorageKey(owner, `${serverId}|publication`, 'publication.wizard.v1');
/** Rebuild only public inputs and the original key from an authenticated server
 * record; a fresh browser must never substitute its default form values. */
export function publicationServerProgress(owner: string, serverId: string, record: Pick<PublicationRecord, 'id' | 'config'>, targetRevision: string): PublicationProgress {
  const progress = publicationProgress({ owner, serverId, config: record.config, recordId: record.id, createKey: record.id, targetRevision }, owner, serverId);
  if (!progress) throw Error(k('서버 발행 기록의 입력과 작업 키를 확인할 수 없습니다.'));
  return progress;
}
export function publicationProgress(value: unknown, owner: string, serverId: string): PublicationProgress | null {
  const input = value as PublicationProgress;
  if (!input || input.owner !== owner || input.serverId !== serverId || !uuid(input.recordId) || !uuid(input.createKey)
    || (input.targetRevision !== null && !/^[0-9a-f]{64}$/.test(input.targetRevision))) return null;
  const c = input.config;
  if (!c || !['point', 'line', 'polygon'].includes(c.geometry)) return null;
  const config = { geometry: c.geometry } as PublicationConfig;
  for (const field of ['workspace', 'store', 'layer', 'schema', 'table'] as const) {
    if (typeof c[field] !== 'string' || !/^[\p{L}\p{N}_]{0,63}$/u.test(c[field])) return null;
    config[field] = c[field];
  }
  // Whitelist public names/pointers only; never persist a transport, password,
  // connection string, server record, or ephemeral confirmation checkbox.
  return { owner, serverId, config, recordId: input.recordId, createKey: input.createKey, targetRevision: input.targetRevision };
}

export const publicationHistoryKey = (owner: string, serverId: string) => editStorageKey(owner, `${serverId}|publication`, 'publication.history.v1');
type ProgressStorage = Pick<Storage, 'getItem' | 'setItem'>;
export function readPublicationHistory(storage: ProgressStorage, owner: string, serverId: string): PublicationProgress[] {
  const raw = storage.getItem(publicationHistoryKey(owner, serverId));
  if (!raw) return [];
  const rows: unknown = JSON.parse(raw);
  if (!Array.isArray(rows) || rows.length > 100) throw Error(k('이전 진행 기록을 확인할 수 없습니다. 원본을 보존했습니다.'));
  return rows.map(value => publicationProgress(value, owner, serverId)).filter((value): value is PublicationProgress => value !== null);
}
export function archivePublicationProgress(storage: ProgressStorage, input: PublicationProgress): PublicationProgress[] {
  const safe = publicationProgress(input, input.owner, input.serverId);
  if (!safe) throw Error(k('보관할 진행 상태를 확인할 수 없습니다.'));
  const key = publicationHistoryKey(input.owner, input.serverId), raw = storage.getItem(key);
  const rows = raw ? JSON.parse(raw) as unknown : [];
  if (!Array.isArray(rows) || rows.length > 100 || rows.some(value => !publicationProgress(value, input.owner, input.serverId))) throw Error(k('이전 진행 기록을 확인할 수 없습니다. 원본을 보존했습니다.'));
  const kept = rows.map(value => publicationProgress(value, input.owner, input.serverId)!);
  const identity = (value: PublicationProgress) => value.recordId ?? value.createKey ?? JSON.stringify([value.targetRevision, value.config]);
  if (!kept.some(value => identity(value) === identity(safe))) {
    if (kept.length === 100) throw Error(k('보관된 진행 기록이 100개입니다. 기록을 별도로 보존한 뒤 정리하세요. 새 작업을 시작하지 않았습니다.'));
    kept.push(safe);
  }
  storage.setItem(key, JSON.stringify(kept));
  return kept;
}
