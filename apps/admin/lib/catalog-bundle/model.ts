import { connectionParameter } from '@/lib/tastegeo/migration';
import { parseLayerGroup } from '@/lib/tastegeo/layer-group';
import type { BundleContact, BundleDataRule, BundleGridSet, BundleService, BundleTileLayer } from './extras';

// 카탈로그 설정 묶음 — GeoServer · TASTEGEO 사이에 설정을 옮기는 중립 꼴. 내보내기(lib/catalog-bundle/export.ts)는
// 어느 서버의 REST 문서든 이 꼴로 바꾸고, 가져오기는 대상 서버의 REST 꼴로 다시 쓴다. 브라우저 · 서버 모두에서 쓴다.
//
// 비밀 값은 담지 않는다. 저장소의 비밀번호 · 비밀 참조는 어느 서버도 REST 로 내주지 않으므로(GeoServer 는 암호화,
// TASTEGEO 는 가림) 가져올 때 대상 서버에 맞게 받는다(needsConnection).

export const BUNDLE_FORMAT = 'tastegeo-catalog-bundle';
export const BUNDLE_VERSION = 1;
export const MAX_BUNDLE_ITEMS = 5_000;

export type ServerKindName = 'geoserver' | 'tastegeo';

/** 어디서부터 내보냈는가 — 서버 전체 · 워크스페이스 · 저장소 · 리소스 · 레이어 · 그룹 · 스타일. */
export type BundleRoot =
  | { kind: 'server' }
  | { kind: 'workspace'; workspace: string }
  | { kind: 'datastore' | 'coveragestore'; workspace: string; store: string }
  | { kind: 'featuretype' | 'coverage'; workspace: string; store: string; name: string }
  | { kind: 'layer' | 'layergroup'; workspace: string; name: string }
  | { kind: 'style'; workspace: string | null; name: string };

export type BundleWorkspace = { name: string; uri: string | null };
export type BundleStyle = { workspace: string | null; name: string; sld: string };
export type StoreKind = 'postgis' | 'shapefile' | 'geopackage' | 'other';
export type BundleDataStore = {
  workspace: string;
  name: string;
  kind: StoreKind;
  /** 원래 서버의 저장소 종류 글(예: PostGIS, Shapefile). */
  type: string;
  /** 비밀이 아닌 연결 정보 — host · port · database · schema · user · url(파일). 모르는 것은 빠진다. */
  params: Record<string, string>;
};
/** GeoServer 의 범위 문서를 그대로 옮긴다(범위가 없는 묶음도 있다). */
export type BundleBounds = { minx: number; maxx: number; miny: number; maxy: number; crs?: string };
type WithBounds = { nativeBounds?: BundleBounds; latLonBounds?: BundleBounds };
export type BundleFeatureType = WithBounds & { workspace: string; store: string; name: string; nativeName: string | null; srs: string | null; title: string | null; abstract: string | null; keywords: string[] };
export type BundleCoverageStore = { workspace: string; name: string; type: string; url: string | null };
export type BundleCoverage = WithBounds & { workspace: string; store: string; name: string; nativeName: string | null; srs: string | null; title: string | null; abstract?: string | null; keywords?: string[]; transparentColor?: string };
export type BundleLayer = { workspace: string; name: string; defaultStyle: string | null; styles: string[]; queryable: boolean | null };
export type BundleLayerGroup = { workspace: string | null; name: string; title: string | null; members: Array<{ layer: string; style: string | null }> };

