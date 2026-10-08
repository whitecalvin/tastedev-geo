// 카탈로그 양식 — 워크스페이스 · 네임스페이스 · 저장소 · 피처 타입 · 커버리지 · 레이어 · 레이어 그룹을 JSON 대신 칸으로 고친다
// (components/resource-manager.tsx 의 「양식」 탭, JSON 은 「고급」 탭). 문서(REST JSON)가 원본이고, 양식은 그 안의 정해 둔
// 경로만 읽고 쓴다 — 양식에 없는 키는 그대로 남는다. 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

import { k } from '@/lib/i18n/format';
import type { ResourceId } from './resources';

export type FieldKind = 'text' | 'textarea' | 'boolean' | 'select' | 'list' | 'url' | 'srs' | 'style';

export type FieldSpec = {
  id: string;
  /** 문서 안 경로(['featureType', 'title']). */
  path: string[];
  label: string;
  kind: FieldKind;
  required?: boolean;
  /** 만들 때만 바꿀 수 있다(이름 · 원본 이름 등). */
  createOnly?: boolean;
  options?: string[];
  help?: string;
};

const NAME = /^[A-Za-z_][\w.-]{0,159}$/;

const name = (root: string): FieldSpec => ({ id: 'name', path: [root, 'name'], label: k('이름'), kind: 'text', required: true, createOnly: true });
const enabled = (root: string): FieldSpec => ({ id: 'enabled', path: [root, 'enabled'], label: k('켬'), kind: 'boolean' });
const describe = (root: string, abstractKey = 'abstract'): FieldSpec[] => [
  { id: 'title', path: [root, 'title'], label: k('제목'), kind: 'text' },
  { id: 'abstract', path: [root, abstractKey], label: k('요약'), kind: 'textarea' },
];
const keywords = (root: string): FieldSpec => ({ id: 'keywords', path: [root, 'keywords', 'string'], label: k('키워드'), kind: 'list', help: k('쉼표로 나눕니다.') });

export const RESOURCE_FORMS: Partial<Record<ResourceId, FieldSpec[]>> = {
  workspaces: [name('workspace'), { id: 'isolated', path: ['workspace', 'isolated'], label: k('격리'), kind: 'boolean', help: k('다른 워크스페이스의 서비스에서 이 워크스페이스 레이어를 숨깁니다(GeoServer).') }],
  namespaces: [
    { id: 'prefix', path: ['namespace', 'prefix'], label: k('접두어'), kind: 'text', required: true, createOnly: true },
    { id: 'uri', path: ['namespace', 'uri'], label: 'URI', kind: 'url', required: true },
  ],
  datastores: [
    name('dataStore'),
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
};

export type FormValues = Record<string, string | boolean>;

export function hasForm(resource: ResourceId): boolean {
  return Boolean(RESOURCE_FORMS[resource]);
}

function read(document: unknown, path: string[]): unknown {
  let value: unknown = document;
  for (const key of path) value = value && typeof value === 'object' ? (value as Record<string, unknown>)[key] : undefined;
  return value;
}

/** 문서에서 양식 값을 읽는다(없는 칸은 빈 글 · false). */
export function formValues(resource: ResourceId, document: unknown): FormValues {
  const values: FormValues = {};
  for (const field of RESOURCE_FORMS[resource] ?? []) {
    const raw = read(document, field.path);
    if (field.kind === 'boolean') values[field.id] = raw === true || raw === 'true';
    else if (field.kind === 'list') values[field.id] = (Array.isArray(raw) ? raw : raw === undefined || raw === null ? [] : [raw]).map(String).join(', ');
    else values[field.id] = raw === undefined || raw === null ? '' : String(raw);
  }
  return values;
}

/** 양식 값을 문서에 쓴다 — 문서의 다른 키는 그대로, 빈 선택 칸은 지운다. 새 문서를 돌려준다. */
export function applyForm(resource: ResourceId, document: unknown, values: FormValues): Record<string, unknown> {
  const next = structuredClone(document && typeof document === 'object' ? document : {}) as Record<string, unknown>;
  for (const field of RESOURCE_FORMS[resource] ?? []) {
    if (!(field.id in values)) continue;
    const raw = values[field.id];
    let value: unknown;
    if (field.kind === 'boolean') value = raw === true;
    else if (field.kind === 'list') value = String(raw).split(',').map((one) => one.trim()).filter(Boolean);
    else value = String(raw).trim();
    const empty = value === '' || (Array.isArray(value) && value.length === 0);
    let holder = next;
    for (const key of field.path.slice(0, -1)) {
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
  return next;
}

/** 칸 검사 — 틀리면 「칸 이름: 까닭」 목록(원문 한국어, 화면이 번역). */
export function formProblems(resource: ResourceId, values: FormValues, mode: 'create' | 'edit'): Array<{ field: string; message: string }> {
  const problems: Array<{ field: string; message: string }> = [];
  for (const field of RESOURCE_FORMS[resource] ?? []) {
    const raw = values[field.id];
    const text = typeof raw === 'string' ? raw.trim() : '';
    if (field.kind === 'boolean') continue;
    if (field.required && !text && !(field.createOnly && mode === 'edit')) { problems.push({ field: field.id, message: k('값이 필요합니다.') }); continue; }
    if (!text) continue;
    if ((field.id === 'name' || field.id === 'prefix') && mode === 'create' && !NAME.test(text)) problems.push({ field: field.id, message: k('영문 · 숫자 · _ · . · - 만, 첫 글자는 영문이나 _ 로(160자까지).') });
    if (field.kind === 'url' && !/^[a-z][a-z0-9+.-]*:\S+$/i.test(text)) problems.push({ field: field.id, message: k('주소 꼴이 아닙니다(예: https://example.com/ns).') });
    if (field.kind === 'srs' && !/^(EPSG|CRS|urn:ogc:def:crs:EPSG::?)[:\d]/i.test(text)) problems.push({ field: field.id, message: k('좌표계는 EPSG:번호 꼴입니다.') });
    if (field.kind === 'select' && field.options && !field.options.includes(text)) problems.push({ field: field.id, message: k('목록에 있는 값을 고르세요.') });
  }
  return problems;
}
