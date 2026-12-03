import { k } from '@/lib/i18n/format';
import { groupPayload } from '@/lib/tastegeo/layer-group';
import type { BundleCoverageStore, BundleDataStore, CatalogBundle, ServerKindName } from './model';
import { contactDocument, contactFromRest, dataRuleDocument, gridSetGeoServerXml, gridSetTasteGeoDocument, serviceDocument, tileLayerTasteGeoDocument, withGeoServerExpiry } from './extras';

// 가져오기 — 중립 묶음(model.ts)을 대상 서버(GeoServer · TASTEGEO)의 REST 꼴로 쓴다. 먼저 planImport 로 항목마다
// 만들기 · 바꾸기 · 건너뛰기 · 막힘을 정하고(대상에 있는지 읽기만), applyImport 가 의존 차례대로 쓴다.
// 저장소의 연결 정보는 묶음에 비밀이 없으므로 대상 서버에 맞게 받는다(storeNeeds):
//   TASTEGEO  PostGIS → 비밀 참조(연결 문자열을 담은 환경 변수 이름) · 파일 → data_dir 안 file:상대 경로
//   GeoServer PostGIS → host · port · database · user · password · 파일 → 그 서버에서의 경로

export type StoreSettings = { secretReference?: string; url?: string; host?: string; port?: string; database?: string; schema?: string; user?: string; password?: string };
export type ImportOptions = { conflict: 'skip' | 'overwrite'; stores: Record<string, StoreSettings> };
export type PlanCategory = 'workspace' | 'style' | 'datastore' | 'featuretype' | 'coveragestore' | 'coverage' | 'layer' | 'layergroup'
  | 'service' | 'gridset' | 'tilelayer' | 'datarule' | 'contact';
export type PlanAction = 'create' | 'update' | 'skip' | 'blocked';
export type PlanItem = {
  category: PlanCategory;
  /** 화면에 보이는 이름(ws:이름). */
  key: string;
  action: PlanAction;
  reason?: string;
  /** 저장소 연결 정보 열쇠(options.stores 의 열쇠) — 저장소 · 커버리지 저장소만. */
  storeKey?: string;
  /** 막힌 저장소에 넣어야 할 칸. */
  needs?: Array<keyof StoreSettings>;
};
export type ApplyResult = PlanItem & { ok: boolean; status?: number; message?: string };

export type RestTarget = {
  exists(path: string): Promise<boolean>;
  /** 글 그대로 읽기(없으면 null) — GWC 레이어 XML · 접근 규칙처럼 고쳐서 다시 써야 할 때. */
  read?(path: string): Promise<string | null>;
  send(method: 'POST' | 'PUT', path: string, body: string, contentType: string): Promise<{ ok: boolean; status: number; message: string }>;
};

export const CATEGORY_ORDER: PlanCategory[] = ['workspace', 'style', 'datastore', 'coveragestore', 'featuretype', 'coverage', 'layer', 'layergroup', 'service', 'gridset', 'tilelayer', 'datarule', 'contact'];

const enc = encodeURIComponent;
const ws = (workspace: string) => `/rest/workspaces/${enc(workspace)}`;
const ENV_NAME = /^[A-Z_][A-Z0-9_]*$/;
/** file:상대 경로(절대 경로 · 드라이브가 아닌) — TASTEGEO 의 data_dir 안 파일. */
const relativeFile = (url: string | undefined) => Boolean(url && /^file:(?![/\\]|[A-Za-z]:)/.test(url));

export const storeKeyOf = (category: 'datastore' | 'coveragestore', workspace: string, name: string) => `${category}:${workspace}:${name}`;

/** 묶음과 대상 종류로 미리 채운 연결 정보 — 사용자가 넣은 값이 위에 덮인다. */
export function storeDefaults(store: BundleDataStore, target: ServerKindName): StoreSettings {
  const { params } = store;
  if (target === 'geoserver') {
    return { host: params.host, port: params.port ?? '5432', database: params.database, schema: params.schema, user: params.user, url: params.url ?? (store.kind === 'geopackage' ? params.database : undefined) };
  }
  const file = params.url ?? (store.kind === 'geopackage' ? params.database : undefined);
  return { schema: params.schema, url: relativeFile(file) ? file : undefined };
}

