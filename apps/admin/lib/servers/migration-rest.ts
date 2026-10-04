import 'server-only';
import type { ServerConnection } from './connections';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import {
  classifyCoverageStore, classifyDataStore, classifyLayerGroup, classifyStyle, classifyWmsStore, namesOf,
  type MigrationItem, type RestMigrationReport,
} from '@/lib/tastegeo/migration';
import { k, kf } from '@/lib/i18n/format';

// GeoServer 연결 점검의 서버 쪽 — REST 로 저장소 · 그룹 · 스타일 문서를 읽어(읽기만) 가른다(lib/tastegeo/migration.ts).
// 요청이 많아질 수 있어 동시에 6개까지, 스타일은 300개까지만 자세히 본다.

const CONCURRENCY = 6;
const MAX_STYLES = 300;
const MAX_STORES = 600;

async function json(connection: ServerConnection, path: string): Promise<unknown> {
  const response = await tasteGeoRequest(path, { headers: { accept: 'application/json' } }, undefined, connection);
  const text = await response.text();
  return text.trim() ? JSON.parse(text) : null;
}

async function pool<T, R>(items: T[], work: (item: T) => Promise<R>): Promise<R[]> {
  const results: R[] = new Array(items.length);
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(CONCURRENCY, items.length) }, async () => {
    while (next < items.length) {
      const index = next++;
      results[index] = await work(items[index]);
    }
  }));
  return results;
}

const enc = encodeURIComponent;

export async function restMigrationReport(connection: ServerConnection): Promise<RestMigrationReport> {
  const errors: string[] = [];
  const safe = async <T>(label: string, run: () => Promise<T>, fallback: T): Promise<T> => {
    try { return await run(); } catch (error) {
      errors.push(`${label}: ${error && typeof error === 'object' && 'message' in error ? String((error as { message: unknown }).message).replace(/<[^>]+>/g, ' ').slice(0, 160) : k('실패')}`);
      return fallback;
    }
  };
  const workspaces = namesOf(await safe(k('워크스페이스 목록'), () => json(connection, '/rest/workspaces.json'), null), 'workspaces', 'workspace');
  const layers = namesOf(await safe(k('레이어 목록'), () => json(connection, '/rest/layers.json'), null), 'layers', 'layer');

  type Ref = { kind: 'datastore' | 'coveragestore' | 'wmsstore' | 'layergroup' | 'style'; workspace: string | null; name: string };
  const refs: Ref[] = [];
  await pool(workspaces, async (workspace) => {
    const [stores, coverages, wms, groups, styles] = await Promise.all([
      safe(kf('{0} 데이터 저장소', workspace), () => json(connection, `/rest/workspaces/${enc(workspace)}/datastores.json`), null),
      safe(kf('{0} 커버리지 저장소', workspace), () => json(connection, `/rest/workspaces/${enc(workspace)}/coveragestores.json`), null),
      safe(kf('{0} WMS 저장소', workspace), () => json(connection, `/rest/workspaces/${enc(workspace)}/wmsstores.json`), null),
      safe(kf('{0} 레이어 그룹', workspace), () => json(connection, `/rest/workspaces/${enc(workspace)}/layergroups.json`), null),
      safe(kf('{0} 스타일', workspace), () => json(connection, `/rest/workspaces/${enc(workspace)}/styles.json`), null),
    ]);
    for (const name of namesOf(stores, 'dataStores', 'dataStore')) refs.push({ kind: 'datastore', workspace, name });
    for (const name of namesOf(coverages, 'coverageStores', 'coverageStore')) refs.push({ kind: 'coveragestore', workspace, name });
    for (const name of namesOf(wms, 'wmsStores', 'wmsStore')) refs.push({ kind: 'wmsstore', workspace, name });
    for (const name of namesOf(groups, 'layerGroups', 'layerGroup')) refs.push({ kind: 'layergroup', workspace, name });
    for (const name of namesOf(styles, 'styles', 'style')) refs.push({ kind: 'style', workspace, name });
  });
  for (const name of namesOf(await safe(k('전역 레이어 그룹'), () => json(connection, '/rest/layergroups.json'), null), 'layerGroups', 'layerGroup')) refs.push({ kind: 'layergroup', workspace: null, name });
  for (const name of namesOf(await safe(k('전역 스타일'), () => json(connection, '/rest/styles.json'), null), 'styles', 'style')) refs.push({ kind: 'style', workspace: null, name });

  const stores = refs.filter((ref) => ref.kind !== 'style').slice(0, MAX_STORES);
  const styles = refs.filter((ref) => ref.kind === 'style');
  const checkedStyles = styles.slice(0, MAX_STYLES);
  const base = (ref: Ref) => (ref.workspace ? `/rest/workspaces/${enc(ref.workspace)}` : '/rest');
  const label = (ref: Ref) => (ref.workspace ? `${ref.workspace}:${ref.name}` : ref.name);
  const items = await pool<Ref, MigrationItem | null>([...stores, ...checkedStyles], async (ref) => {
    switch (ref.kind) {
      case 'datastore': return classifyDataStore(label(ref), await safe(label(ref), () => json(connection, `${base(ref)}/datastores/${enc(ref.name)}.json`), null));
      case 'coveragestore': return classifyCoverageStore(label(ref), await safe(label(ref), () => json(connection, `${base(ref)}/coveragestores/${enc(ref.name)}.json`), null));
      case 'wmsstore': return classifyWmsStore(label(ref));
      case 'layergroup': return classifyLayerGroup(label(ref), await safe(label(ref), () => json(connection, `${base(ref)}/layergroups/${enc(ref.name)}.json`), null));
      case 'style': return classifyStyle(label(ref), await safe(label(ref), () => json(connection, `${base(ref)}/styles/${enc(ref.name)}.json`), null));
    }
  });
  return {
    server: { id: connection.id, name: connection.name },
    counts: { workspaces: workspaces.length, layers: layers.length },
    items: items.filter((item): item is MigrationItem => item !== null),
    unchecked: Math.max(0, styles.length - checkedStyles.length) + Math.max(0, refs.length - styles.length - stores.length),
    errors: errors.slice(0, 50),
  };
}
