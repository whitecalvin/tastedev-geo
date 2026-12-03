import { k, kf } from '@/lib/i18n/format';
import type { RestReader } from './export';
import { diffBundles, type DiffEntry } from './diff';
import {
  contactFromRest, dataRulesFromRest, gridSetFromGeoServerXml, gridSetFromTasteGeo, serviceFromRest, tileLayerFromGeoServerXml, tileLayerFromTasteGeo, type ServiceId,
} from './extras';
import { applyImport, planImport, type ApplyResult, type PlanCategory, type PlanItem, type RestTarget } from './import';
import {
  coverageFromRest, coverageStoreFromRest, dataStoreFromRest, emptyBundle, featureTypeFromRest, layerFromRest, layerGroupFromRest,
  type CatalogBundle, type ServerKindName,
} from './model';

// 가져오기 스냅샷 · 되돌리기 — 적용 직전에 바뀔 항목(update)의 지금 상태를 묶음으로 남기고(captureBefore),
// 새로 만든 항목(create)의 지울 경로를 적어 둔다(createdItems). 되돌리기는 만든 것을 거꾸로 지우고, 바꾼 것을
// 남긴 상태로 덮어쓴다(undoImport). 저장소 연결 정보는 비밀 값이 없어 되돌리지 못한다(건너뛰고 알린다).

export type CreatedItem = { category: PlanCategory; key: string; path: string };
export type SnapshotRecord = {
  id: string;
  createdAt: string;
  user: string | null;
  server: { id: string; name: string; kind: ServerKindName };
  label: string;
  created: CreatedItem[];
  before: CatalogBundle;
  summary: { ok: number; failed: number };
  undoneAt: string | null;
  /** 직접 고친 것(카탈로그 화면 · 서비스 설정)의 스냅샷 — 없으면 설정 가져오기. */
  edit?: { kind: 'create' | 'update' | 'delete'; category: PlanCategory; key: string };
};
export type SnapshotSummary = Omit<SnapshotRecord, 'before'> & { changed: number };
export type UndoResult = { category: PlanCategory; key: string; step: 'delete' | 'restore'; ok: boolean; status?: number; message?: string };
export type UndoTarget = RestTarget & { remove(path: string): Promise<{ ok: boolean; status: number; message: string }> };

const enc = encodeURIComponent;
const ws = (workspace: string) => `/rest/workspaces/${enc(workspace)}`;
const split = (key: string): [string | null, string] => { const at = key.indexOf(':'); return at < 0 ? [null, key] : [key.slice(0, at), key.slice(at + 1)]; };