/** 저장소를 대상에 만들려면 더 넣어야 할 칸(없으면 빈 배열). 종류를 옮길 수 없으면 null. */
export function storeNeeds(store: BundleDataStore, target: ServerKindName, settings: StoreSettings): Array<keyof StoreSettings> | null {
  if (store.kind === 'other') return null;
  if (store.kind === 'postgis') {
    if (target === 'tastegeo') return settings.secretReference && ENV_NAME.test(settings.secretReference) ? [] : ['secretReference'];
    return (['host', 'database', 'user', 'password'] as const).filter((key) => !settings[key]);
  }
  if (target === 'tastegeo') return relativeFile(settings.url) ? [] : ['url'];
  return settings.url ? [] : ['url'];
}

export function coverageStoreNeeds(store: BundleCoverageStore, target: ServerKindName, settings: StoreSettings): Array<keyof StoreSettings> | null {
  if (target === 'tastegeo' && !['geotiff', 'arcgrid', 'worldimage', 'imagemosaic'].includes(store.type.toLowerCase())) return null;
  const url = settings.url ?? store.url ?? undefined;
  if (target === 'tastegeo') return relativeFile(url) ? [] : ['url'];
  return url ? [] : ['url'];
}

const paths = {
  workspace: (name: string) => `${ws(name)}.json`,
  style: (workspace: string | null, name: string) => (workspace ? `${ws(workspace)}/styles/${enc(name)}.json` : `/rest/styles/${enc(name)}.json`),
  datastore: (workspace: string, name: string) => `${ws(workspace)}/datastores/${enc(name)}.json`,
  featuretype: (workspace: string, store: string, name: string) => `${ws(workspace)}/datastores/${enc(store)}/featuretypes/${enc(name)}.json`,
  coveragestore: (workspace: string, name: string) => `${ws(workspace)}/coveragestores/${enc(name)}.json`,
  coverage: (workspace: string, store: string, name: string) => `${ws(workspace)}/coveragestores/${enc(store)}/coverages/${enc(name)}.json`,
  layer: (workspace: string, name: string) => `${ws(workspace)}/layers/${enc(name)}.json`,
  layergroup: (workspace: string | null, name: string) => (workspace ? `${ws(workspace)}/layergroups/${enc(name)}.json` : `/rest/layergroups/${enc(name)}.json`),
};

async function pool<T, R>(items: T[], work: (item: T) => Promise<R>): Promise<R[]> {
  const results: R[] = new Array(items.length);
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(6, items.length) }, async () => {
    while (next < items.length) { const index = next++; results[index] = await work(items[index]); }
  }));
  return results;
}

