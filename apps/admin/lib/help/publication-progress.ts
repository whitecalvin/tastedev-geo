import { editStorageKey } from '../edit-storage';
import type { PublicationConfig } from './publication';

export type PublicationProgress = {
  owner: string; serverId: string; config: PublicationConfig;
  createKey: string | null; recordId: string | null; targetRevision: string | null;
};
const uuid = (value: unknown) => value === null || typeof value === 'string' && /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(value);
export const publicationProgressKey = (owner: string, serverId: string) => editStorageKey(owner, `${serverId}|publication`, 'publication.wizard.v1');
export function publicationProgress(value: unknown, owner: string, serverId: string): PublicationProgress | null {
  const input = value as PublicationProgress;
  if (!input || input.owner !== owner || input.serverId !== serverId || !uuid(input.recordId) || !uuid(input.createKey)
    || (input.targetRevision !== null && !/^[0-9a-f]{64}$/.test(input.targetRevision))) return null;
  const c = input.config;
  if (!c || !['point', 'line', 'polygon'].includes(c.geometry)) return null;
  const config = { geometry: c.geometry } as PublicationConfig;
  for (const field of ['workspace', 'store', 'layer', 'schema', 'table'] as const) {
    if (typeof c[field] !== 'string' || !/^[A-Za-z0-9_]{0,63}$/.test(c[field])) return null;
    config[field] = c[field];
  }
  // Whitelist public names/pointers only; never persist a transport, password,
  // connection string, server record, or ephemeral confirmation checkbox.
  return { owner, serverId, config, recordId: input.recordId, createKey: input.createKey, targetRevision: input.targetRevision };
}
