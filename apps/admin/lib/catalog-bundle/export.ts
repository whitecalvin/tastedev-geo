import { namesOf } from '@/lib/tastegeo/migration';
import { kf } from '@/lib/i18n/format';
import {
  MAX_BUNDLE_ITEMS, bundleSize, coverageFromRest, coverageStoreFromRest, dataStoreFromRest, emptyBundle, featureTypeFromRest,
  layerFromRest, layerGroupFromRest, localName, type BundleRoot, type CatalogBundle,
} from './model';

// 내보내기 — 한 연결(GeoServer · TASTEGEO)의 REST 를 읽어(읽기만) 고른 노드부터 중립 묶음을 만든다(model.ts).
// 레이어 · 그룹 · 리소스를 내보내면 그 저장소와 쓰는 스타일까지 담아, 다른 곳에 붙여넣어도 혼자 서게 한다.
// 읽기는 reader 로 받는다(서버에서는 tasteGeoRequest, 시험에서는 가짜). 실패한 읽기는 warnings 에 남기고 계속한다.

export type RestReader = { json(path: string): Promise<unknown>; text(path: string): Promise<string> };

const enc = encodeURIComponent;
const CONCURRENCY = 6;

async function pool<T>(items: T[], work: (item: T) => Promise<void>): Promise<void> {
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(CONCURRENCY, items.length) }, async () => {
    while (next < items.length) await work(items[next++]);
  }));
}