/** 미리 보기 — 대상에 있는지(읽기만) 보고 항목마다 할 일을 정한다. */
export async function planImport(bundle: CatalogBundle, target: ServerKindName, options: ImportOptions, rest: RestTarget): Promise<PlanItem[]> {
  const decide = (exists: boolean, updatable: boolean): PlanAction => (exists ? (options.conflict === 'overwrite' && updatable ? 'update' : 'skip') : 'create');
  const existing = (reason: string) => (action: PlanAction) => (action === 'skip' ? { reason } : {});
  const already = existing(k('대상에 이미 있습니다.'));
  const plan: PlanItem[] = [];

  const workspaces = await pool(bundle.workspaces, async (one) => ({ one, exists: await rest.exists(paths.workspace(one.name)) }));
  for (const { one, exists } of workspaces) { const action = decide(exists, false); plan.push({ category: 'workspace', key: one.name, action, ...already(action) }); }

  for (const { one, exists } of await pool(bundle.styles, async (one) => ({ one, exists: await rest.exists(paths.style(one.workspace, one.name)) }))) {
    const action = decide(exists, true);
    plan.push({ category: 'style', key: one.workspace ? `${one.workspace}:${one.name}` : one.name, action, ...already(action) });
  }

  const storeState = new Map<string, PlanAction | 'present'>();
  for (const { one, exists } of await pool(bundle.dataStores, async (one) => ({ one, exists: await rest.exists(paths.datastore(one.workspace, one.name)) }))) {
    const storeKey = storeKeyOf('datastore', one.workspace, one.name);
    const settings = { ...storeDefaults(one, target), ...options.stores[storeKey] };
    const updatable = target === 'geoserver' || one.kind === 'postgis';
    let action = decide(exists, updatable);
    const needs = action === 'skip' ? [] : storeNeeds(one, target, settings);
    let reason: string | undefined = action === 'skip' ? k('대상에 이미 있습니다.') : undefined;
    if (needs === null) { action = exists ? 'skip' : 'blocked'; reason = k('이 종류의 저장소는 대상 서버로 옮길 수 없습니다.'); }
    else if (needs.length) { action = exists ? 'skip' : 'blocked'; reason = k('대상 서버에 맞는 연결 정보를 넣으세요.'); }
    storeState.set(`${one.workspace}:${one.name}`, exists ? 'present' : action);
    plan.push({ category: 'datastore', key: `${one.workspace}:${one.name}`, action, reason, storeKey, ...(needs?.length && action === 'blocked' ? { needs } : {}) });
  }
  for (const { one, exists } of await pool(bundle.coverageStores, async (one) => ({ one, exists: await rest.exists(paths.coveragestore(one.workspace, one.name)) }))) {
    const storeKey = storeKeyOf('coveragestore', one.workspace, one.name);
    const settings = { url: target === 'geoserver' || relativeFile(one.url ?? undefined) ? one.url ?? undefined : undefined, ...options.stores[storeKey] };
    let action = decide(exists, true);
    const needs = action === 'skip' ? [] : coverageStoreNeeds(one, target, settings);
    let reason: string | undefined = action === 'skip' ? k('대상에 이미 있습니다.') : undefined;
    if (needs === null) { action = exists ? 'skip' : 'blocked'; reason = k('TASTEGEO 는 GeoTIFF · ArcGrid · WorldImage · ImageMosaic 커버리지 저장소만 받습니다.'); }
    else if (needs.length) { action = exists ? 'skip' : 'blocked'; reason = k('대상 서버에 맞는 연결 정보를 넣으세요.'); }
    storeState.set(`cov|${one.workspace}:${one.name}`, exists ? 'present' : action);
    plan.push({ category: 'coveragestore', key: `${one.workspace}:${one.name}`, action, reason, storeKey, ...(needs?.length && action === 'blocked' ? { needs } : {}) });
  }

  const resourceAction = new Map<string, PlanAction | 'present'>();
  const storeUsable = (state: PlanAction | 'present' | undefined, exists: boolean) => exists || state === 'present' || state === 'create' || state === 'update' || state === 'skip';
  for (const { one, exists } of await pool(bundle.featureTypes, async (one) => ({ one, exists: await rest.exists(paths.featuretype(one.workspace, one.store, one.name)) }))) {
    let action = decide(exists, true);
    let reason: string | undefined = action === 'skip' ? k('대상에 이미 있습니다.') : undefined;
    const storeOk = storeUsable(storeState.get(`${one.workspace}:${one.store}`), false) || await rest.exists(paths.datastore(one.workspace, one.store));
    if (!exists && !storeOk) { action = 'blocked'; reason = k('저장소를 만들 수 없어 건너뜁니다.'); }
    else if (!exists && target === 'tastegeo' && !one.srs) { action = 'blocked'; reason = k('좌표계(srs)가 없어 TASTEGEO 에 만들 수 없습니다.'); }
    resourceAction.set(`${one.workspace}:${one.name}`, exists ? 'present' : action);
    plan.push({ category: 'featuretype', key: `${one.workspace}:${one.name}`, action, reason });
  }
  for (const { one, exists } of await pool(bundle.coverages, async (one) => ({ one, exists: await rest.exists(paths.coverage(one.workspace, one.store, one.name)) }))) {
    let action = decide(exists, true);
    let reason: string | undefined = action === 'skip' ? k('대상에 이미 있습니다.') : undefined;
    const storeOk = storeUsable(storeState.get(`cov|${one.workspace}:${one.store}`), false) || await rest.exists(paths.coveragestore(one.workspace, one.store));
    if (!exists && !storeOk) { action = 'blocked'; reason = k('저장소를 만들 수 없어 건너뜁니다.'); }
    resourceAction.set(`${one.workspace}:${one.name}`, exists ? 'present' : action);
    plan.push({ category: 'coverage', key: `${one.workspace}:${one.name}`, action, reason });
  }

  // 레이어는 리소스를 만들 때 생기므로 만들지 않고, 있거나 생길 레이어의 스타일 · 조회 설정을 맞춘다.
  for (const { one, exists } of await pool(bundle.layers, async (one) => ({ one, exists: await rest.exists(paths.layer(one.workspace, one.name)) }))) {
    const resource = resourceAction.get(`${one.workspace}:${one.name}`);
    const willExist = exists || resource === 'create';
    const fresh = resource === 'create';
    const action: PlanAction = !willExist ? 'blocked' : fresh || options.conflict === 'overwrite' ? 'update' : 'skip';
    plan.push({ category: 'layer', key: `${one.workspace}:${one.name}`, action, reason: !willExist ? k('레이어의 리소스(피처 타입 · 커버리지)가 대상에 없습니다.') : action === 'skip' ? k('대상에 이미 있습니다.') : undefined });
  }
  for (const { one, exists } of await pool(bundle.layerGroups, async (one) => ({ one, exists: await rest.exists(paths.layergroup(one.workspace, one.name)) }))) {
    let action = decide(exists, true);
    let reason: string | undefined = action === 'skip' ? k('대상에 이미 있습니다.') : undefined;
    // 워크스페이스 그룹은 그 워크스페이스의 레이어만(GeoServer 와 같다), 전역 그룹은 어느 워크스페이스의 레이어든.
    if (action !== 'skip' && target === 'tastegeo' && one.workspace && one.members.some((member) => member.layer.includes(':') && !member.layer.startsWith(`${one.workspace}:`))) {
      action = 'blocked'; reason = k('TASTEGEO 레이어 그룹은 같은 워크스페이스의 레이어만 담습니다.');
    }
    plan.push({ category: 'layergroup', key: one.workspace ? `${one.workspace}:${one.name}` : one.name, action, reason });
  }

  // 서비스 설정은 늘 있으므로 덮어쓰기일 때만 바꾼다.
  for (const one of bundle.services) {
    const action: PlanAction = options.conflict === 'overwrite' ? 'update' : 'skip';
    plan.push({ category: 'service', key: one.service.toUpperCase(), action, ...(action === 'skip' ? { reason: k('서비스 설정은 덮어쓰기를 고르면 바꿉니다.') } : {}) });
  }
  for (const { one, exists } of await pool(bundle.gridSets, async (one) => ({ one, exists: await rest.exists(gridSetPath(target, one.name)) }))) {
    const action = decide(exists, true);
    plan.push({ category: 'gridset', key: one.name, action, ...already(action) });
  }
  // 타일 캐시 정책 — 레이어가 있거나 이번에 생길 때. GeoServer 는 그 레이어의 타일 캐시가 켜져 있어야 하고, 용량 한도는 받지 않는다.
  for (const one of bundle.tileLayers) {
    const [workspace, name] = [one.layer.slice(0, one.layer.indexOf(':')), one.layer.slice(one.layer.indexOf(':') + 1)];
    const fresh = resourceAction.get(one.layer) === 'create';
    const present = fresh || await rest.exists(paths.layer(workspace, name));
    let action: PlanAction = fresh ? 'update' : decide(true, true);
    let reason: string | undefined = action === 'skip' ? k('대상에 이미 있습니다.') : undefined;
    if (!present) { action = 'blocked'; reason = k('레이어가 대상에 없습니다.'); }
    else if (target === 'geoserver' && !fresh && !await rest.exists(`/gwc/rest/layers/${gwcName(one.layer)}.xml`)) { action = 'blocked'; reason = k('대상에서 이 레이어의 타일 캐시가 꺼져 있습니다.'); }
    else if (target === 'geoserver' && fresh) { action = 'blocked'; reason = k('GeoServer 에서 새 레이어의 타일 캐시는 게시한 뒤에 맞춥니다.'); }
    else if (target === 'geoserver' && action === 'update' && one.quotaBytes) reason = k('용량 한도는 GeoServer 로 옮기지 못합니다(만료만 옮깁니다).');
    if (target === 'geoserver' && action === 'update' && one.expireSeconds === null) { action = 'blocked'; reason = k('용량 한도는 GeoServer 로 옮기지 못합니다(만료만 옮깁니다).'); }
    plan.push({ category: 'tilelayer', key: one.layer, action, ...(reason ? { reason } : {}) });
  }
  if (bundle.dataRules.length) {
    // 접근 규칙(/rest/security/acl/layers) — GeoServer 와 새 TASTEGEO 가 받는다. 읽지 못하면(옛 TASTEGEO 의 404) 막는다.
    const text = await rest.read?.('/rest/security/acl/layers.json').catch(() => null);
    const supported = text !== null && text !== undefined;
    const current = parseRules(text);
    for (const one of bundle.dataRules) {
      if (!supported) { plan.push({ category: 'datarule', key: one.rule, action: 'blocked', reason: k('대상 서버가 데이터 접근 규칙을 받지 않습니다(옛 TASTEGEO). 서버를 새 판으로 올리세요.') }); continue; }
      const action = decide(one.rule in current, true);
      plan.push({ category: 'datarule', key: one.rule, action, ...already(action) });
    }
  }
  if (bundle.contact) {
    // 서버마다 하나뿐이다. 대상이 비어 있으면 채우고, 이미 적혀 있으면 덮어쓰기를 골랐을 때만 바꾼다.
    const current = await rest.read?.('/rest/settings/contact.json').catch(() => null);
    const empty = !Object.keys(contactFromRest(parseRules(current))).length;
    const action: PlanAction = !current ? 'blocked' : empty ? 'update' : decide(true, true);
    plan.push({ category: 'contact', key: 'contact', action, ...(action === 'blocked' ? { reason: k('대상 서버가 담당자 정보를 받지 않습니다. 서버를 새 버전으로 올리세요.') } : already(action)) });
  }
  return plan;
}