export type CatalogBundle = {
  format: typeof BUNDLE_FORMAT;
  version: typeof BUNDLE_VERSION;
  createdAt: string;
  source: { name: string; kind: ServerKindName };
  root: BundleRoot;
  workspaces: BundleWorkspace[];
  styles: BundleStyle[];
  dataStores: BundleDataStore[];
  featureTypes: BundleFeatureType[];
  coverageStores: BundleCoverageStore[];
  coverages: BundleCoverage[];
  layers: BundleLayer[];
  layerGroups: BundleLayerGroup[];
  /** 카탈로그 밖의 설정(extras.ts) — 서비스 · 타일 격자 · 레이어별 타일 캐시 정책 · 데이터 접근 규칙. 옛 묶음에는 없다(빈 목록). */
  services: BundleService[];
  gridSets: BundleGridSet[];
  tileLayers: BundleTileLayer[];
  dataRules: BundleDataRule[];
  /** 서버 전체를 내보냈을 때만 — 옛 묶음이나 담당자를 적지 않은 서버에는 없다. */
  contact?: BundleContact;
  /** 내보내며 읽지 못한 것(권한 · 오류) — 묶음은 그래도 만든다. */
  warnings: string[];
};

export function emptyBundle(source: CatalogBundle['source'], root: BundleRoot, createdAt = new Date().toISOString()): CatalogBundle {
  return { format: BUNDLE_FORMAT, version: BUNDLE_VERSION, createdAt, source, root, workspaces: [], styles: [], dataStores: [], featureTypes: [], coverageStores: [], coverages: [], layers: [], layerGroups: [], services: [], gridSets: [], tileLayers: [], dataRules: [], warnings: [] };
}

export function bundleSize(bundle: CatalogBundle): number {
  return bundle.workspaces.length + bundle.styles.length + bundle.dataStores.length + bundle.featureTypes.length + bundle.coverageStores.length + bundle.coverages.length + bundle.layers.length + bundle.layerGroups.length
    + bundle.services.length + bundle.gridSets.length + bundle.tileLayers.length + bundle.dataRules.length + (bundle.contact ? 1 : 0);
}

// ── REST 문서 → 중립 꼴 ───────────────────────────────────────────────────

const text = (value: unknown): string | null => (typeof value === 'string' && value.trim() ? value.trim() : null);
const nameOf = (value: unknown): string | null => text(value) ?? text((value as { name?: unknown } | null)?.name);
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : value === undefined || value === null || value === '' ? [] : [value]);
const inner = (value: unknown, key: string): Record<string, unknown> | null => {
  const found = (value as Record<string, unknown> | null)?.[key];
  return found && typeof found === 'object' ? found as Record<string, unknown> : null;
};
/** ws:이름 → 이름(워크스페이스 접두어를 뗀다). */
export const localName = (value: string): string => value.slice(value.indexOf(':') + 1);

export function storeKindOf(type: string): StoreKind {
  const lower = type.toLowerCase();
  if (lower.includes('postgis')) return 'postgis';
  if (lower.includes('shapefile')) return 'shapefile';
  if (lower.includes('geopackage')) return 'geopackage';
  return 'other';
}

export function dataStoreFromRest(workspace: string, document: unknown): BundleDataStore | null {
  const store = inner(document, 'dataStore');
  const name = nameOf(store?.name);
  if (!store || !name) return null;
  const type = text(store.type) ?? 'unknown';
  const params: Record<string, string> = {};
  for (const key of ['host', 'port', 'database', 'schema', 'user', 'url', 'charset']) {
    const value = connectionParameter(store, key);
    if (value) params[key] = value;
  }
  // TASTEGEO 꼴({schema:{string}} · {url:{string}} · {charset:{string}}).
  const own = inner(store, 'connectionParameters');
  for (const key of ['schema', 'url', 'charset']) {
    const value = text(inner(own, key)?.string);
    if (value && !params[key]) params[key] = value;
  }
  let kind = storeKindOf(type);
  // GeoServer 의 파일 저장소 문서에는 type 이 빠져 있기도 하다 — 파일 경로로 정한다.
  const file = params.url ?? params.database ?? '';
  if (kind === 'other' && (type === 'File' || (type === 'unknown' && /^file:/i.test(file)))) kind = /\.gpkg$/i.test(file) ? 'geopackage' : 'shapefile';
  return { workspace, name, kind, type, params };
}

