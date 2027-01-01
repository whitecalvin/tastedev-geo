// 카탈로그 양식 — 워크스페이스 · 네임스페이스 · 저장소 · 피처 타입 · 커버리지 · 레이어 · 레이어 그룹을 JSON 대신 칸으로 고친다
// (components/resource-manager.tsx 의 「양식」 탭, JSON 은 「고급」 탭). 문서(REST JSON)가 원본이고, 양식은 그 안의 정해 둔
// 경로만 읽고 쓴다 — 양식에 없는 키는 그대로 남는다. 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

import { CATALOG_NAME, IDENTIFIER } from '@/lib/tastegeo/names';
import { k } from '@/lib/i18n/format';
import type { ResourceId } from './resources';

export type FieldKind = 'text' | 'textarea' | 'boolean' | 'select' | 'list' | 'url' | 'srs' | 'style' | 'sql' | 'viewparams' | 'remote-layer';

/** 서버가 조회 응답에서 가린 값. */
export const REDACTED = '[redacted]';

export function supportsPrimaryKeyVisibility(kind: unknown): boolean {
  return typeof kind === 'string' && ['postgis', 'geopackage', 'file'].includes(kind.toLowerCase());
}

export function supportsFileDecoding(kind: unknown): boolean {
  return typeof kind === 'string' && ['shapefile', 'directory of spatial files (shapefiles)', 'file'].includes(kind.toLowerCase());
}

const hiddenNativeDecoding = (document: unknown) => typeof read(document, ['dataStore', 'connectionParameters', 'writable']) === 'boolean' && read(document, ['dataStore', 'connectionParameters', 'charset', 'string']) === undefined && read(document, ['dataStore', 'connectionParameters', 'timezone', 'string']) === undefined;

const isDecodingField = (id: string) => id === 'charset' || id === 'timezone';

export type FieldSpec = {
  id: string;
  /** 문서 안 경로(['featureType', 'title']). */
  path: string[];
  label: string;
  kind: FieldKind;
  required?: boolean;
  /** 만들 때만 바꿀 수 있다(이름 · 원본 이름 등). */
  createOnly?: boolean;
  /** 고칠 때만 보인다(만들 때는 서버가 정한다). */
  editOnly?: boolean;
  /** 서버가 값을 돌려주지 않는다 — 고칠 때 비우면 지금 값을 유지한다. */
  keptWhenBlank?: boolean;
  options?: string[];
  help?: string;
};


/** GeoServer 가 SQL 뷰를 담는 메타데이터 키와, 피처 타입 문서 안의 경로. 경로의 `entry@키` 는 metadata.entry 중 @key 가 그 키인 항목이다. */
export const VIRTUAL_TABLE_KEY = 'JDBC_VIRTUAL_TABLE';
const ENTRY = 'entry@';
const VIRTUAL_TABLE = ['featureType', 'metadata', `${ENTRY}${VIRTUAL_TABLE_KEY}`, 'virtualTable'];
/** 시간 · 높이 차원(GeoServer 의 time · elevation 메타데이터 항목). */
const dimension = (key: 'time' | 'elevation') => ['featureType', 'metadata', `${ENTRY}${key}`, 'dimensionInfo'];

export type ViewParameter = { name: string; defaultValue?: string; regexpValidator?: string };

/** 「이름 | 기본값 | 검사식」 줄들 ↔ 매개변수 목록. */
export function parseViewParameters(text: string): ViewParameter[] {
  return text.split('\n').map((line) => line.split('|').map((part) => part.trim())).filter(([name]) => name).map(([name, defaultValue, regexpValidator]) => ({
    name,
    ...(defaultValue ? { defaultValue } : {}),
    ...(regexpValidator ? { regexpValidator } : {}),
  }));
}
export function formatViewParameters(value: unknown): string {
  const list = Array.isArray(value) ? value : value && typeof value === 'object' ? [value] : [];
  return list.map((one) => {
    const parameter = one as Record<string, unknown>;
    const parts = [parameter.name, parameter.defaultValue, parameter.regexpValidator].map((part) => (part === undefined || part === null ? '' : String(part)));
    while (parts.length > 1 && !parts[parts.length - 1]) parts.pop();
    return parts.join(' | ');
  }).join('\n');
}