const gwcName = (layer: string) => { const at = layer.indexOf(':'); return `${enc(layer.slice(0, at))}:${enc(layer.slice(at + 1))}`; };
const gridSetPath = (target: ServerKindName, name: string) => `/gwc/rest/gridsets/${enc(name)}.${target === 'geoserver' ? 'xml' : 'json'}`;
function parseRules(text: string | null | undefined): Record<string, string> {
  try { const value = JSON.parse(text ?? '{}'); return value && typeof value === 'object' && !Array.isArray(value) ? value as Record<string, string> : {}; } catch { return {}; }
}

const json = (value: unknown) => JSON.stringify(value);
/**
 * 대상에 정할 Shapefile 문자 집합. ISO-8859-1 은 GeoServer 가 저절로 적는 값이라 옮기지 않고(대상이 .cpg 나 글자를 보고 정한다),
 * TASTEGEO 가 읽지 못하는 문자 집합도 옮기지 않는다.
 */
export function charsetFor(store: BundleDataStore, target: ServerKindName): string | undefined {
  const { charset } = store.params;
  if (store.kind !== 'shapefile' || !charset) return undefined;
  return target === 'geoserver' || /^(utf-?8|euc-kr|cp949|ms949|(x-)?windows-949|windows-1252)$/i.test(charset) ? charset : undefined;
}
const entry = (values: Record<string, string | undefined>) => Object.entries(values).filter(([, value]) => value !== undefined && value !== '').map(([key, value]) => ({ '@key': key, $: value }));