export async function exportBundle(reader: RestReader, source: CatalogBundle['source'], root: BundleRoot): Promise<CatalogBundle> {
  const bundle = emptyBundle(source, root);
  const seen = new Set<string>();
  const once = (key: string) => { if (seen.has(key)) return false; seen.add(key); return true; };
  const full = () => bundleSize(bundle) >= MAX_BUNDLE_ITEMS;
  const safe = async <T>(label: string, run: () => Promise<T>): Promise<T | null> => {
    try { return await run(); } catch (error) {
      const message = error && typeof error === 'object' && 'message' in error ? String((error as { message: unknown }).message).replace(/<[^>]+>/g, ' ').slice(0, 160) : '';
      bundle.warnings.push(`${label}${message ? `: ${message}` : ''}`);
      return null;
    }
  };
  const names = async (path: string, outer: string, innerKey: string, label: string) => namesOf(await safe(label, () => reader.json(path)), outer, innerKey);

  const addWorkspace = async (workspace: string) => {
    if (!once(`ws|${workspace}`)) return;
    const namespace = await safe(kf('{0} 네임스페이스', workspace), () => reader.json(`/rest/namespaces/${enc(workspace)}.json`));
    const uri = (namespace as { namespace?: { uri?: unknown } } | null)?.namespace?.uri;
    bundle.workspaces.push({ name: workspace, uri: typeof uri === 'string' && uri ? uri : null });
  };
  const addStyle = async (workspace: string | null, name: string) => {
    if (full() || !once(`style|${workspace ?? ''}|${name}`)) return;
    const path = workspace ? `/rest/workspaces/${enc(workspace)}/styles/${enc(name)}.sld` : `/rest/styles/${enc(name)}.sld`;
    const sld = await safe(kf('스타일 {0}', workspace ? `${workspace}:${name}` : name), () => reader.text(path));
    if (sld?.trim()) bundle.styles.push({ workspace, name, sld });
  };
  /** 레이어 · 그룹이 쓰는 스타일 이름(ws:이름이면 그 워크스페이스, 아니면 전역 — 없으면 그 워크스페이스에서도 찾는다). */
  const addStyleRef = async (workspace: string, reference: string | null) => {
    if (!reference) return;
    if (reference.includes(':')) await addStyle(reference.slice(0, reference.indexOf(':')), localName(reference));
    else {
      const local = await names(`/rest/workspaces/${enc(workspace)}/styles.json`, 'styles', 'style', kf('{0} 스타일 목록', workspace));
      await addStyle(local.includes(reference) ? workspace : null, reference);
    }
  };
  const addLayer = async (workspace: string, name: string) => {
    if (full() || !once(`layer|${workspace}|${name}`)) return;
    const document = await safe(kf('레이어 {0}', `${workspace}:${name}`), () => reader.json(`/rest/workspaces/${enc(workspace)}/layers/${enc(name)}.json`));
    const layer = layerFromRest(workspace, document);
    if (!layer) return;
    bundle.layers.push(layer);
    await addStyleRef(workspace, layer.defaultStyle);
    for (const style of layer.styles) await addStyleRef(workspace, style);
  };
  const addFeatureType = async (workspace: string, store: string, name: string, withLayer: boolean) => {
    if (full() || !once(`ft|${workspace}|${store}|${name}`)) return;
    const document = await safe(kf('피처 타입 {0}', `${workspace}:${name}`), () => reader.json(`/rest/workspaces/${enc(workspace)}/datastores/${enc(store)}/featuretypes/${enc(name)}.json`));
    const item = featureTypeFromRest(workspace, store, document);
    if (item) bundle.featureTypes.push(item);
    if (item && withLayer) await addLayer(workspace, name);
  };
  const addCoverage = async (workspace: string, store: string, name: string, withLayer: boolean) => {
    if (full() || !once(`cov|${workspace}|${store}|${name}`)) return;
    const document = await safe(kf('커버리지 {0}', `${workspace}:${name}`), () => reader.json(`/rest/workspaces/${enc(workspace)}/coveragestores/${enc(store)}/coverages/${enc(name)}.json`));
    const item = coverageFromRest(workspace, store, document);
    if (item) bundle.coverages.push(item);
    if (item && withLayer) await addLayer(workspace, name);
  };
  const addDataStore = async (workspace: string, store: string, children: boolean) => {
    if (!once(`ds|${workspace}|${store}`)) { if (!children) return; } else {
      const document = await safe(kf('데이터 저장소 {0}', `${workspace}:${store}`), () => reader.json(`/rest/workspaces/${enc(workspace)}/datastores/${enc(store)}.json`));
      const item = dataStoreFromRest(workspace, document);
      if (item) bundle.dataStores.push(item);
    }
    if (!children) return;
    const types = await names(`/rest/workspaces/${enc(workspace)}/datastores/${enc(store)}/featuretypes.json`, 'featureTypes', 'featureType', kf('{0} 피처 타입 목록', store));
    await pool(types, (name) => addFeatureType(workspace, store, name, true));
  };
  const addCoverageStore = async (workspace: string, store: string, children: boolean) => {
    if (!once(`cs|${workspace}|${store}`)) { if (!children) return; } else {
      const document = await safe(kf('커버리지 저장소 {0}', `${workspace}:${store}`), () => reader.json(`/rest/workspaces/${enc(workspace)}/coveragestores/${enc(store)}.json`));
      const item = coverageStoreFromRest(workspace, document);
      if (item) bundle.coverageStores.push(item);
    }
    if (!children) return;
    const coverages = await names(`/rest/workspaces/${enc(workspace)}/coveragestores/${enc(store)}/coverages.json`, 'coverages', 'coverage', kf('{0} 커버리지 목록', store));
    await pool(coverages, (name) => addCoverage(workspace, store, name, true));
  };
  /** 레이어 하나와 그 리소스 · 저장소 — 리소스는 레이어 문서의 href 로, 없으면 워크스페이스의 저장소를 뒤져 찾는다. */
  const addLayerWithResource = async (workspace: string, name: string) => {
    const document = await safe(kf('레이어 {0}', `${workspace}:${name}`), () => reader.json(`/rest/workspaces/${enc(workspace)}/layers/${enc(name)}.json`));
    const href = String((document as { layer?: { resource?: { href?: unknown } } } | null)?.layer?.resource?.href ?? '');
    const match = /\/(datastores|coveragestores)\/([^/]+)\/(featuretypes|coverages)\/([^/.]+)/.exec(href);
    if (match) {
      const [, kind, store, , resource] = match.map(decodeURIComponent);
      if (kind === 'datastores') { await addDataStore(workspace, store, false); await addFeatureType(workspace, store, resource, true); }
      else { await addCoverageStore(workspace, store, false); await addCoverage(workspace, store, resource, true); }
      return;
    }
    for (const store of await names(`/rest/workspaces/${enc(workspace)}/datastores.json`, 'dataStores', 'dataStore', kf('{0} 데이터 저장소 목록', workspace))) {
      const types = await names(`/rest/workspaces/${enc(workspace)}/datastores/${enc(store)}/featuretypes.json`, 'featureTypes', 'featureType', kf('{0} 피처 타입 목록', store));
      if (types.includes(name)) { await addDataStore(workspace, store, false); await addFeatureType(workspace, store, name, true); return; }
    }
    for (const store of await names(`/rest/workspaces/${enc(workspace)}/coveragestores.json`, 'coverageStores', 'coverageStore', kf('{0} 커버리지 저장소 목록', workspace))) {
      const coverages = await names(`/rest/workspaces/${enc(workspace)}/coveragestores/${enc(store)}/coverages.json`, 'coverages', 'coverage', kf('{0} 커버리지 목록', store));
      if (coverages.includes(name)) { await addCoverageStore(workspace, store, false); await addCoverage(workspace, store, name, true); return; }
    }
    await addLayer(workspace, name);
  };
  const addLayerGroup = async (workspace: string | null, name: string, withMembers: boolean) => {
    if (full() || !once(`lg|${workspace ?? ''}|${name}`)) return;
    const path = workspace ? `/rest/workspaces/${enc(workspace)}/layergroups/${enc(name)}.json` : `/rest/layergroups/${enc(name)}.json`;
    const group = layerGroupFromRest(workspace, await safe(kf('레이어 그룹 {0}', name), () => reader.json(path)));
    if (!group) return;
    bundle.layerGroups.push(group);
    for (const member of group.members) {
      const memberWorkspace = member.layer.includes(':') ? member.layer.slice(0, member.layer.indexOf(':')) : workspace;
      if (!memberWorkspace) continue;
      if (withMembers) { await addWorkspace(memberWorkspace); await addLayerWithResource(memberWorkspace, localName(member.layer)); }
      await addStyleRef(memberWorkspace, member.style);
    }
  };
  const addWholeWorkspace = async (workspace: string) => {
    await addWorkspace(workspace);
    for (const style of await names(`/rest/workspaces/${enc(workspace)}/styles.json`, 'styles', 'style', kf('{0} 스타일 목록', workspace))) await addStyle(workspace, style);
    for (const store of await names(`/rest/workspaces/${enc(workspace)}/datastores.json`, 'dataStores', 'dataStore', kf('{0} 데이터 저장소 목록', workspace))) await addDataStore(workspace, store, true);
    for (const store of await names(`/rest/workspaces/${enc(workspace)}/coveragestores.json`, 'coverageStores', 'coverageStore', kf('{0} 커버리지 저장소 목록', workspace))) await addCoverageStore(workspace, store, true);
    // 저장소에 딸리지 않고 남은 레이어(다른 서비스 등)도 담는다.
    await pool(await names(`/rest/workspaces/${enc(workspace)}/layers.json`, 'layers', 'layer', kf('{0} 레이어 목록', workspace)), (name) => addLayer(workspace, localName(name)));
    for (const group of await names(`/rest/workspaces/${enc(workspace)}/layergroups.json`, 'layerGroups', 'layerGroup', kf('{0} 레이어 그룹 목록', workspace))) await addLayerGroup(workspace, group, false);
  };

  switch (root.kind) {
    case 'server': {
      for (const workspace of await names('/rest/workspaces.json', 'workspaces', 'workspace', kf('워크스페이스 목록'))) await addWholeWorkspace(workspace);
      for (const style of await names('/rest/styles.json', 'styles', 'style', kf('전역 스타일 목록'))) await addStyle(null, style);
      // 전역 레이어 그룹 — 옛 TASTEGEO 에는 없다(404 는 빈 목록).
      const globalGroups = namesOf(await reader.json('/rest/layergroups.json').catch(() => null), 'layerGroups', 'layerGroup');
      for (const group of globalGroups) await addLayerGroup(null, group, false);
      break;
    }
    case 'workspace': await addWholeWorkspace(root.workspace); break;
    case 'datastore': await addWorkspace(root.workspace); await addDataStore(root.workspace, root.store, true); break;
    case 'coveragestore': await addWorkspace(root.workspace); await addCoverageStore(root.workspace, root.store, true); break;
    case 'featuretype': await addWorkspace(root.workspace); await addDataStore(root.workspace, root.store, false); await addFeatureType(root.workspace, root.store, root.name, true); break;
    case 'coverage': await addWorkspace(root.workspace); await addCoverageStore(root.workspace, root.store, false); await addCoverage(root.workspace, root.store, root.name, true); break;
    case 'layer': await addWorkspace(root.workspace); await addLayerWithResource(root.workspace, root.name); break;
    case 'layergroup': await addWorkspace(root.workspace); await addLayerGroup(root.workspace, root.name, true); break;
    case 'style': if (root.workspace) await addWorkspace(root.workspace); await addStyle(root.workspace, root.name); break;
  }
  if (full()) bundle.warnings.push(kf('항목이 {0}개를 넘어 나머지는 담지 않았습니다.', MAX_BUNDLE_ITEMS));
  return bundle;
}