/** 적용 전 — 바꿀(update) 항목의 지금 상태를 대상에서 읽어(읽기만) 묶음으로. 못 읽은 것은 warnings 에. */
export async function captureBefore(bundle: CatalogBundle, plan: PlanItem[], reader: RestReader, target: CatalogBundle['source']): Promise<CatalogBundle> {
  const before = emptyBundle(target, bundle.root);
  const safe = async <T>(label: string, run: () => Promise<T>): Promise<T | null> => {
    try { return await run(); } catch (error) {
      before.warnings.push(`${label}: ${error instanceof Error ? error.message.slice(0, 160) : String(error)}`);
      return null;
    }
  };
  let rules: unknown = undefined;
  for (const item of plan.filter((one) => one.action === 'update')) {
    const [workspace, name] = split(item.key);
    switch (item.category) {
      case 'style': {
        const path = workspace ? `${ws(workspace)}/styles/${enc(name)}.sld` : `/rest/styles/${enc(name)}.sld`;
        const sld = await safe(kf('스타일 {0}', item.key), () => reader.text(path));
        if (sld?.trim()) before.styles.push({ workspace, name, sld });
        break;
      }
      case 'datastore': {
        const store = dataStoreFromRest(workspace!, await safe(item.key, () => reader.json(`${ws(workspace!)}/datastores/${enc(name)}.json`)));
        if (store) before.dataStores.push(store);
        break;
      }
      case 'coveragestore': {
        const store = coverageStoreFromRest(workspace!, await safe(item.key, () => reader.json(`${ws(workspace!)}/coveragestores/${enc(name)}.json`)));
        if (store) before.coverageStores.push(store);
        break;
      }
      case 'featuretype': {
        const store = bundle.featureTypes.find((one) => one.workspace === workspace && one.name === name)?.store;
        if (!store) break;
        const type = featureTypeFromRest(workspace!, store, await safe(item.key, () => reader.json(`${ws(workspace!)}/datastores/${enc(store)}/featuretypes/${enc(name)}.json`)));
        if (type) before.featureTypes.push(type);
        break;
      }
      case 'coverage': {
        const store = bundle.coverages.find((one) => one.workspace === workspace && one.name === name)?.store;
        if (!store) break;
        const coverage = coverageFromRest(workspace!, store, await safe(item.key, () => reader.json(`${ws(workspace!)}/coveragestores/${enc(store)}/coverages/${enc(name)}.json`)));
        if (coverage) before.coverages.push(coverage);
        break;
      }
      case 'layer': {
        const layer = layerFromRest(workspace!, await safe(item.key, () => reader.json(`${ws(workspace!)}/layers/${enc(name)}.json`)));
        if (layer) before.layers.push(layer);
        break;
      }
      case 'layergroup': {
        const path = workspace ? `${ws(workspace)}/layergroups/${enc(name)}.json` : `/rest/layergroups/${enc(name)}.json`;
        const group = layerGroupFromRest(workspace, await safe(item.key, () => reader.json(path)));
        if (group) before.layerGroups.push(group);
        break;
      }
      case 'service': {
        const service = item.key.toLowerCase() as ServiceId;
        const one = serviceFromRest(service, await safe(item.key, () => reader.json(`/rest/services/${service}/settings.json`)));
        if (one) before.services.push(one);
        break;
      }
      case 'gridset': {
        if (target.kind === 'geoserver') {
          const xml = await safe(item.key, () => reader.text(`/gwc/rest/gridsets/${enc(item.key)}.xml`));
          const grid = xml ? gridSetFromGeoServerXml(xml) : null;
          if (grid && !('problem' in grid)) before.gridSets.push(grid);
        } else {
          const grid = gridSetFromTasteGeo(await safe(item.key, () => reader.json(`/gwc/rest/gridsets/${enc(item.key)}.json`)));
          if (grid) before.gridSets.push(grid);
        }
        break;
      }
      case 'tilelayer': {
        const path = `/gwc/rest/layers/${enc(workspace!)}:${enc(name)}`;
        // 기본값(만료 0 · 한도 0)이면 담지 않는 꼴이라, 되돌릴 때 0 으로 돌리도록 빈 정책을 남긴다.
        const policy = target.kind === 'geoserver'
          ? tileLayerFromGeoServerXml(item.key, (await safe(item.key, () => reader.text(`${path}.xml`))) ?? '')
          : tileLayerFromTasteGeo(item.key, await safe(item.key, () => reader.json(`${path}.json`)));
        before.tileLayers.push(policy ?? { layer: item.key, expireSeconds: 0, quotaBytes: target.kind === 'geoserver' ? null : 0 });
        break;
      }
      case 'datarule': {
        rules ??= await safe(kf('데이터 접근 규칙'), () => reader.json('/rest/security/acl/layers.json'));
        before.dataRules.push(...dataRulesFromRest(rules).filter((one) => one.rule === item.key));
        break;
      }
      case 'contact': {
        const contact = await safe(k('담당자 정보'), () => reader.json('/rest/settings/contact.json'));
        // 비어 있던 것도 남겨, 되돌리면 다시 비운다.
        if (contact) before.contact = contactFromRest(contact);
        break;
      }
      case 'workspace': break;
    }
  }
  return before;
}

/** 새로 만든(성공한 create) 항목과 지울 경로 — 리소스 · 저장소는 딸린 레이어까지(recurse). */
export function createdItems(bundle: CatalogBundle, results: ApplyResult[], target: ServerKindName = 'tastegeo'): CreatedItem[] {
  const items: CreatedItem[] = [];
  for (const result of results.filter((one) => one.ok && one.action === 'create')) {
    const [workspace, name] = split(result.key);
    let path: string | null = null;
    switch (result.category) {
      case 'workspace': path = `${ws(result.key)}.json`; break;
      case 'style': path = workspace ? `${ws(workspace)}/styles/${enc(name)}.json` : `/rest/styles/${enc(name)}.json`; break;
      case 'datastore': path = `${ws(workspace!)}/datastores/${enc(name)}.json?recurse=true`; break;
      case 'coveragestore': path = `${ws(workspace!)}/coveragestores/${enc(name)}.json?recurse=true`; break;
      case 'featuretype': {
        const store = bundle.featureTypes.find((one) => one.workspace === workspace && one.name === name)?.store;
        if (store) path = `${ws(workspace!)}/datastores/${enc(store)}/featuretypes/${enc(name)}.json?recurse=true`;
        break;
      }
      case 'coverage': {
        const store = bundle.coverages.find((one) => one.workspace === workspace && one.name === name)?.store;
        if (store) path = `${ws(workspace!)}/coveragestores/${enc(store)}/coverages/${enc(name)}.json?recurse=true`;
        break;
      }
      case 'layergroup': path = workspace ? `${ws(workspace)}/layergroups/${enc(name)}.json` : `/rest/layergroups/${enc(name)}.json`; break;
      case 'gridset': path = `/gwc/rest/gridsets/${enc(result.key)}.${target === 'geoserver' ? 'xml' : 'json'}`; break;
      case 'datarule': path = `/rest/security/acl/layers/${enc(result.key)}`; break;
      case 'layer': case 'service': case 'tilelayer': case 'contact': break;
    }
    if (path) items.push({ category: result.category, key: result.key, path });
  }
  return items;
}