const name = (root: string): FieldSpec => ({ id: 'name', path: [root, 'name'], label: k('이름'), kind: 'text', required: true, createOnly: true });
const enabled = (root: string): FieldSpec => ({ id: 'enabled', path: [root, 'enabled'], label: k('켬'), kind: 'boolean' });
const describe = (root: string, abstractKey = 'abstract'): FieldSpec[] => [
  { id: 'title', path: [root, 'title'], label: k('제목'), kind: 'text' },
  { id: 'abstract', path: [root, abstractKey], label: k('요약'), kind: 'textarea' },
];
const keywords = (root: string): FieldSpec => ({ id: 'keywords', path: [root, 'keywords', 'string'], label: k('키워드'), kind: 'list', help: k('쉼표로 나눕니다.') });

const externalStore = (root: string, service: 'WMS' | 'WFS'): FieldSpec[] => [
  name(root),
  { id: 'url', path: [root, 'capabilitiesURL'], label: k('기능 문서 주소(GetCapabilities)'), kind: 'url', required: true, keptWhenBlank: true, help: service === 'WMS' ? k('HTTPS 주소. 외부 주소 허용 규칙에 먼저 등록해야 합니다. 저장하면 서버가 외부 서비스의 레이어를 모두 다시 게시하므로, 삭제하거나 이름을 바꾼 레이어도 원래대로 돌아옵니다. 수정할 때 비우면 현재 주소를 유지합니다.') : k('HTTPS 주소. 외부 주소 허용 규칙에 먼저 등록해야 합니다. 저장하면 서버가 외부 서비스의 피처 타입을 모두 다시 게시합니다. 수정할 때 비우면 현재 주소를 유지합니다.') },
  { id: 'credentialReference', path: [root, 'credentialReference'], label: k('인증 환경 변수 이름'), kind: 'text', help: k('인증이 필요한 서비스에만 씁니다. TASTEGEO 서버에 설정한 환경 변수의 이름이며, 그 값은 Basic 또는 Bearer로 시작하는 인증 헤더입니다. 수정할 때 비우면 현재 설정을 유지합니다.') },
];