function dataStoreDocument(store: BundleDataStore, target: ServerKindName, settings: StoreSettings): Record<string, unknown> {
  const fileType = store.kind === 'geopackage' ? 'GeoPackage' : 'Shapefile';
  if (target === 'tastegeo') {
    if (store.kind === 'postgis') {
      return { dataStore: { name: store.name, type: 'PostGIS', connectionParameters: { secretReference: { string: settings.secretReference }, ...(settings.schema ? { schema: { string: settings.schema } } : {}) } } };
    }
    const charset = charsetFor(store, target);
    return { dataStore: { name: store.name, type: fileType, connectionParameters: { url: { string: settings.url }, ...(charset ? { charset: { string: charset } } : {}) } } };
  }
  if (store.kind === 'postgis') {
    return { dataStore: { name: store.name, type: 'PostGIS', enabled: true, connectionParameters: { entry: entry({ dbtype: 'postgis', host: settings.host, port: settings.port ?? '5432', database: settings.database, schema: settings.schema, user: settings.user, passwd: settings.password }) } } };
  }
  return {
    dataStore: {
      name: store.name, type: fileType, enabled: true,
      connectionParameters: { entry: store.kind === 'geopackage' ? entry({ dbtype: 'geopkg', database: settings.url?.replace(/^file:/, '') }) : entry({ url: settings.url, charset: charsetFor(store, target) }) },
    },
  };
}