function boundsFromRest(item: Record<string, unknown>): WithBounds {
  const read = (key: string): BundleBounds | undefined => {
    const box = inner(item, key);
    const [minx, maxx, miny, maxy] = ['minx', 'maxx', 'miny', 'maxy'].map((side) => Number(box?.[side] ?? NaN));
    // 자료가 없는 레이어는 GeoServer 가 0 … -1 로 적는다.
    if (![minx, maxx, miny, maxy].every(Number.isFinite) || minx > maxx || miny > maxy) return undefined;
    const crs = text(box?.crs) ?? text(inner(box, 'crs')?.$);
    return { minx, maxx, miny, maxy, ...(crs ? { crs } : {}) };
  };
  const nativeBounds = read('nativeBoundingBox');
  const latLonBounds = read('latLonBoundingBox');
  return { ...(nativeBounds ? { nativeBounds } : {}), ...(latLonBounds ? { latLonBounds } : {}) };
}

function keywordsOf(item: Record<string, unknown>): string[] {
  return list(inner(item, 'keywords')?.string).map(text).filter((one): one is string => one !== null);
}

export function featureTypeFromRest(workspace: string, store: string, document: unknown): BundleFeatureType | null {
  const item = inner(document, 'featureType');
  const name = nameOf(item?.name);
  if (!item || !name) return null;
  return { workspace, store, name, nativeName: text(item.nativeName), srs: text(item.srs), title: text(item.title), abstract: text(item.abstract), keywords: keywordsOf(item), ...boundsFromRest(item) };
}

export function coverageStoreFromRest(workspace: string, document: unknown): BundleCoverageStore | null {
  const item = inner(document, 'coverageStore');
  const name = nameOf(item?.name);
  if (!item || !name) return null;
  const url = text(item.url);
  return { workspace, name, type: text(item.type) ?? 'GeoTIFF', url: url && !url.includes('redacted') ? url : null };
}

export function coverageFromRest(workspace: string, store: string, document: unknown): BundleCoverage | null {
  const item = inner(document, 'coverage');
  const name = nameOf(item?.name);
  if (!item || !name) return null;
  // 투명으로 처리할 색 — 모자이크는 출력 색, GeoTIFF 는 입력 색만 갖는다.
  const parameter = (key: string) => list(inner(item, 'parameters')?.entry).map((one) => list((one as Record<string, unknown>)?.string)).find((pair) => pair[0] === key)?.[1];
  const transparentColor = text(parameter('OutputTransparentColor')) ?? text(parameter('InputTransparentColor'));
  return { workspace, store, name, nativeName: text(item.nativeName), srs: text(item.srs), title: text(item.title), abstract: text(item.abstract), keywords: keywordsOf(item), ...boundsFromRest(item), ...(transparentColor ? { transparentColor } : {}) };
}

export function layerFromRest(workspace: string, document: unknown): BundleLayer | null {
  const item = inner(document, 'layer');
  const name = nameOf(item?.name);
  if (!item || !name) return null;
  const styles = list(inner(item, 'styles')?.style).map(nameOf).filter((one): one is string => one !== null);
  return { workspace, name: localName(name), defaultStyle: nameOf(item.defaultStyle), styles, queryable: typeof item.queryable === 'boolean' ? item.queryable : null };
}

export function layerGroupFromRest(workspace: string | null, document: unknown): BundleLayerGroup | null {
  const group = parseLayerGroup(document);
  if (!group?.name) return null;
  const title = text(inner(document, 'layerGroup')?.title);
  const members = group.members.map((one) => ({
    // 구성원은 늘 ws:레이어 꼴로 담는다(워크스페이스 없는 이름은 그룹의 워크스페이스).
    layer: one.name.includes(':') || !workspace ? one.name : `${workspace}:${one.name}`,
    style: one.style,
  }));
  return { workspace, name: group.name, title, members };
}

// ── 고치기 ────────────────────────────────────────────────────────────────

/** 이름 앞의 워크스페이스를 바꾼다(ws:이름만, 전역 이름은 그대로). */
function retargetName(value: string | null, from: string, to: string): string | null {
  if (!value) return value;
  return value.startsWith(`${from}:`) ? `${to}:${value.slice(from.length + 1)}` : value;
}

