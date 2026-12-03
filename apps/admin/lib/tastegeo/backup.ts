// 백업 · 복원 — 한 파일에 서버 카탈로그(TASTEGEO 의 /admin/state 문서)와 관리 콘솔의 연결 목록을 담는다(components/backup.tsx).
// 비밀 값은 담지 않는다: 카탈로그의 비밀은 환경 변수 이름뿐이고, 연결의 비밀번호 · 토큰은 빼고 「다시 넣을 것」으로 남긴다.
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

import type { ServerConnectionView } from '@/lib/servers/kinds';
import { k } from '@/lib/i18n/format';

export const BACKUP_KIND = 'tastegeo-admin-backup';
export const BACKUP_VERSION = 1;

export type BackupConnection = Pick<ServerConnectionView, 'name' | 'kind' | 'baseUrl' | 'authMode' | 'username' | 'timeoutMs'> & { hadSecret: boolean };

export type BackupBundle = {
  kind: typeof BACKUP_KIND;
  version: number;
  createdAt: string;
  /** 카탈로그를 받은 연결. */
  source: { name: string; kind: string; baseUrl: string } | null;
  /** TASTEGEO 의 상태 문서(schema_version · catalog · wms · wfs · wmts · wcs). */
  state: Record<string, unknown> | null;
  /** 요청 제한 규칙(controlflow.properties 본문). 이 항목이 없는 백업과 이 기능이 없는 서버는 null. */
  controlFlow: string | null;
  connections: BackupConnection[];
};

export type StateSummary = { workspaces: number; stores: number; resources: number; styles: number; layers: number; layerGroups: number };

export function makeBundle(input: {
  state: Record<string, unknown> | null;
  controlFlow?: string | null;
  source: BackupBundle['source'];
  connections: ServerConnectionView[] | null;
  now?: Date;
}): BackupBundle {
  return {
    kind: BACKUP_KIND,
    version: BACKUP_VERSION,
    createdAt: (input.now ?? new Date()).toISOString(),
    source: input.source,
    state: input.state,
    controlFlow: input.controlFlow ?? null,
    connections: (input.connections ?? []).filter((one) => !one.builtin).map((one) => ({
      name: one.name, kind: one.kind, baseUrl: one.baseUrl, authMode: one.authMode, username: one.username, timeoutMs: one.timeoutMs, hadSecret: one.hasSecret,
    })),
  };
}

export function backupFileName(bundle: BackupBundle): string {
  const stamp = bundle.createdAt.slice(0, 19).replace(/[-:T]/g, '');
  const name = (bundle.source?.name ?? 'connections').replace(/[^\w.-]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40) || 'server';
  return `tastegeo-backup-${name}-${stamp}.json`;
}

const isRecord = (value: unknown): value is Record<string, unknown> => Boolean(value) && typeof value === 'object' && !Array.isArray(value);

/** 올린 파일을 검사한다. 관리 콘솔 백업과, 서버에서 바로 받은 상태 문서(tastegeo-state.json)를 모두 받는다. */
export function parseBundle(text: string): { bundle: BackupBundle } | { error: string } {
  let value: unknown;
  try { value = JSON.parse(text); } catch { return { error: k('JSON 파일이 아닙니다.') }; }
  if (isRecord(value) && 'schema_version' in value && isRecord(value.catalog)) {
    return { bundle: { kind: BACKUP_KIND, version: BACKUP_VERSION, createdAt: '', source: null, state: value, controlFlow: null, connections: [] } };
  }
  if (!isRecord(value) || value.kind !== BACKUP_KIND) return { error: k('TASTEGEO 관리 콘솔 백업 파일이 아닙니다.') };
  if (typeof value.version !== 'number' || value.version > BACKUP_VERSION) return { error: k('이 관리 콘솔보다 새 판의 백업입니다.') };
  const state = isRecord(value.state) && isRecord(value.state.catalog) ? value.state : null;
  const connections = Array.isArray(value.connections) ? value.connections.filter((one): one is BackupConnection =>
    isRecord(one) && typeof one.name === 'string' && (one.kind === 'tastegeo' || one.kind === 'geoserver') && typeof one.baseUrl === 'string') : [];
  return {
    bundle: {
      kind: BACKUP_KIND, version: value.version, createdAt: typeof value.createdAt === 'string' ? value.createdAt : '',
      source: isRecord(value.source) ? value.source as BackupBundle['source'] : null, state,
      controlFlow: state && typeof value.controlFlow === 'string' ? value.controlFlow : null, connections,
    },
  };
}

export function summarizeState(state: Record<string, unknown> | null): StateSummary | null {
  const catalog = state && isRecord(state.catalog) ? state.catalog : null;
  if (!catalog) return null;
  const count = (key: string) => (isRecord(catalog[key]) ? Object.keys(catalog[key] as object).length : 0);
  return {
    workspaces: count('workspaces'), stores: count('stores'), resources: count('resources'),
    styles: count('styles'), layers: count('layers'), layerGroups: count('layer_groups'),
  };
}

/** 이미 같은 이름이 있는 연결은 건너뛴다(덮어쓰지 않는다). */
export function connectionsToRestore(backup: BackupConnection[], existing: Pick<ServerConnectionView, 'name'>[]): { add: BackupConnection[]; skip: BackupConnection[] } {
  const names = new Set(existing.map((one) => one.name.trim().toLowerCase()));
  const add: BackupConnection[] = []; const skip: BackupConnection[] = [];
  for (const one of backup) (names.has(one.name.trim().toLowerCase()) ? skip : add).push(one);
  return { add, skip };
}

export const SUMMARY_LABELS: Array<[keyof StateSummary, string]> = [
  ['workspaces', k('워크스페이스')], ['stores', k('저장소')], ['resources', k('원본')], ['styles', k('스타일')], ['layers', k('레이어')], ['layerGroups', k('레이어 그룹')],
];