export const RESOURCE_FORMS: Partial<Record<ResourceId, FieldSpec[]>> = {
  workspaces: [name('workspace'), { id: 'isolated', path: ['workspace', 'isolated'], label: k('격리'), kind: 'boolean', help: k('다른 워크스페이스의 서비스에서 이 워크스페이스 레이어를 숨깁니다(GeoServer).') }],
  namespaces: [
    { id: 'prefix', path: ['namespace', 'prefix'], label: k('접두어'), kind: 'text', required: true, createOnly: true },
    { id: 'uri', path: ['namespace', 'uri'], label: 'URI', kind: 'url', required: true },
  ],
  datastores: [
    name('dataStore'),
    { id: 'exposePrimaryKeys', path: ['dataStore', 'connectionParameters', 'exposePrimaryKeys'], label: k('기본키를 속성으로 표시'), kind: 'boolean' },
    { id: 'writable', path: ['dataStore', 'connectionParameters', 'writable'], label: k('파일 피처 편집 허용'), kind: 'boolean', help: k('준비된 파일과 외부 복구 세대가 일치해야 편집할 수 있습니다.') },
    { id: 'charset', path: ['dataStore', 'connectionParameters', 'charset', 'string'], label: k('Shapefile 문자셋'), kind: 'text', help: k('직접 고른 문자셋은 CPG보다 우선합니다.') },
    { id: 'timezone', path: ['dataStore', 'connectionParameters', 'timezone', 'string'], label: k('Shapefile 시간대'), kind: 'text', help: k('비우면 서버의 시스템 시간대를 사용합니다. 예: Asia/Seoul, UTC.') },
    { id: 'description', path: ['dataStore', 'description'], label: k('설명'), kind: 'text' },
    enabled('dataStore'),
    { id: 'type', path: ['dataStore', 'type'], label: k('종류'), kind: 'text', createOnly: true, help: k('연결 정보는 저장소 마법사나 고급(JSON) 탭에서 바꿉니다.') },
  ],
  'feature-types': [
    name('featureType'),
    { id: 'nativeName', path: ['featureType', 'nativeName'], label: k('원본 이름(표)'), kind: 'text', createOnly: true },
    ...describe('featureType'),
    { id: 'srs', path: ['featureType', 'srs'], label: k('좌표계'), kind: 'srs', help: k('예: EPSG:4326, EPSG:5186') },
    keywords('featureType'),
    enabled('featureType'),
    // SQL 뷰(GeoServer 가상 테이블) — PostGIS 저장소에서 표 대신 SELECT 로 레이어를 만든다. SQL 을 비우면 뷰가 빠진다.
    { id: 'viewName', path: [...VIRTUAL_TABLE, 'name'], label: k('SQL 뷰 이름'), kind: 'text', help: k('PostGIS 저장소에서 표 대신 SQL 로 레이어를 만들 때만 씁니다. 한글 · 영문 · 숫자 · _ 만.') },
    { id: 'viewSql', path: [...VIRTUAL_TABLE, 'sql'], label: k('SQL 뷰 질의'), kind: 'sql', help: k('SELECT 하나. %이름% 자리는 요청의 VIEWPARAMS(이름:값;…) 나 기본값으로 채웁니다.') },
    { id: 'viewKey', path: [...VIRTUAL_TABLE, 'keyColumn'], label: k('키 컬럼'), kind: 'text', help: k('값이 겹치지 않는 컬럼 — 비우면 행 번호를 씁니다.') },
    { id: 'viewGeometry', path: [...VIRTUAL_TABLE, 'geometry', 'name'], label: k('도형 컬럼'), kind: 'text' },
    { id: 'viewGeometryType', path: [...VIRTUAL_TABLE, 'geometry', 'type'], label: k('도형 종류'), kind: 'select', options: ['Geometry', 'Point', 'LineString', 'Polygon', 'MultiPoint', 'MultiLineString', 'MultiPolygon'] },
    { id: 'viewSrid', path: [...VIRTUAL_TABLE, 'geometry', 'srid'], label: 'SRID', kind: 'text', help: k('예: 4326 — 비우면 첫 행에서 읽습니다.') },
    { id: 'viewParameters', path: [...VIRTUAL_TABLE, 'parameter'], label: k('뷰 매개변수'), kind: 'viewparams', help: k('한 줄에 하나: 이름 | 기본값 | 검사식. 검사식을 비우면 영문 · 숫자 · 공백만 받습니다.') },
    // 시간 · 높이 차원 — WMS 요청의 TIME · ELEVATION 으로 피처를 거른다. 컬럼을 비우면 그 차원을 끈다.
    { id: 'timeAttribute', path: [...dimension('time'), 'attribute'], label: k('시간 컬럼'), kind: 'text', help: k('날짜 · 시각 값이 든 컬럼 — WMS 의 TIME 으로 거르고, 지정하지 않으면 가장 늦은 시각을 보입니다. 비우면 시간 차원을 끕니다.') },
    { id: 'timeEndAttribute', path: [...dimension('time'), 'endAttribute'], label: k('시간 끝 컬럼'), kind: 'text', help: k('피처마다 기간(시작~끝)이 있을 때만 씁니다.') },
    { id: 'elevationAttribute', path: [...dimension('elevation'), 'attribute'], label: k('높이 컬럼'), kind: 'text', help: k('숫자 컬럼 — WMS 의 ELEVATION 으로 거르고, 지정하지 않으면 가장 낮은 값을 보입니다. 비우면 높이 차원을 끕니다.') },
  ],
  'coverage-stores': [
    name('coverageStore'),
    { id: 'description', path: ['coverageStore', 'description'], label: k('설명'), kind: 'text' },
    { id: 'type', path: ['coverageStore', 'type'], label: k('종류'), kind: 'select', options: ['GeoTIFF', 'ImageMosaic', 'WorldImage', 'ArcGrid'] },
    { id: 'url', path: ['coverageStore', 'url'], label: k('파일 주소'), kind: 'text', required: true, help: k('data_dir 안의 상대 경로 — 예: file:data/elevation.tif') },
    enabled('coverageStore'),
  ],
  coverages: [
    name('coverage'),
    { id: 'nativeName', path: ['coverage', 'nativeName'], label: k('원본 이름'), kind: 'text', createOnly: true },
    ...describe('coverage'),
    { id: 'srs', path: ['coverage', 'srs'], label: k('좌표계'), kind: 'srs' },
    keywords('coverage'),
    enabled('coverage'),
  ],
  layers: [
    { id: 'defaultStyle', path: ['layer', 'defaultStyle', 'name'], label: k('기본 스타일'), kind: 'style', required: true },
    { id: 'queryable', path: ['layer', 'queryable'], label: k('조회 가능(GetFeatureInfo)'), kind: 'boolean' },
    { id: 'opaque', path: ['layer', 'opaque'], label: k('불투명'), kind: 'boolean' },
    enabled('layer'),
  ],
  'layer-groups': [
    name('layerGroup'),
    { id: 'title', path: ['layerGroup', 'title'], label: k('제목'), kind: 'text' },
    { id: 'abstract', path: ['layerGroup', 'abstractTxt'], label: k('요약'), kind: 'textarea' },
    { id: 'mode', path: ['layerGroup', 'mode'], label: k('모드'), kind: 'select', options: ['SINGLE', 'NAMED', 'CONTAINER', 'EO'], help: k('TASTEGEO 는 SINGLE · NAMED 만 그립니다. 구성원은 트리에서 끌어 놓아 바꿉니다.') },
  ],
  'global-layer-groups': [
    name('layerGroup'),
    { id: 'title', path: ['layerGroup', 'title'], label: k('제목'), kind: 'text' },
    { id: 'abstract', path: ['layerGroup', 'abstractTxt'], label: k('요약'), kind: 'textarea' },
    { id: 'mode', path: ['layerGroup', 'mode'], label: k('모드'), kind: 'select', options: ['SINGLE', 'NAMED', 'CONTAINER', 'EO'], help: k('TASTEGEO 는 SINGLE · NAMED 만 그립니다. 구성원은 JSON 편집에서 ws:레이어 이름으로 바꿉니다.') },
  ],
  'wms-stores': externalStore('wmsStore', 'WMS'),
  'wfs-stores': externalStore('wfsStore', 'WFS'),
  'wms-layers': [
    name('wmsLayer'),
    { id: 'nativeName', path: ['wmsLayer', 'nativeName'], label: k('외부 레이어 이름'), kind: 'remote-layer', required: true, help: k('외부 서비스에서 쓰는 레이어 이름. 목록에는 아직 게시하지 않은 레이어가 나옵니다.') },
    { id: 'srs', path: ['wmsLayer', 'srs'], label: k('좌표계'), kind: 'srs', required: true, help: k('외부 서비스가 지원하는 좌표계여야 합니다. 예: EPSG:4326, EPSG:3857') },
    { ...enabled('wmsLayer'), editOnly: true },
  ],
  'url-checks': [
    name('regexUrlCheck'),
    { id: 'description', path: ['regexUrlCheck', 'description'], label: k('설명'), kind: 'text' },
    { id: 'regex', path: ['regexUrlCheck', 'regex'], label: k('허용할 주소(정규식)'), kind: 'text', required: true, help: k('주소 전체와 일치해야 합니다. 마침표는 \\.으로 씁니다. 예: https://maps\\.example\\.com/.*') },
    enabled('regexUrlCheck'),
  ],
};

