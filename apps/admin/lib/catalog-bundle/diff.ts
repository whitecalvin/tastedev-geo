import { emptyBundle, localName, type CatalogBundle } from './model';
import { contactDocument } from './extras';
import type { PlanCategory } from './import';

// 두 연결의 설정 차이 — 같은 범위(서버 · 워크스페이스)에서 내보낸 묶음 둘을 맞대어, 원본에만 있는 것 · 다른 것 ·
// 같은 것 · 대상에만 있는 것을 가린다. 고른 항목은 pickBundle 이 딸린 것(대상에 없는 저장소 · 리소스 · 스타일 · 워크스페이스)과
// 함께 작은 묶음으로 만들어 가져오기 창(components/catalog-bundle.tsx)에 넘긴다.
//
// 서버 종류마다 꼴이 다른 칸(연결 정보의 host · 비밀번호, SLD 줄바꿈 등)은 견주지 않거나 다듬어 견준다.

export type DiffState = 'missing' | 'changed' | 'same' | 'extra';
export type DiffEntry = {
  category: PlanCategory;
  /** 화면 · 고르기 열쇠(ws:이름, 전역은 이름). */
  key: string;
  state: DiffState;
  /** 다른 칸 이름(changed 일 때). */
  fields: string[];
};

type Item = { key: string; fields: Record<string, unknown> };

const sortedList = (values: string[]) => [...values].sort();
/** SLD 를 견줄 꼴로 — XML 선언 · 주석 · 태그 사이 공백을 걷는다. */
export const normalizeSld = (sld: string) => sld.replace(/<\?xml[^>]*\?>/g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/>\s+</g, '><').replace(/\s+/g, ' ').trim();
const nameKey = (workspace: string | null, name: string) => (workspace ? `${workspace}:${name}` : name);

function itemsOf(bundle: CatalogBundle): Record<PlanCategory, Item[]> {
  return {
    workspace: bundle.workspaces.map((one) => ({ key: one.name, fields: {} })),
    style: bundle.styles.map((one) => ({ key: nameKey(one.workspace, one.name), fields: { sld: normalizeSld(one.sld) } })),
    // 저장소는 종류와 서버를 가리지 않는 칸만(스키마 · 파일) — 연결 주소 · 계정은 서버마다 다르게 보인다.
    datastore: bundle.dataStores.map((one) => ({ key: nameKey(one.workspace, one.name), fields: { kind: one.kind, schema: one.params.schema ?? null, url: one.kind === 'postgis' ? null : one.params.url ?? null } })),
    coveragestore: bundle.coverageStores.map((one) => ({ key: nameKey(one.workspace, one.name), fields: { type: one.type.toLowerCase() } })),
    featuretype: bundle.featureTypes.map((one) => ({
      key: nameKey(one.workspace, one.name),
      fields: { nativeName: one.nativeName ?? one.name, srs: one.srs, title: one.title, abstract: one.abstract, keywords: sortedList(one.keywords) },
    })),
    coverage: bundle.coverages.map((one) => ({ key: nameKey(one.workspace, one.name), fields: { nativeName: one.nativeName ?? one.name, srs: one.srs, title: one.title } })),
    layer: bundle.layers.map((one) => ({
      key: nameKey(one.workspace, one.name),
      // 기본 스타일은 워크스페이스를 떼고(서버마다 ws: 를 붙이고 안 붙이고가 다르다).
      fields: { defaultStyle: one.defaultStyle ? localName(one.defaultStyle) : null, styles: sortedList(one.styles.map(localName)), queryable: one.queryable },
    })),
    layergroup: bundle.layerGroups.map((one) => ({
      key: nameKey(one.workspace, one.name),
      fields: { title: one.title, members: one.members.map((member) => `${member.layer}|${member.style ? localName(member.style) : ''}`) },
    })),
    service: bundle.services.map((one) => ({ key: one.service.toUpperCase(), fields: { enabled: one.enabled, title: one.title, abstract: one.abstract, serviceLevel: one.serviceLevel, maxFeatures: one.maxFeatures, featureBounding: one.featureBounding ?? null } })),
    gridset: bundle.gridSets.map((one) => ({ key: one.name, fields: { epsg: one.epsg, originX: one.originX, originY: one.originY, tilesWide: one.tilesWide, tilesHigh: one.tilesHigh, resolution: one.resolution, maxLevel: one.maxLevel } })),
    tilelayer: bundle.tileLayers.map((one) => ({ key: one.layer, fields: { expireSeconds: one.expireSeconds, quotaBytes: one.quotaBytes } })),
    datarule: bundle.dataRules.map((one) => ({ key: one.rule, fields: { roles: one.roles } })),
    contact: bundle.contact ? [{ key: 'contact', fields: contactDocument(bundle.contact).contact }] : [],
  };
}