/**
 * 워크스페이스 하나에서 내보낸 묶음을 다른 워크스페이스로 — 붙여넣기 대상이 다른 워크스페이스일 때.
 * 모든 워크스페이스 이름과 ws:이름 참조(그룹 구성원 · 기본 스타일)를 바꾼다. 전역 스타일은 그대로다.
 */
export function retargetWorkspace(bundle: CatalogBundle, from: string, to: string): CatalogBundle {
  if (from === to) return bundle;
  const ws = (value: string) => (value === from ? to : value);
  return {
    ...bundle,
    workspaces: bundle.workspaces.map((one) => (one.name === from ? { name: to, uri: null } : one)),
    styles: bundle.styles.map((one) => ({ ...one, workspace: one.workspace === null ? null : ws(one.workspace) })),
    dataStores: bundle.dataStores.map((one) => ({ ...one, workspace: ws(one.workspace) })),
    featureTypes: bundle.featureTypes.map((one) => ({ ...one, workspace: ws(one.workspace) })),
    coverageStores: bundle.coverageStores.map((one) => ({ ...one, workspace: ws(one.workspace) })),
    coverages: bundle.coverages.map((one) => ({ ...one, workspace: ws(one.workspace) })),
    layers: bundle.layers.map((one) => ({
      ...one, workspace: ws(one.workspace), defaultStyle: retargetName(one.defaultStyle, from, to), styles: one.styles.map((style) => retargetName(style, from, to) ?? style),
    })),
    layerGroups: bundle.layerGroups.map((one) => ({
      ...one,
      workspace: one.workspace === null ? null : ws(one.workspace),
      members: one.members.map((member) => ({ layer: retargetName(member.layer, from, to) ?? member.layer, style: retargetName(member.style, from, to) })),
    })),
    tileLayers: bundle.tileLayers.map((one) => ({ ...one, layer: retargetName(one.layer, from, to) ?? one.layer })),
    dataRules: bundle.dataRules.map((one) => ({ ...one, rule: one.rule.startsWith(`${from}.`) ? `${to}.${one.rule.slice(from.length + 1)}` : one.rule })),
  };
}

/** 묶음에 든 워크스페이스 — 하나면 붙여넣을 때 대상 워크스페이스로 바꿀 수 있다. */
export function bundleWorkspaces(bundle: CatalogBundle): string[] {
  const names = new Set<string>();
  for (const one of [...bundle.dataStores, ...bundle.featureTypes, ...bundle.coverageStores, ...bundle.coverages, ...bundle.layers]) names.add(one.workspace);
  for (const one of [...bundle.styles, ...bundle.layerGroups]) if (one.workspace) names.add(one.workspace);
  for (const one of bundle.workspaces) names.add(one.name);
  return [...names].sort();
}

/** 파일 · 붙여넣기로 받은 글을 묶음으로 — 형식이 다르면 null. */
export function parseBundle(value: unknown): CatalogBundle | null {
  const bundle = value as Partial<CatalogBundle> | null;
  if (!bundle || bundle.format !== BUNDLE_FORMAT || bundle.version !== BUNDLE_VERSION) return null;
  const arrays = ['workspaces', 'styles', 'dataStores', 'featureTypes', 'coverageStores', 'coverages', 'layers', 'layerGroups'] as const;
  if (!arrays.every((key) => Array.isArray(bundle[key]))) return null;
  if (!bundle.source || !bundle.root) return null;
  const extras = ['services', 'gridSets', 'tileLayers', 'dataRules'] as const;
  if (extras.some((key) => bundle[key] !== undefined && !Array.isArray(bundle[key]))) return null;
  if (bundle.contact !== undefined && (!bundle.contact || typeof bundle.contact !== 'object')) return null;
  const filled = { ...bundle, services: bundle.services ?? [], gridSets: bundle.gridSets ?? [], tileLayers: bundle.tileLayers ?? [], dataRules: bundle.dataRules ?? [], warnings: Array.isArray(bundle.warnings) ? bundle.warnings : [] } as CatalogBundle;
  if (bundleSize(filled) > MAX_BUNDLE_ITEMS) return null;
  return filled;
}