export type FormValues = Record<string, string | boolean>;

export function hasForm(resource: ResourceId): boolean {
  return Boolean(RESOURCE_FORMS[resource]);
}

/** 메타데이터 entry 는 객체 하나이거나 목록. */
function entriesOf(value: unknown): Array<Record<string, unknown>> {
  const list = Array.isArray(value) ? value : value && typeof value === 'object' ? [value] : [];
  return list.filter((one): one is Record<string, unknown> => Boolean(one) && typeof one === 'object');
}

/** @key 가 key 인 항목(@key 가 없는 SQL 뷰 항목도 SQL 뷰로 본다). */
function pick(value: unknown, key: string): Record<string, unknown> | undefined {
  return entriesOf(value).find((one) => (one['@key'] ?? ('virtualTable' in one ? VIRTUAL_TABLE_KEY : undefined)) === key);
}

function read(document: unknown, path: string[]): unknown {
  let value: unknown = document;
  for (const key of path) {
    const holder = value && typeof value === 'object' ? (value as Record<string, unknown>) : undefined;
    value = key.startsWith(ENTRY) ? pick(holder?.entry, key.slice(ENTRY.length)) : holder?.[key];
  }
  return value;
}

/** 시간 · 높이 항목 — 컬럼이 비면 끈 상태(enabled false)로 보내 서버가 차원을 지우게 한다. */
function settleDimensions(document: Record<string, unknown>) {
  const metadata = (document.featureType as Record<string, unknown> | undefined)?.metadata as Record<string, unknown> | undefined;
  if (!metadata || typeof metadata !== 'object') return;
  for (const one of entriesOf(metadata.entry)) {
    if (one['@key'] !== 'time' && one['@key'] !== 'elevation') continue;
    const info = (one.dimensionInfo && typeof one.dimensionInfo === 'object' ? one.dimensionInfo : {}) as Record<string, unknown>;
    if (!String(info.attribute ?? '').trim()) one.dimensionInfo = { enabled: false };
    else one.dimensionInfo = { presentation: 'LIST', ...info, enabled: true };
  }
}