const CATEGORIES: PlanCategory[] = ['workspace', 'style', 'datastore', 'coveragestore', 'featuretype', 'coverage', 'layer', 'layergroup', 'service', 'gridset', 'tilelayer', 'datarule', 'contact'];

/** 원본 → 대상 차이. 한쪽이 모르는 값(null)은 다르다고 보지 않는다(옛 서버 · 읽지 못한 칸). */
export function diffBundles(source: CatalogBundle, target: CatalogBundle): DiffEntry[] {
  const left = itemsOf(source);
  const right = itemsOf(target);
  const entries: DiffEntry[] = [];
  for (const category of CATEGORIES) {
    const theirs = new Map(right[category].map((one) => [one.key, one]));
    const ours = new Set(left[category].map((one) => one.key));
    for (const one of left[category]) {
      const other = theirs.get(one.key);
      if (!other) { entries.push({ category, key: one.key, state: 'missing', fields: [] }); continue; }
      const fields = Object.keys(one.fields).filter((field) => {
        const a = one.fields[field];
        const b = other.fields[field];
        if (a === null || a === undefined || b === null || b === undefined) return false;
        return JSON.stringify(a) !== JSON.stringify(b);
      });
      entries.push({ category, key: one.key, state: fields.length ? 'changed' : 'same', fields });
    }
    for (const one of right[category]) if (!ours.has(one.key)) entries.push({ category, key: one.key, state: 'extra', fields: [] });
  }
  return entries;
}

export const entryId = (entry: Pick<DiffEntry, 'category' | 'key'>) => `${entry.category}|${entry.key}`;

/**
 * 고른 항목만의 묶음 — 딸린 것 가운데 대상에 없는 것(missing)을 함께 넣는다:
 * 워크스페이스, 리소스의 저장소, 레이어의 리소스 · 스타일, 그룹의 구성원 레이어.
 */
export function pickBundle(source: CatalogBundle, diff: DiffEntry[], selected: Set<string>): CatalogBundle {
  const missing = new Set(diff.filter((one) => one.state === 'missing').map(entryId));
  const take = new Set(selected);
  const need = (category: PlanCategory, key: string) => { const id = `${category}|${key}`; if (missing.has(id)) take.add(id); };
  const has = (category: PlanCategory, key: string) => take.has(`${category}|${key}`);
  // 그룹 → 구성원 레이어 → 리소스 → 저장소, 그리고 스타일 · 워크스페이스 차례로 넓힌다.
  for (const one of source.layerGroups) {
    if (!has('layergroup', nameKey(one.workspace, one.name))) continue;
    for (const member of one.members) { need('layer', member.layer); if (member.style) need('style', member.style); }
  }
  for (const one of source.layers) {
    const key = nameKey(one.workspace, one.name);
    if (!has('layer', key)) continue;
    need('featuretype', key); need('coverage', key);
    for (const style of [one.defaultStyle, ...one.styles]) if (style) need('style', style);
  }
  for (const one of source.featureTypes) if (has('featuretype', nameKey(one.workspace, one.name))) need('datastore', nameKey(one.workspace, one.store));
  for (const one of source.coverages) if (has('coverage', nameKey(one.workspace, one.name))) need('coveragestore', nameKey(one.workspace, one.store));
  const picked = (category: PlanCategory, workspace: string | null, name: string) => has(category, nameKey(workspace, name));
  const bundle: CatalogBundle = {
    ...emptyBundle(source.source, source.root),
    styles: source.styles.filter((one) => picked('style', one.workspace, one.name)),
    dataStores: source.dataStores.filter((one) => picked('datastore', one.workspace, one.name)),
    coverageStores: source.coverageStores.filter((one) => picked('coveragestore', one.workspace, one.name)),
    featureTypes: source.featureTypes.filter((one) => picked('featuretype', one.workspace, one.name)),
    coverages: source.coverages.filter((one) => picked('coverage', one.workspace, one.name)),
    layers: source.layers.filter((one) => picked('layer', one.workspace, one.name)),
    layerGroups: source.layerGroups.filter((one) => picked('layergroup', one.workspace, one.name)),
    services: source.services.filter((one) => has('service', one.service.toUpperCase())),
    gridSets: source.gridSets.filter((one) => has('gridset', one.name)),
    tileLayers: source.tileLayers.filter((one) => has('tilelayer', one.layer)),
    dataRules: source.dataRules.filter((one) => has('datarule', one.rule)),
    ...(source.contact && has('contact', 'contact') ? { contact: source.contact } : {}),
  };
  const used = new Set<string>();
  for (const one of [...bundle.dataStores, ...bundle.coverageStores, ...bundle.featureTypes, ...bundle.coverages, ...bundle.layers]) used.add(one.workspace);
  for (const one of [...bundle.styles, ...bundle.layerGroups]) if (one.workspace) used.add(one.workspace);
  for (const name of used) need('workspace', name);
  bundle.workspaces = source.workspaces.filter((one) => has('workspace', one.name));
  return bundle;
}
