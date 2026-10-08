import 'server-only';
import { getAdminSession } from '@/lib/auth/session';
import { activeConnection } from '@/lib/servers/active';
import type { ServerConnection } from '@/lib/servers/connections';
import type { ResourceId } from '@/lib/tastegeo/resources';
import { readerFor } from './connection-rest';
import { exportBundle } from './export';
import type { PlanCategory } from './import';
import { emptyBundle, type BundleRoot, type CatalogBundle, type ServerKindName } from './model';
import { captureBefore, createdItems, type SnapshotRecord } from './snapshot';
import { newSnapshotId, saveSnapshot } from './snapshot-store';
import type { ServiceId } from './extras';

// 직접 고친 것의 스냅샷 — 카탈로그 화면(만들기 · 고치기 · 지우기)과 서비스 설정이 적용 직전 상태를 남겨,
// 가져오기 기록(components/catalog-snapshots.tsx)에서 같은 방법으로 되돌린다.
//   고치기  그 항목의 이전 상태만(captureBefore)
//   지우기  그 항목부터 아래 전부(exportBundle) — 되돌리면 저장소 · 리소스 · 레이어를 다시 만든다
//   만들기  만든 항목(되돌리면 지운다)
// 스냅샷을 남기지 못해도 고치기는 그대로 한다. 네임스페이스 · 전역 레이어 그룹은 남기지 않는다.

export type EditKind = 'create' | 'update' | 'delete';
type Scope = { workspace?: string; store?: string };

const CATEGORY: Partial<Record<ResourceId, PlanCategory>> = {
  workspaces: 'workspace', datastores: 'datastore', 'feature-types': 'featuretype', 'coverage-stores': 'coveragestore',
  coverages: 'coverage', layers: 'layer', styles: 'style', 'global-styles': 'style', 'layer-groups': 'layergroup',
};

function rootOf(resource: ResourceId, scope: Scope, name: string): BundleRoot | null {
  const workspace = scope.workspace ?? '';
  const store = scope.store ?? '';
  switch (resource) {
    case 'workspaces': return { kind: 'workspace', workspace: name };
    case 'datastores': return workspace ? { kind: 'datastore', workspace, store: name } : null;
    case 'coverage-stores': return workspace ? { kind: 'coveragestore', workspace, store: name } : null;
    case 'feature-types': return workspace && store ? { kind: 'featuretype', workspace, store, name } : null;
    case 'coverages': return workspace && store ? { kind: 'coverage', workspace, store, name } : null;
    case 'layers': return workspace ? { kind: 'layer', workspace, name } : null;
    case 'layer-groups': return workspace ? { kind: 'layergroup', workspace, name } : null;
    case 'styles': return workspace ? { kind: 'style', workspace, name } : null;
    case 'global-styles': return { kind: 'style', workspace: null, name };
    default: return null;
  }
}

const keyOf = (resource: ResourceId, scope: Scope, name: string) => (resource === 'workspaces' || resource === 'global-styles' ? name : `${scope.workspace}:${name}`);

/** 고치기 · 지우기 전에 부른다 — 남길 이전 상태(못 남기면 null). */
export async function captureEdit(kind: EditKind, resource: ResourceId, scope: Scope, name: string): Promise<{ connection: ServerConnection; before: CatalogBundle } | null> {
  const category = CATEGORY[resource];
  const root = rootOf(resource, scope, name);
  const connection = await activeConnection().catch(() => null);
  if (!category || !root || !connection) return null;
  const source = { name: connection.name, kind: (connection.kind === 'geoserver' ? 'geoserver' : 'tastegeo') as ServerKindName };
  const reader = readerFor(connection);
  try {
    if (kind === 'create') return { connection, before: emptyBundle(source, root) };
    if (kind === 'delete') return { connection, before: await exportBundle(reader, source, root) };
    // 고치기 — 피처 타입 · 커버리지는 저장소를 알아야 읽으므로 그 자리를 하나 넣어 둔다.
    const stub = emptyBundle(source, root);
    if (category === 'featuretype') stub.featureTypes.push({ workspace: scope.workspace!, store: scope.store!, name, nativeName: null, srs: null, title: null, abstract: null, keywords: [] });
    if (category === 'coverage') stub.coverages.push({ workspace: scope.workspace!, store: scope.store!, name, nativeName: null, srs: null, title: null });
    return { connection, before: await captureBefore(stub, [{ category, key: keyOf(resource, scope, name), action: 'update' }], reader, source) };
  } catch { return null; }
}

/** 고치기 · 지우기 · 만들기가 성공한 뒤 부른다 — 스냅샷을 남긴다(실패는 조용히 넘긴다). */
export async function recordEdit(kind: EditKind, resource: ResourceId, scope: Scope, name: string, captured: Awaited<ReturnType<typeof captureEdit>>): Promise<void> {
  const category = CATEGORY[resource];
  if (!captured || !category) return;
  const { connection, before } = captured;
  const key = keyOf(resource, scope, name);
  let created: SnapshotRecord['created'] = [];
  if (kind === 'create') {
    // 만든 것의 지울 경로 — 가져오기와 같은 규칙(createdItems).
    const bundle: CatalogBundle = { ...before };
    if (category === 'featuretype') bundle.featureTypes = [{ workspace: scope.workspace!, store: scope.store!, name, nativeName: null, srs: null, title: null, abstract: null, keywords: [] }];
    if (category === 'coverage') bundle.coverages = [{ workspace: scope.workspace!, store: scope.store!, name, nativeName: null, srs: null, title: null }];
    created = createdItems(bundle, [{ category, key, action: 'create', ok: true }], before.source.kind);
  }
  const record: SnapshotRecord = {
    id: newSnapshotId(), createdAt: new Date().toISOString(), user: (await getAdminSession().catch(() => null))?.username ?? null,
    server: { id: connection.id, name: connection.name, kind: before.source.kind },
    label: key, edit: { kind, category, key },
    created, before: kind === 'create' ? { ...before, workspaces: [] } : before,
    summary: { ok: 1, failed: 0 }, undoneAt: null,
  };
  await saveSnapshot(record).catch(() => false);
}

/** 서비스 설정을 고치기 전 · 뒤 — 이전 설정을 남긴다. */
export async function captureServiceEdit(service: ServiceId): Promise<{ connection: ServerConnection; before: CatalogBundle } | null> {
  const connection = await activeConnection().catch(() => null);
  if (!connection) return null;
  const source = { name: connection.name, kind: (connection.kind === 'geoserver' ? 'geoserver' : 'tastegeo') as ServerKindName };
  try {
    const before = await captureBefore(emptyBundle(source, { kind: 'server' }), [{ category: 'service', key: service.toUpperCase(), action: 'update' }], readerFor(connection), source);
    return before.services.length ? { connection, before } : null;
  } catch { return null; }
}

export async function recordServiceEdit(service: ServiceId, captured: Awaited<ReturnType<typeof captureServiceEdit>>): Promise<void> {
  if (!captured) return;
  const record: SnapshotRecord = {
    id: newSnapshotId(), createdAt: new Date().toISOString(), user: (await getAdminSession().catch(() => null))?.username ?? null,
    server: { id: captured.connection.id, name: captured.connection.name, kind: captured.before.source.kind },
    label: service.toUpperCase(), edit: { kind: 'update', category: 'service', key: service.toUpperCase() },
    created: [], before: captured.before, summary: { ok: 1, failed: 0 }, undoneAt: null,
  };
  await saveSnapshot(record).catch(() => false);
}