/** SQL 이 비면 SQL 뷰 항목을 지우고, 있으면 @key 를 붙인다. */
function settleVirtualTable(document: Record<string, unknown>) {
  const metadata = (document.featureType as Record<string, unknown> | undefined)?.metadata as Record<string, unknown> | undefined;
  if (!metadata || typeof metadata !== 'object') return;
  const entries = Array.isArray(metadata.entry) ? metadata.entry as Array<Record<string, unknown>> : metadata.entry ? [metadata.entry as Record<string, unknown>] : [];
  const index = entries.findIndex((one) => one && typeof one === 'object' && ('virtualTable' in one));
  if (index < 0) return;
  const table = entries[index].virtualTable as Record<string, unknown> | undefined;
  if (!table || !String(table.sql ?? '').trim()) entries.splice(index, 1);
  else {
    entries[index]['@key'] = VIRTUAL_TABLE_KEY;
    const geometry = table.geometry as Record<string, unknown> | undefined;
    if (geometry && !geometry.name) delete table.geometry;
    else if (geometry && /^\d+$/.test(String(geometry.srid ?? ''))) geometry.srid = Number(geometry.srid);
  }
  if (entries.length === 0) delete metadata.entry;
  else metadata.entry = Array.isArray(metadata.entry) ? entries : entries[0];
  if (Object.keys(metadata).length === 0) delete (document.featureType as Record<string, unknown>).metadata;
}

/** 문서에서 양식 값을 읽는다(없는 칸은 빈 글 · false). */
export function formValues(resource: ResourceId, document: unknown): FormValues {
  const values: FormValues = {};
  for (const field of RESOURCE_FORMS[resource] ?? []) {
    if (resource === 'datastores' && field.id === 'writable' && typeof read(document, field.path) !== 'boolean') continue;
    if (resource === 'datastores' && isDecodingField(field.id) && hiddenNativeDecoding(document)) continue;
    const raw = resource === 'datastores' && field.id === 'exposePrimaryKeys'
      ? read(document, field.path) ?? read(document, ['dataStore', 'connectionParameters', `${ENTRY}Expose primary keys`, '$'])
      : resource === 'datastores' && isDecodingField(field.id)
        ? read(document, field.path) ?? read(document, ['dataStore', 'connectionParameters', `${ENTRY}${field.id}`, '$'])
        : read(document, field.path);
    if (field.kind === 'boolean') values[field.id] = raw === true || raw === 'true';
    else if (field.kind === 'list') values[field.id] = (Array.isArray(raw) ? raw : raw === undefined || raw === null ? [] : [raw]).map(String).join(', ');
    else if (field.kind === 'viewparams') values[field.id] = formatViewParameters(raw);
    else values[field.id] = raw === undefined || raw === null || (field.keptWhenBlank && raw === REDACTED) ? '' : String(raw);
  }
  return values;
}