/** 지우는 차례 — 그룹 → 리소스 → 저장소 → 스타일 → 워크스페이스(딸린 것부터). */
const DELETE_ORDER: PlanCategory[] = ['contact', 'datarule', 'tilelayer', 'service', 'layergroup', 'layer', 'coverage', 'featuretype', 'coveragestore', 'datastore', 'style', 'gridset', 'workspace'];

/** 되돌리기 — 만든 것을 지우고, 바꾼 것을 남긴 상태로 덮어쓴다. */
export async function undoImport(record: SnapshotRecord, rest: UndoTarget): Promise<UndoResult[]> {
  const results: UndoResult[] = [];
  const created = [...record.created].sort((a, b) => DELETE_ORDER.indexOf(a.category) - DELETE_ORDER.indexOf(b.category));
  for (const item of created) {
    try {
      const response = await rest.remove(item.path);
      // 이미 없으면(404) — 저장소를 지우며 딸려 지워진 것 — 된 것으로 본다.
      results.push({ category: item.category, key: item.key, step: 'delete', ok: response.ok || response.status === 404, status: response.status, message: response.ok || response.status === 404 ? undefined : response.message });
    } catch (error) {
      results.push({ category: item.category, key: item.key, step: 'delete', ok: false, message: error instanceof Error ? error.message : String(error) });
    }
  }
  const options = { conflict: 'overwrite' as const, stores: {} };
  const plan = await planImport(record.before, record.server.kind, options, rest);
  for (const item of plan.filter((one) => one.action === 'skip' || one.action === 'blocked')) {
    results.push({ category: item.category, key: item.key, step: 'restore', ok: false, message: item.category === 'datastore' ? k('저장소 연결 정보는 비밀 값이 없어 되돌리지 못합니다.') : item.reason });
  }
  for (const one of await applyImport(record.before, record.server.kind, options, plan, rest)) {
    results.push({ category: one.category, key: one.key, step: 'restore', ok: one.ok, status: one.status, message: one.ok ? undefined : one.message });
  }
  return results;
}

export type SnapshotChanges = { diff: DiffEntry[]; created: Array<CreatedItem & { exists: boolean }>; warnings: string[] };

/** 스냅샷 뒤로 달라진 것 — 바꾼 항목은 가져오기 전 상태와 지금을, 만든 항목은 아직 있는지(읽기만). */
export async function snapshotChanges(record: SnapshotRecord, reader: RestReader, rest: Pick<RestTarget, 'exists'>): Promise<SnapshotChanges> {
  const before = record.before;
  const key = (workspace: string | null, name: string) => (workspace ? `${workspace}:${name}` : name);
  const plan: PlanItem[] = [
    ...before.styles.map((one) => ({ category: 'style' as const, key: key(one.workspace, one.name) })),
    ...before.dataStores.map((one) => ({ category: 'datastore' as const, key: key(one.workspace, one.name) })),
    ...before.coverageStores.map((one) => ({ category: 'coveragestore' as const, key: key(one.workspace, one.name) })),
    ...before.featureTypes.map((one) => ({ category: 'featuretype' as const, key: key(one.workspace, one.name) })),
    ...before.coverages.map((one) => ({ category: 'coverage' as const, key: key(one.workspace, one.name) })),
    ...before.layers.map((one) => ({ category: 'layer' as const, key: key(one.workspace, one.name) })),
    ...before.layerGroups.map((one) => ({ category: 'layergroup' as const, key: key(one.workspace, one.name) })),
    ...before.services.map((one) => ({ category: 'service' as const, key: one.service.toUpperCase() })),
    ...before.gridSets.map((one) => ({ category: 'gridset' as const, key: one.name })),
    ...before.tileLayers.map((one) => ({ category: 'tilelayer' as const, key: one.layer })),
    ...before.dataRules.map((one) => ({ category: 'datarule' as const, key: one.rule })),
    ...(before.contact ? [{ category: 'contact' as const, key: 'contact' }] : []),
  ].map((one) => ({ ...one, action: 'update' as const }));
  const now = await captureBefore(before, plan, reader, before.source);
  const created = await Promise.all(record.created.map(async (one) => ({ ...one, exists: await rest.exists(one.path.split('?')[0]).catch(() => false) })));
  return { diff: diffBundles(before, now).filter((one) => one.state !== 'extra'), created, warnings: now.warnings };
}