/** 미리 본 대로 쓴다 — 의존 차례(워크스페이스 → 스타일 → 저장소 → 리소스 → 레이어 → 그룹). 막힘 · 건너뜀은 쓰지 않는다. */
export async function applyImport(bundle: CatalogBundle, target: ServerKindName, options: ImportOptions, plan: PlanItem[], rest: RestTarget): Promise<ApplyResult[]> {
  const results: ApplyResult[] = [];
  const actionOf = (category: PlanCategory, key: string) => plan.find((one) => one.category === category && one.key === key);
  const run = async (item: PlanItem | undefined, method: 'POST' | 'PUT', path: string, body: string, contentType = 'application/json') => {
    if (!item || (item.action !== 'create' && item.action !== 'update')) return;
    try {
      const response = await rest.send(method, path, body, contentType);
      results.push({ ...item, ok: response.ok, status: response.status, message: response.message });
    } catch (error) {
      results.push({ ...item, ok: false, message: error instanceof Error ? error.message : String(error) });
    }
  };
  const failed = (category: PlanCategory, key: string) => results.some((one) => one.category === category && one.key === key && !one.ok);

  for (const one of bundle.workspaces) {
    const item = actionOf('workspace', one.name);
    await run(item, 'POST', '/rest/workspaces.json', json({ workspace: { name: one.name } }));
    if (item?.action === 'create' && one.uri && !failed('workspace', one.name)) {
      await rest.send('PUT', `/rest/namespaces/${enc(one.name)}.json`, json({ namespace: { prefix: one.name, uri: one.uri } }), 'application/json').catch(() => undefined);
    }
  }
  for (const one of bundle.styles) {
    const key = one.workspace ? `${one.workspace}:${one.name}` : one.name;
    const item = actionOf('style', key);
    const base = one.workspace ? `${ws(one.workspace)}/styles` : '/rest/styles';
    if (item?.action === 'create') await run(item, 'POST', `${base}?name=${enc(one.name)}`, one.sld, 'application/vnd.ogc.sld+xml');
    else await run(item, 'PUT', `${base}/${enc(one.name)}.sld`, one.sld, 'application/vnd.ogc.sld+xml');
  }
  for (const one of bundle.dataStores) {
    const key = `${one.workspace}:${one.name}`;
    const item = actionOf('datastore', key);
    const settings = { ...storeDefaults(one, target), ...options.stores[storeKeyOf('datastore', one.workspace, one.name)] };
    const document = json(dataStoreDocument(one, target, settings));
    if (item?.action === 'create') await run(item, 'POST', `${ws(one.workspace)}/datastores.json`, document);
    else await run(item, 'PUT', paths.datastore(one.workspace, one.name), document);
  }
  for (const one of bundle.coverageStores) {
    const key = `${one.workspace}:${one.name}`;
    const item = actionOf('coveragestore', key);
    const settings = { url: one.url ?? undefined, ...options.stores[storeKeyOf('coveragestore', one.workspace, one.name)] };
    const document = json({ coverageStore: { name: one.name, type: one.type, url: settings.url, enabled: true, workspace: { name: one.workspace } } });
    if (item?.action === 'create') await run(item, 'POST', `${ws(one.workspace)}/coveragestores.json`, document);
    else await run(item, 'PUT', paths.coveragestore(one.workspace, one.name), document);
  }
  // GeoServer 는 범위를 자료에서 스스로 계산한다. TASTEGEO 에는 원본의 범위를 전달해야 한다.
  const describe = (one: CatalogBundle['featureTypes'][number] | CatalogBundle['coverages'][number]) => ({
    ...(one.title ? { title: one.title } : {}),
    ...(one.abstract ? { abstract: one.abstract } : {}),
    ...(one.keywords?.length ? { keywords: { string: one.keywords } } : {}),
    ...(target === 'tastegeo' && one.nativeBounds ? { nativeBoundingBox: one.nativeBounds } : {}),
    ...(target === 'tastegeo' && one.latLonBounds ? { latLonBoundingBox: one.latLonBounds } : {}),
  });
  for (const one of bundle.featureTypes) {
    const item = actionOf('featuretype', `${one.workspace}:${one.name}`);
    if (item && failed('datastore', `${one.workspace}:${one.store}`)) { results.push({ ...item, ok: false, message: k('저장소를 만들지 못해 건너뛰었습니다.') }); continue; }
    const document = json({ featureType: { name: one.name, nativeName: one.nativeName ?? one.name, ...(one.srs ? { srs: one.srs } : {}), ...describe(one) } });
    if (item?.action === 'create') await run(item, 'POST', `${ws(one.workspace)}/datastores/${enc(one.store)}/featuretypes.json`, document);
    else await run(item, 'PUT', paths.featuretype(one.workspace, one.store, one.name), document);
  }
  for (const one of bundle.coverages) {
    const item = actionOf('coverage', `${one.workspace}:${one.name}`);
    if (item && failed('coveragestore', `${one.workspace}:${one.store}`)) { results.push({ ...item, ok: false, message: k('저장소를 만들지 못해 건너뛰었습니다.') }); continue; }
    const document = json({ coverage: { name: one.name, nativeName: one.nativeName ?? one.name, ...(one.nativeName ? { nativeCoverageName: one.nativeName } : {}), ...(one.srs ? { srs: one.srs } : {}), ...describe(one), ...(one.transparentColor ? { parameters: { entry: ['InputTransparentColor', 'OutputTransparentColor'].map((key) => ({ string: [key, one.transparentColor] })) } } : {}) } });
    if (item?.action === 'create') await run(item, 'POST', `${ws(one.workspace)}/coveragestores/${enc(one.store)}/coverages.json`, document);
    else await run(item, 'PUT', paths.coverage(one.workspace, one.store, one.name), document);
  }
  for (const one of bundle.layers) {
    const item = actionOf('layer', `${one.workspace}:${one.name}`);
    if (item && (failed('featuretype', item.key) || failed('coverage', item.key))) continue;
    const layer = target === 'geoserver'
      ? { layer: { ...(one.defaultStyle ? { defaultStyle: { name: one.defaultStyle } } : {}), ...(one.styles.length ? { styles: { style: one.styles.map((name) => ({ name })) } } : {}), ...(one.queryable === null ? {} : { queryable: one.queryable }) } }
      : { layer: { ...(one.defaultStyle ? { defaultStyle: one.defaultStyle } : {}), ...(one.queryable === null ? {} : { queryable: one.queryable }) } };
    await run(item, 'PUT', paths.layer(one.workspace, one.name), json(layer));
  }
  for (const one of bundle.layerGroups) {
    const item = actionOf('layergroup', one.workspace ? `${one.workspace}:${one.name}` : one.name);
    const document = groupPayload(target, { name: one.name, workspace: one.workspace, members: [] }, one.members.map((member) => ({ name: member.layer, style: member.style })));
    if (one.title) (document.layerGroup as Record<string, unknown>).title = one.title;
    const collection = one.workspace ? `${ws(one.workspace)}/layergroups.json` : '/rest/layergroups.json';
    if (item?.action === 'create') await run(item, 'POST', collection, json(document));
    else await run(item, 'PUT', paths.layergroup(one.workspace, one.name), json(document));
  }
  for (const one of bundle.services) {
    await run(actionOf('service', one.service.toUpperCase()), 'PUT', `/rest/services/${one.service}/settings.json`, json(serviceDocument(one, target)));
  }
  for (const one of bundle.gridSets) {
    const item = actionOf('gridset', one.name);
    if (target === 'geoserver') await run(item, item?.action === 'create' ? 'POST' : 'PUT', gridSetPath(target, one.name), gridSetGeoServerXml(one), 'application/xml');
    else await run(item, 'PUT', gridSetPath(target, one.name), json(gridSetTasteGeoDocument(one)));
  }
  for (const one of bundle.tileLayers) {
    const item = actionOf('tilelayer', one.layer);
    if (!item || item.action !== 'update') continue;
    if (target === 'tastegeo') { await run(item, 'PUT', `/gwc/rest/layers/${gwcName(one.layer)}.json`, json(tileLayerTasteGeoDocument(one))); continue; }
    // GWC 는 레이어 문서를 통째로 바꾸므로 지금 문서를 읽어 만료만 고쳐 보낸다.
    const current = await rest.read?.(`/gwc/rest/layers/${gwcName(one.layer)}.xml`).catch(() => null);
    if (!current) { results.push({ ...item, ok: false, message: k('대상에서 이 레이어의 타일 캐시가 꺼져 있습니다.') }); continue; }
    await run(item, 'PUT', `/gwc/rest/layers/${gwcName(one.layer)}.xml`, withGeoServerExpiry(current, one.expireSeconds ?? 0), 'application/xml');
  }
  // 접근 규칙(GeoServer) — 새 규칙은 POST, 있는 규칙은 PUT 으로 한 번에.
  for (const action of ['create', 'update'] as const) {
    const rules = bundle.dataRules.filter((one) => actionOf('datarule', one.rule)?.action === action);
    if (!rules.length) continue;
    try {
      const response = await rest.send(action === 'create' ? 'POST' : 'PUT', '/rest/security/acl/layers.json', json(dataRuleDocument(rules)), 'application/json');
      for (const one of rules) results.push({ ...actionOf('datarule', one.rule)!, ok: response.ok, status: response.status, message: response.message });
    } catch (error) {
      for (const one of rules) results.push({ ...actionOf('datarule', one.rule)!, ok: false, message: error instanceof Error ? error.message : String(error) });
    }
  }
  if (bundle.contact) await run(actionOf('contact', 'contact'), 'PUT', '/rest/settings/contact', json(contactDocument(bundle.contact)));
  return results;
}

/** 가져오기 창에서 저장소마다 보일 연결 정보 칸 — 대상 종류와 저장소 종류로. */
export function storeFields(store: BundleDataStore | BundleCoverageStore, target: ServerKindName): Array<keyof StoreSettings> {
  if (!('kind' in store)) return ['url'];
  if (store.kind === 'other') return [];
  if (store.kind === 'postgis') return target === 'tastegeo' ? ['secretReference', 'schema'] : ['host', 'port', 'database', 'schema', 'user', 'password'];
  return ['url'];
}