/** 양식 값을 문서에 쓴다 — 문서의 다른 키는 그대로, 빈 선택 칸은 지운다. 새 문서를 돌려준다. */
export function applyForm(resource: ResourceId, document: unknown, values: FormValues): Record<string, unknown> {
  const next = structuredClone(document && typeof document === 'object' ? document : {}) as Record<string, unknown>;
  const previous = resource === 'datastores' ? formValues(resource, document) : {};
  for (const field of RESOURCE_FORMS[resource] ?? []) {
    if (!(field.id in values)) continue;
    if (resource === 'datastores' && field.id === 'writable' && typeof read(document, field.path) !== 'boolean') continue;
    if (resource === 'datastores' && isDecodingField(field.id)) {
      if (hiddenNativeDecoding(document)) continue;
      if (!supportsFileDecoding(values.type ?? read(document, ['dataStore', 'type']))) continue;
      const value = String(values[field.id]).trim();
      if (value === previous[field.id]) continue;
      const parameters = read(next, ['dataStore', 'connectionParameters']);
      if (parameters && typeof parameters === 'object' && 'entry' in parameters) {
        const holder = parameters as Record<string, unknown>;
        const existing = pick(holder.entry, field.id);
        if (existing) existing.$ = value;
        else holder.entry = [...entriesOf(holder.entry), { '@key': field.id, $: value }];
      } else {
        const store = (next.dataStore ??= {}) as Record<string, unknown>;
        const holder = (parameters ?? {}) as Record<string, unknown>;
        holder[field.id] = { string: value };
        store.connectionParameters = holder;
      }
      continue;
    }
    if (resource === 'datastores' && field.id === 'exposePrimaryKeys' && !supportsPrimaryKeyVisibility(values.type ?? read(document, ['dataStore', 'type']))) continue;
    const raw = values[field.id];
    if (resource === 'datastores' && field.id === 'exposePrimaryKeys') {
      const parameters = read(next, ['dataStore', 'connectionParameters']);
      if (parameters && typeof parameters === 'object' && 'entry' in parameters) {
        const holder = parameters as Record<string, unknown>;
        const entries = entriesOf(holder.entry);
        const existing = pick(holder.entry, 'Expose primary keys');
        if (existing) existing.$ = String(raw === true);
        else holder.entry = [...entries, { '@key': 'Expose primary keys', $: String(raw === true) }];
        continue;
      }
    }
    let value: unknown;
    if (field.kind === 'boolean') value = raw === true;
    else if (field.kind === 'list') value = String(raw).split(',').map((one) => one.trim()).filter(Boolean);
    else if (field.kind === 'viewparams') value = parseViewParameters(String(raw));
    else value = String(raw).trim();
    const empty = value === '' || (Array.isArray(value) && value.length === 0);
    let holder = next;
    for (const key of field.path.slice(0, -1)) {
      // entry@키 — metadata.entry 의 그 항목(없으면 새로 붙인다).
      if (key.startsWith(ENTRY)) {
        const entryKey = key.slice(ENTRY.length);
        let found = pick(holder.entry, entryKey);
        if (!found) {
          if (empty) { holder = {}; break; }
          found = { '@key': entryKey };
          const list = [...entriesOf(holder.entry), found];
          holder.entry = list.length === 1 ? found : list;
        }
        holder = found;
        continue;
      }
      if (!holder[key] || typeof holder[key] !== 'object') {
        if (empty) { holder = {}; break; }
        holder[key] = {};
      }
      holder = holder[key] as Record<string, unknown>;
    }
    const last = field.path[field.path.length - 1];
    if (empty && field.kind !== 'boolean') delete holder[last];
    else holder[last] = value;
  }
  if (resource === 'feature-types') {
    settleVirtualTable(next);
    settleDimensions(next);
  }
  return next;
}

/** 양식 값에서 SQL 뷰 정의(virtualTable)만 꺼낸다 — SQL 미리 실행에 보낸다. SQL 이 비면 null. */
export function sqlViewOf(values: FormValues): Record<string, unknown> | null {
  const document = applyForm('feature-types', {}, values) as { featureType?: { metadata?: { entry?: unknown } } };
  const entry = pick(document.featureType?.metadata?.entry, VIRTUAL_TABLE_KEY) as { virtualTable?: Record<string, unknown> } | undefined;
  return entry?.virtualTable && String(entry.virtualTable.sql ?? '').trim() ? entry.virtualTable : null;
}

/** 칸 검사 — 틀리면 「칸 이름: 까닭」 목록(원문 한국어, 화면이 번역). */
export function formProblems(resource: ResourceId, values: FormValues, mode: 'create' | 'edit'): Array<{ field: string; message: string }> {
  const problems: Array<{ field: string; message: string }> = [];
  for (const field of RESOURCE_FORMS[resource] ?? []) {
    const raw = values[field.id];
    const text = typeof raw === 'string' ? raw.trim() : '';
    if (resource === 'datastores' && field.id === 'timezone' && supportsFileDecoding(values.type) && typeof raw === 'string' && (text.length > 128 || /[\u0000-\u001f\u007f-\u009f]/.test(raw))) problems.push({ field: field.id, message: k('시간대는 제어 문자 없이 128자 이내로 넣으세요.') });
    if (resource === 'datastores' && field.id === 'writable' && field.id in values && typeof raw !== 'boolean') problems.push({ field: field.id, message: k('요청이 올바르지 않습니다.') });
    if (field.kind === 'boolean') continue;
    if (field.required && !text && !((field.createOnly || field.keptWhenBlank) && mode === 'edit')) { problems.push({ field: field.id, message: k('값이 필요합니다.') }); continue; }
    if (!text) continue;
    if ((field.id === 'name' || field.id === 'prefix') && mode === 'create' && !CATALOG_NAME.test(text)) problems.push({ field: field.id, message: k('한글 · 영문 · 숫자 · _ · . · - 만, 첫 글자는 한글 · 영문이나 _ 로(160자까지).') });
    if (field.kind === 'url' && !/^[a-z][a-z0-9+.-]*:\S+$/i.test(text)) problems.push({ field: field.id, message: k('주소 꼴이 아닙니다(예: https://example.com/ns).') });
    if (field.kind === 'srs' && !/^(EPSG|CRS|urn:ogc:def:crs:EPSG::?)[:\d]/i.test(text)) problems.push({ field: field.id, message: k('좌표계는 EPSG:번호 꼴입니다.') });
    if (field.kind === 'select' && field.options && !field.options.includes(text)) problems.push({ field: field.id, message: k('목록에 있는 값을 고르세요.') });
    if (['viewName', 'viewKey', 'viewGeometry', 'timeAttribute', 'timeEndAttribute', 'elevationAttribute'].includes(field.id) && !IDENTIFIER.test(text)) problems.push({ field: field.id, message: k('한글 · 영문 · 숫자 · _ 만, 첫 글자는 한글 · 영문이나 _ 로(63자까지).') });
    if (field.id === 'viewSrid' && !/^\d{1,9}$/.test(text)) problems.push({ field: field.id, message: k('SRID 는 숫자입니다.') });
    if (field.kind === 'viewparams' && parseViewParameters(text).some((one) => !IDENTIFIER.test(one.name))) problems.push({ field: field.id, message: k('매개변수 이름은 한글 · 영문 · 숫자 · _ 만 씁니다.') });
  }
  // SQL 뷰는 이름과 질의가 함께 있어야 한다.
  if (resource === 'feature-types') {
    const viewName = String(values.viewName ?? '').trim();
    const viewSql = String(values.viewSql ?? '').trim();
    if (viewSql && !viewName) problems.push({ field: 'viewName', message: k('SQL 뷰 이름이 필요합니다.') });
    if (viewName && !viewSql) problems.push({ field: 'viewSql', message: k('SQL 뷰 질의가 필요합니다.') });
    if (String(values.timeEndAttribute ?? '').trim() && !String(values.timeAttribute ?? '').trim()) problems.push({ field: 'timeAttribute', message: k('시간 끝 컬럼은 시간 컬럼과 함께 씁니다.') });
  }
  return problems;
}
