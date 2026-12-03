// 피처 편집(WFS-T) — 레이어 상세 지도에서 고친 속성 · 도형을 대기 목록에 모았다가 WFS 2.0 Transaction 하나로 저장한다.
// 스키마는 DescribeFeatureType(XSD)에서, 피처는 GetFeature(GeoJSON, EPSG:3857)에서 읽는다. 도형은 지도 좌표계(EPSG:3857)로
// 보내고 서버가 레이어 좌표계로 바꾼다. 브라우저 · 서버 모두에서 쓰므로 DOM 이나 node 모듈을 쓰지 않는다.

import { LAYER_NAME } from '@/lib/tastegeo/names';
import { k, kf } from '@/lib/i18n/format';

export const EDIT_SRS = 'EPSG:3857';
/** 지도 범위에서 편집용으로 읽는 피처 수 상한. */
export const EDIT_FEATURE_LIMIT = 500;
const UNDO_LIMIT = 50;

export type FieldType = 'string' | 'integer' | 'number' | 'decimal' | 'boolean' | 'date' | 'dateTime' | 'binary';
export type FeatureField = { name: string; type: FieldType; nillable: boolean; required: boolean; generated?: boolean; immutable?: boolean };
export type GeometryKind = 'Point' | 'LineString' | 'Polygon' | 'MultiPoint' | 'MultiLineString' | 'MultiPolygon' | 'Geometry';
export type FeatureSchema = { namespace: string; typeName: string; geometry: { name: string; kind: GeometryKind } | null; fields: FeatureField[] };

export type Geometry = { type: string; coordinates: unknown };
export type EditFeature = { id: string; geometry: Geometry | null; properties: Record<string, unknown> };
export type Change =
  | { kind: 'insert'; id: string; geometry: Geometry | null; properties: Record<string, unknown> }
  | { kind: 'update'; id: string; geometry?: Geometry | null; properties?: Record<string, unknown>; original: EditFeature }
  | { kind: 'delete'; id: string; original: EditFeature };
export type EditState = { changes: Change[]; undo: Change[][]; nextId: number };
export const EMPTY_EDIT_STATE: EditState = { changes: [], undo: [], nextId: 1 };

// ── 스키마(DescribeFeatureType XSD) ─────────────────────────────────────────────────────────────

function attributesOf(tag: string): Record<string, string> {
  const found: Record<string, string> = {};
  for (const match of tag.matchAll(/([\p{L}\p{N}_:.-]+)\s*=\s*"([^"]*)"/gu)) found[match[1]] = match[2];
  return found;
}

function geometryKind(type: string): GeometryKind {
  const local = type.split(':').pop() ?? type;
  if (/^MultiPoint/.test(local)) return 'MultiPoint';
  if (/^(MultiCurve|MultiLineString)/.test(local)) return 'MultiLineString';
  if (/^(MultiSurface|MultiPolygon)/.test(local)) return 'MultiPolygon';
  if (/^Point/.test(local)) return 'Point';
  if (/^(Curve|LineString)/.test(local)) return 'LineString';
  if (/^(Surface|Polygon)/.test(local)) return 'Polygon';
  return 'Geometry';
}

function fieldType(type: string): FieldType | null {
  const local = (type.split(':').pop() ?? type).toLowerCase();
  if (['int', 'integer', 'long', 'short', 'byte', 'unsignedint', 'unsignedlong', 'unsignedshort', 'nonnegativeinteger', 'positiveinteger'].includes(local)) return 'integer';
  if (['double', 'float'].includes(local)) return 'number';
  if (local === 'decimal') return 'decimal';
  if (local === 'boolean') return 'boolean';
  if (local === 'date') return 'date';
  if (local === 'datetime') return 'dateTime';
  if (local === 'base64binary') return 'binary';
  if (local === 'string' || local === 'anyuri' || local === 'time') return 'string';
  return null;
}

/** DescribeFeatureType 의 XSD 에서 피처 타입 하나의 속성 · 도형 칸을 읽는다. 타입이 없으면 null. */
export function parseFeatureSchema(xsd: string, typeName: string): FeatureSchema | null {
  const local = typeName.split(':').pop() ?? typeName;
  const root = xsd.match(/<(?:\w+:)?schema\b[^>]*>/)?.[0] ?? '';
  const namespace = attributesOf(root).targetNamespace ?? '';
  // 피처 요소가 가리키는 complexType(보통 「이름Type」).
  const element = [...xsd.matchAll(/<(?:\w+:)?element\b[^>]*>/g)].map((match) => attributesOf(match[0])).find((one) => one.name === local && one.substitutionGroup);
  const complexName = element?.type?.split(':').pop() ?? `${local}Type`;
  const escaped = complexName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const block = xsd.match(new RegExp(`<(\\w+:)?complexType\\b[^>]*name="${escaped}"[^>]*>([\\s\\S]*?)</\\1?complexType>`))?.[2];
  if (block === undefined) return null;
  let geometry: FeatureSchema['geometry'] = null;
  const fields: FeatureField[] = [];
  for (const match of block.matchAll(/<(?:\w+:)?element\b[^>]*>/g)) {
    const attributes = attributesOf(match[0]);
    const name = attributes.name;
    const type = attributes.type ?? '';
    if (!name) continue;
    if (/^gml:/i.test(type) || /PropertyType$/.test(type)) {
      if (!geometry) geometry = { name, kind: geometryKind(type) };
      continue;
    }
    const kind = fieldType(type) ?? 'string';
    const nillable = attributes.nillable === 'true';
    const tail = block.slice((match.index ?? 0) + match[0].length);
    const annotation = !match[0].endsWith('/>') ? /^\s*<(?:\w+:)?annotation>([\s\S]*?)<\/(?:\w+:)?annotation>/.exec(tail)?.[1] ?? '' : '';
    const appInfo = [...annotation.matchAll(/<(?:\w+:)?appinfo\b[^>]*>([^<]*)<\/(?:\w+:)?appinfo>/g)];
    const generated = appInfo.some((one) => attributesOf(one[0]).source === 'urn:tastegeo:attribute-write-mode' && ['GeneratedAlways', 'GeneratedOnInsert'].includes(one[1].trim()));
    const immutable = appInfo.some((one) => attributesOf(one[0]).source === 'urn:tastegeo:attribute-identity' && one[1].trim() === 'PrimaryKey');
    fields.push({ name, type: kind, nillable, required: attributes.minOccurs !== '0' && !nillable, ...(generated ? { generated: true } : {}), ...(immutable ? { immutable: true } : {}) });
  }
  // Native describes real inherited datastore columns in XSD appinfo. Do not
  // invent optional GML base fields for every layer, or drop identity protection
  // merely because a column no longer has a local xsd:element declaration.
  for (const info of block.matchAll(/<(?:\w+:)?appinfo\b([^>]*)>([\s\S]*?)<\/(?:\w+:)?appinfo>/g)) {
    if (attributesOf(info[1]).source !== 'urn:tastegeo:inherited-attributes') continue;
    const entry = /^\s*<(\w+):attribute\b([^>]*?)\/>\s*$/.exec(info[2]);
    if (!entry) return null;
    const descriptor = attributesOf(entry[2]);
    if (descriptor[`xmlns:${entry[1]}`] !== 'urn:tastegeo:attribute-schema'
      || descriptor.name !== 'name' || descriptor.type !== 'xsd:string'
      || !['true', 'false'].includes(descriptor.nillable)
      || !['0', '1'].includes(descriptor.minOccurs)
      || !['Required', 'Defaulted', 'GeneratedAlways', 'GeneratedOnInsert'].includes(descriptor.writeMode)
      || !['None', 'PrimaryKey'].includes(descriptor.identity)
      || fields.some((field) => field.name === descriptor.name)) return null;
    const generated = ['GeneratedAlways', 'GeneratedOnInsert'].includes(descriptor.writeMode);
    const immutable = descriptor.identity === 'PrimaryKey';
    if (immutable && !generated) return null;
    const nillable = descriptor.nillable === 'true';
    fields.unshift({ name: descriptor.name, type: 'string', nillable,
      required: descriptor.minOccurs !== '0' && !nillable,
      ...(generated ? { generated: true } : {}), ...(immutable ? { immutable: true } : {}) });
  }
  return { namespace, typeName: local, geometry, fields };
}

// ── 대기 목록 ──────────────────────────────────────────────────────────────────────────────────

function push(state: EditState, changes: Change[]): EditState {
  return { ...state, changes, undo: [...state.undo, state.changes].slice(-UNDO_LIMIT) };
}

/** 새 피처 번호(저장 전 임시 ID). */
export function newFeatureId(state: EditState): { id: string; state: EditState } {
  return { id: `new-${state.nextId}`, state: { ...state, nextId: state.nextId + 1 } };
}

/** 변경 하나를 대기 목록에 더한다 — 같은 피처의 변경은 하나로 합친다(새 피처를 지우면 목록에서 빠진다). */
export function withChange(state: EditState, change: Change): EditState {
  const index = state.changes.findIndex((one) => one.id === change.id);
  const existing = index >= 0 ? state.changes[index] : undefined;
  const replace = (next: Change | null) => {
    const changes = [...state.changes];
    if (next) changes.splice(index, 1, next); else changes.splice(index, 1);
    return push(state, changes);
  };
  if (!existing) return change.kind === 'update' && change.geometry === undefined && !change.properties ? state : push(state, [...state.changes, change]);
  if (change.kind === 'delete') return replace(existing.kind === 'insert' ? null : { kind: 'delete', id: change.id, original: existing.original });
  if (change.kind === 'update') {
    if (existing.kind === 'delete') return state;
    if (existing.kind === 'insert') {
      return replace({ ...existing, geometry: change.geometry === undefined ? existing.geometry : change.geometry, properties: { ...existing.properties, ...change.properties } });
    }
    return replace({
      ...existing,
      ...(change.geometry !== undefined ? { geometry: change.geometry } : {}),
      ...(change.properties || existing.properties ? { properties: { ...existing.properties, ...change.properties } } : {}),
    });
  }
  return push(state, [...state.changes, change]);
}

export function undoChange(state: EditState): EditState {
  if (!state.undo.length) return state;
  return { ...state, changes: state.undo[state.undo.length - 1], undo: state.undo.slice(0, -1) };
}

/** 한 피처의 변경을 버린다. */
export function revertChange(state: EditState, id: string): EditState {
  return state.changes.some((one) => one.id === id) ? push(state, state.changes.filter((one) => one.id !== id)) : state;
}

/** 읽은 피처에 대기 변경을 입혀 지도와 속성 칸에 보일 피처를 만든다. */
export function applyChanges(features: EditFeature[], changes: Change[]): EditFeature[] {
  const byId = new Map(changes.map((one) => [one.id, one]));
  const shown: EditFeature[] = [];
  for (const feature of features) {
    const change = byId.get(feature.id);
    if (change?.kind === 'delete') continue;
    if (change?.kind === 'update') {
      shown.push({ id: feature.id, geometry: change.geometry === undefined ? feature.geometry : change.geometry, properties: { ...feature.properties, ...change.properties } });
    } else shown.push(feature);
  }
  for (const change of changes) if (change.kind === 'insert') shown.push({ id: change.id, geometry: change.geometry, properties: change.properties });
  // 지금 범위에서 읽지 않았어도 고친 피처는 보인다.
  const loaded = new Set(features.map((one) => one.id));
  for (const change of changes) {
    if (change.kind === 'update' && !loaded.has(change.id)) {
      shown.push({ id: change.id, geometry: change.geometry === undefined ? change.original.geometry : change.geometry, properties: { ...change.original.properties, ...change.properties } });
    }
  }
  return shown;
}

/** Read feature JSON without rounding numeric attributes. Geometry coordinates
 * remain numbers for map libraries; exact attributes use their original text. */
export function parseFeatureJson(source: string, schema?: FeatureSchema): unknown {
  const decimalFields = new Set(schema?.fields.filter((field) => field.type === 'decimal').map((field) => field.name));
  const signature = (token: string): string => {
    const match = /^(-?)(\d+)(?:\.(\d+))?(?:[eE]([+-]?\d+))?$/.exec(token)!;
    let digits = (match[2] + (match[3] ?? '')).replace(/^0+/, '');
    if (!digits) return '0';
    const trailing = /0*$/.exec(digits)![0].length;
    digits = digits.slice(0, digits.length - trailing);
    const exponent = BigInt(match[4] ?? '0') - BigInt(match[3]?.length ?? 0) + BigInt(trailing);
    return `${match[1]}${digits}e${exponent}`;
  };
  let previous: { token: string; end: number } | undefined;
  return JSON.parse(source.replace(/"(?:\\.|[^"\\])*"|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?/g, (token, offset: number) => {
    const property = !token.startsWith('"') && previous?.token.startsWith('"')
      && /^\s*:\s*$/.test(source.slice(previous.end, offset));
    const decimalProperty = property && decimalFields.has(JSON.parse(previous!.token) as string);
    previous = { token, end: offset + token.length };
    if (!property) return token;
    const numeric = Number(token);
    if (decimalProperty || !Number.isFinite(numeric)
      || (/^-?\d+$/.test(token) && !Number.isSafeInteger(numeric))
      || signature(token) !== signature(String(numeric))) return JSON.stringify(token);
    return token;
  })) as unknown;
}

/** GeoJSON FeatureCollection → 편집 피처(ID 없는 피처는 고칠 수 없으므로 뺀다). */
export function parseEditFeatures(value: unknown, schema?: FeatureSchema): EditFeature[] {
  const decimalFields = new Set(schema?.fields.filter((field) => field.type === 'decimal').map((field) => field.name));
  const raw = typeof value === 'string';
  if (typeof value === 'string') {
    value = parseFeatureJson(value, schema);
  }
  const features = (value as { features?: unknown })?.features;
  if (!Array.isArray(features)) return [];
  return features.flatMap((one) => {
    const feature = one as { id?: unknown; geometry?: unknown; properties?: unknown };
    if (typeof feature.id !== 'string' && typeof feature.id !== 'number') return [];
    if (typeof feature.id === 'number' && !Number.isSafeInteger(feature.id)) return [];
    const geometry = feature.geometry && typeof feature.geometry === 'object' && typeof (feature.geometry as Geometry).type === 'string' ? feature.geometry as Geometry : null;
    const properties = feature.properties && typeof feature.properties === 'object' ? { ...(feature.properties as Record<string, unknown>) } : {};
    // A pre-parsed decimal may already have lost precision. All product callers
    // supply raw response text and the current schema; do not reconstruct it.
    if (!raw && [...decimalFields].some((name) => typeof properties[name] === 'number')) throw new Error('Decimal properties require raw JSON');
    return [{ id: String(feature.id), geometry, properties }];
  });
}

// ── 값 검사 ────────────────────────────────────────────────────────────────────────────────────

/** 입력 칸의 글자 → 저장할 값(빈 칸은 null). */
export function fieldValue(field: FeatureField, text: string): unknown {
  const value = text.trim();
  if (!value) return null;
  if (field.type === 'decimal') return value;
  if (field.type === 'integer' && /^[+-]?\d+$/.test(value) && !Number.isSafeInteger(Number(value))) return value.length <= 20 ? BigInt(value).toString() : value;
  if (field.type === 'integer' || field.type === 'number') return Number(value);
  if (field.type === 'boolean') return value === 'true' || value === '1';
  return text;
}

/** 값 하나의 문제(한국어 원문) — 맞으면 null. */
export function fieldProblem(field: FeatureField, value: unknown): string | null {
  if (value === null || value === undefined || value === '') return field.required ? kf('{0} 값이 필요합니다.', field.name) : null;
  const text = String(value);
  if (field.type === 'integer' && (!/^-?\d{1,19}$/.test(text)
    || (typeof value === 'number' && !Number.isSafeInteger(value))
    || BigInt(text) < BigInt('-9223372036854775808') || BigInt(text) > BigInt('9223372036854775807'))) return kf('{0} 은(는) 정수입니다.', field.name);
  if (field.type === 'number' && !Number.isFinite(Number(text))) return kf('{0} 은(는) 숫자입니다.', field.name);
  if (field.type === 'decimal' && (!validDecimalText(text) || (typeof value === 'number' && !Number.isSafeInteger(value)))) return kf('{0} 은(는) 숫자입니다.', field.name);
  if (field.type === 'boolean' && !['true', 'false', '1', '0'].includes(text)) return kf('{0} 은(는) true 나 false 입니다.', field.name);
  if (field.type === 'date' && !/^\d{4}-\d{2}-\d{2}$/.test(text)) return kf('{0} 은(는) 날짜(YYYY-MM-DD)입니다.', field.name);
  if (field.type === 'dateTime' && !/^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:?\d{2})?$/.test(text)) return kf('{0} 은(는) 날짜와 시각(YYYY-MM-DDTHH:MM:SS)입니다.', field.name);
  return null;
}

function validDecimalText(text: string): boolean {
  if (text.length > 147488 || !/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/.test(text)) return false;
  const exponent = Number(text.split(/[eE]/)[1] ?? 0);
  return Number.isSafeInteger(exponent) && exponent >= -16383 && exponent <= 131072;
}

/** 저장 전 검사 — 문제가 있는 첫 변경의 까닭, 없으면 null. */
export function changesProblem(schema: FeatureSchema, changes: Change[]): string | null {
  for (const change of changes) {
    if (change.kind === 'delete') continue;
    if (schema.geometry && change.kind === 'insert' && !change.geometry) return kf('새 피처 {0} 에 도형이 없습니다.', change.id);
    for (const field of schema.fields) {
      const value = change.properties?.[field.name];
      if (change.kind === 'update' && field.immutable && change.properties && field.name in change.properties) return k('기본키 속성은 변경할 수 없습니다.');
      if (field.generated) {
        if (value !== null && value !== undefined && value !== '') return k('서버가 자동 생성하는 속성은 직접 변경할 수 없습니다.');
        continue;
      }
      if (change.kind === 'update' && !(change.properties && field.name in change.properties)) continue;
      const problem = fieldProblem(field, value);
      if (problem) return problem;
    }
  }
  return null;
}

// ── Transaction XML ────────────────────────────────────────────────────────────────────────────

function escapeXml(value: string): string {
  return value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

// 빈 값 — Property 는 이름과 값 둘을 갖는다.
const NIL = '<wfs:Value xsi:nil="true"/>';
const NAME = /^[\p{L}_][\p{L}\p{N}_.-]{0,127}$/u;
/** Same UTF-8 byte limit and literal identity policy as the Native datastore. */
export function validFeatureId(id: string): boolean {
  return id.length > 0 && new TextEncoder().encode(id).length <= 512
    && !id.includes('./') && !id.startsWith('/')
    && !id.split('/').some(part => part === '.' || part === '..')
    && !/[\p{Cc}\p{Cs}+%\\\uFFFE\uFFFF]/u.test(id);
}

/** One XML attribute per ID avoids comma splitting and URI double decoding. */
export function featureQueryXml(layer: string, ids: string[], count = ids.length, srsName = EDIT_SRS, namespace?: string): string {
  if (!LAYER_NAME.test(layer)
    || !ids.length || ids.length > 200 || !ids.every(validFeatureId)
    || !/^EPSG:\d{4,6}$/.test(srsName)) throw new Error(k('요청이 올바르지 않습니다.'));
  const declaration = namespace ? ` xmlns:f="${escapeXml(namespace)}"` : '';
  const typeName = namespace ? `f:${layer.split(':')[1]}` : layer;
  return `<wfs:GetFeature${declaration} xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0" count="${Math.max(1, Math.min(count, 500))}" outputFormat="application/json"><wfs:Query typeNames="${escapeXml(typeName)}" srsName="${escapeXml(srsName)}"><fes:Filter>${ids.map(id => `<fes:ResourceId rid="${escapeXml(id)}"/>`).join('')}</fes:Filter></wfs:Query></wfs:GetFeature>`;
}

function positions(coordinates: unknown): string {
  if (!Array.isArray(coordinates)) throw new Error(k('도형 좌표가 올바르지 않습니다.'));
  return coordinates.map((pair) => {
    if (!Array.isArray(pair) || pair.length < 2 || !pair.slice(0, 2).every((one) => typeof one === 'number' && Number.isFinite(one))) throw new Error(k('도형 좌표가 올바르지 않습니다.'));
    return `${pair[0]} ${pair[1]}`;
  }).join(' ');
}

function polygonGml(rings: unknown): string {
  if (!Array.isArray(rings) || !rings.length) throw new Error(k('도형 좌표가 올바르지 않습니다.'));
  const ring = (coordinates: unknown) => `<gml:LinearRing><gml:posList>${positions(coordinates)}</gml:posList></gml:LinearRing>`;
  return `<gml:Polygon><gml:exterior>${ring(rings[0])}</gml:exterior>${rings.slice(1).map((one) => `<gml:interior>${ring(one)}</gml:interior>`).join('')}</gml:Polygon>`;
}

/** 스키마가 다중 도형이면 단일 도형을 감싼다. */
export function toSchemaGeometry(geometry: Geometry, kind: GeometryKind): Geometry {
  if (kind === 'MultiPoint' && geometry.type === 'Point') return { type: 'MultiPoint', coordinates: [geometry.coordinates] };
  if (kind === 'MultiLineString' && geometry.type === 'LineString') return { type: 'MultiLineString', coordinates: [geometry.coordinates] };
  if (kind === 'MultiPolygon' && geometry.type === 'Polygon') return { type: 'MultiPolygon', coordinates: [geometry.coordinates] };
  return geometry;
}

/** GeoJSON 도형 → GML 3.2(좌표는 x y 순서). */
export function geometryGml(geometry: Geometry, srsName = EDIT_SRS): string {
  const srs = ` srsName="${escapeXml(srsName)}"`;
  const c = geometry.coordinates;
  switch (geometry.type) {
    case 'Point': return `<gml:Point${srs}><gml:pos>${positions([c])}</gml:pos></gml:Point>`;
    case 'LineString': return `<gml:LineString${srs}><gml:posList>${positions(c)}</gml:posList></gml:LineString>`;
    case 'Polygon': return polygonGml(c).replace('<gml:Polygon>', `<gml:Polygon${srs}>`);
    case 'MultiPoint': return `<gml:MultiPoint${srs}>${(c as unknown[]).map((one) => `<gml:pointMember><gml:Point><gml:pos>${positions([one])}</gml:pos></gml:Point></gml:pointMember>`).join('')}</gml:MultiPoint>`;
    case 'MultiLineString': return `<gml:MultiCurve${srs}>${(c as unknown[]).map((one) => `<gml:curveMember><gml:LineString><gml:posList>${positions(one)}</gml:posList></gml:LineString></gml:curveMember>`).join('')}</gml:MultiCurve>`;
    case 'MultiPolygon': return `<gml:MultiSurface${srs}>${(c as unknown[]).map((one) => `<gml:surfaceMember>${polygonGml(one)}</gml:surfaceMember>`).join('')}</gml:MultiSurface>`;
    default: throw new Error(kf('이 도형 종류는 저장할 수 없습니다: {0}', geometry.type));
  }
}

function valueText(field: FeatureField, value: unknown): string {
  const problem = fieldProblem(field, value);
  if (problem) throw new Error(problem);
  if (field.type === 'boolean') return value === true || value === 'true' || value === '1' ? 'true' : 'false';
  return escapeXml(String(value));
}

/** 대기 목록 → WFS 2.0 Transaction. 지우기 · 고치기를 차례로, 새 피처는 Insert 하나로 묶는다. */
export function transactionXml(schema: FeatureSchema, changes: Change[], lockId?: string): string {
  if (!NAME.test(schema.typeName)) throw new Error(k('피처 타입 이름이 올바르지 않습니다.'));
  const prefix = schema.namespace ? 'f:' : '';
  const qualified = `${prefix}${schema.typeName}`;
  const fields = new Map(schema.fields.map((one) => [one.name, one]));
  const geometryName = schema.geometry?.name;
  const filter = (id: string) => {
    if (!validFeatureId(id)) throw new Error(kf('피처 ID 가 올바르지 않습니다: {0}', id));
    return `<fes:Filter><fes:ResourceId rid="${escapeXml(id)}"/></fes:Filter>`;
  };
  const geometryXml = (geometry: Geometry) => geometryGml(schema.geometry ? toSchemaGeometry(geometry, schema.geometry.kind) : geometry);
  const actions: string[] = [];
  const inserts: string[] = [];
  for (const change of changes) {
    if (change.kind === 'delete') { actions.push(`<wfs:Delete typeName="${qualified}">${filter(change.id)}</wfs:Delete>`); continue; }
    if (change.kind === 'insert') {
      const parts: string[] = [];
      if (geometryName && change.geometry) parts.push(`<${prefix}${geometryName}>${geometryXml(change.geometry)}</${prefix}${geometryName}>`);
      for (const field of schema.fields) {
        if (field.generated) continue;
        const value = change.properties[field.name];
        if (value === null || value === undefined || value === '') continue;
        parts.push(`<${prefix}${field.name}>${valueText(field, value)}</${prefix}${field.name}>`);
      }
      inserts.push(`<${qualified}>${parts.join('')}</${qualified}>`);
      continue;
    }
    const properties: string[] = [];
    if (geometryName && change.geometry !== undefined) {
      properties.push(change.geometry
        ? `<wfs:Property><wfs:ValueReference>${geometryName}</wfs:ValueReference><wfs:Value>${geometryXml(change.geometry)}</wfs:Value></wfs:Property>`
        : `<wfs:Property><wfs:ValueReference>${geometryName}</wfs:ValueReference>${NIL}</wfs:Property>`);
    }
    for (const [name, value] of Object.entries(change.properties ?? {})) {
      const field = fields.get(name);
      if (field?.immutable) throw new Error(k('기본키 속성은 변경할 수 없습니다.'));
      if (!field || field.generated) continue;
      properties.push(value === null || value === undefined || value === ''
        ? `<wfs:Property><wfs:ValueReference>${name}</wfs:ValueReference>${NIL}</wfs:Property>`
        : `<wfs:Property><wfs:ValueReference>${name}</wfs:ValueReference><wfs:Value>${valueText(field, value)}</wfs:Value></wfs:Property>`);
    }
    if (properties.length) actions.push(`<wfs:Update typeName="${qualified}">${properties.join('')}${filter(change.id)}</wfs:Update>`);
  }
  if (inserts.length) actions.push(`<wfs:Insert>${inserts.join('')}</wfs:Insert>`);
  const namespace = schema.namespace ? ` xmlns:f="${escapeXml(schema.namespace)}"` : '';
  const lock = lockId ? ` lockId="${escapeXml(lockId)}" releaseAction="ALL"` : '';
  return `<?xml version="1.0" encoding="UTF-8"?><wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"${namespace} service="WFS" version="2.0.0" handle="tastegeo-admin"${lock}>${actions.join('')}</wfs:Transaction>`;
}

/** 저장할 기존 피처만 잠근다. 잠금 없는 원본 비교는 읽기와 쓰기 사이의 경쟁을 막지 못한다. */
export function featureLockXml(schema: FeatureSchema, ids: string[]): string {
  if (!NAME.test(schema.typeName) || !ids.length || !ids.every((id) => validFeatureId(id))) throw new Error(k('요청이 올바르지 않습니다.'));
  const namespace = schema.namespace ? ` xmlns:f="${escapeXml(schema.namespace)}"` : '';
  const name = `${schema.namespace ? 'f:' : ''}${schema.typeName}`;
  return `<wfs:LockFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0"${namespace} service="WFS" version="2.0.0" expiry="5" lockAction="ALL"><wfs:Query typeNames="${name}"><fes:Filter>${ids.map((id) => `<fes:ResourceId rid="${escapeXml(id)}"/>`).join('')}</fes:Filter></wfs:Query></wfs:LockFeature>`;
}

export type TransactionResult = { inserted: number; updated: number; deleted: number; insertedIds: string[] } | { error: string };

/** TransactionResponse(또는 예외 보고서)를 읽는다. */
export function parseTransactionResponse(xml: string): TransactionResult {
  const exception = xml.match(/<(?:\w+:)?ExceptionText[^>]*>([\s\S]*?)<\//)?.[1];
  if (exception !== undefined || /ExceptionReport/.test(xml)) {
    const code = xml.match(/exceptionCode="([^"]*)"/)?.[1];
    return { error: (exception ?? code ?? k('서버가 저장하지 않았습니다.')).replace(/\s+/g, ' ').trim().slice(0, 400) };
  }
  const unreadable = { error: k('서버의 응답을 읽지 못했습니다.') };
  // 끊긴 응답이나 빠진 합계를 0건 성공으로 바꾸면 화면이 대기 변경을 버린다.
  const response = xml.match(/^\s*(?:<\?xml\s[^?]*\?>\s*)?<((?:\w+:)?TransactionResponse)\b[^>]*>([\s\S]*)<\/\1>\s*$/)?.[2];
  if (response === undefined) return unreadable;
  const summaries = [...response.matchAll(/<((?:\w+:)?TransactionSummary)\b[^>]*>([\s\S]*?)<\/\1>/g)];
  if (summaries.length !== 1) return unreadable;
  const total = (name: string): number | null => {
    const matches = [...summaries[0][2].matchAll(new RegExp(`<((?:\\w+:)?${name})\\b[^>]*>\\s*(\\d+)\\s*</\\1>`, 'g'))];
    const elements = [...summaries[0][2].matchAll(new RegExp(`<(?:\\w+:)?${name}\\b`, 'g'))];
    // WFS 2.0 의 합계 요소는 minOccurs=0 이다. 실제 저장 건수는 요청과 따로 대조한다.
    if (elements.length === 0) return 0;
    if (elements.length !== 1 || matches.length !== 1) return null;
    const value = Number(matches[0][2]);
    return Number.isSafeInteger(value) ? value : null;
  };
  const inserted = total('totalInserted');
  const updated = total('totalUpdated');
  const replaced = total('totalReplaced');
  const deleted = total('totalDeleted');
  if (inserted === null || updated === null || replaced === null || deleted === null || !Number.isSafeInteger(updated + replaced)) return unreadable;
  const insertResults = response.match(/<(?:\w+:)?InsertResults\b[^>]*>([\s\S]*?)<\/(?:\w+:)?InsertResults>/)?.[1] ?? '';
  const insertedIds: string[] = [];
  for (const match of insertResults.matchAll(/(?:rid|fid)="([^"]*)"/g)) {
    if (/&(?!(?:amp|lt|gt|quot|apos|#\d+|#x[\da-fA-F]+);)/.test(match[1]) || match[1].includes('<')) return unreadable;
    let invalid = false;
    // Exactly one XML entity pass: &amp;lt; is the literal text &lt;, not '<'.
    const id = match[1].replace(/&([^;]*);/g, (_entity, name: string) => {
      const predefined: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };
      if (Object.hasOwn(predefined, name)) return predefined[name];
      const numeric = /^#x[0-9a-fA-F]+$/.test(name) ? Number.parseInt(name.slice(2), 16)
        : /^#\d+$/.test(name) ? Number(name.slice(1)) : NaN;
      if (!Number.isInteger(numeric) || numeric <= 0 || numeric > 0x10ffff || (numeric >= 0xd800 && numeric <= 0xdfff)) { invalid = true; return ''; }
      return String.fromCodePoint(numeric);
    });
    if (invalid || !validFeatureId(id)) return unreadable;
    insertedIds.push(id);
  }
  return { inserted, updated: updated + replaced, deleted, insertedIds };
}

/** 성공 응답이어도 요청한 편집이 모두 반영됐는지 확인한다. 0건/일부 저장을 성공으로 알리지 않는다. */
export function transactionResultProblem(changes: Change[], result: Exclude<TransactionResult, { error: string }>): string | null {
  const count = (kind: Change['kind']) => changes.filter((change) => change.kind === kind).length;
  return result.inserted === count('insert') && result.updated === count('update') && result.deleted === count('delete')
    ? null : k('서버가 저장하지 않았습니다.');
}

// ── 충돌 확인 ─────────────────────────────────────────────────────────────────────────────────

function canonical(value: unknown, roundCoordinates: boolean): unknown {
  if (roundCoordinates && typeof value === 'number') return Math.round(value * 1000) / 1000;
  if (Array.isArray(value)) return value.map((one) => canonical(one, roundCoordinates));
  if (value && typeof value === 'object') return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canonical((value as Record<string, unknown>)[key], roundCoordinates)]));
  return value;
}

function same(left: unknown, right: unknown, roundCoordinates = false): boolean {
  return JSON.stringify(canonical(left ?? null, roundCoordinates)) === JSON.stringify(canonical(right ?? null, roundCoordinates));
}

/** 고치거나 지울 피처 중 읽은 뒤에 서버에서 바뀌거나 없어진 피처의 ID. */
export function conflictingIds(changes: Change[], current: EditFeature[]): string[] {
  const byId = new Map(current.map((one) => [one.id, one]));
  return changes.flatMap((change) => {
    if (change.kind === 'insert') return [];
    const now = byId.get(change.id);
    if (!now) return [change.id];
    // 좌표의 직렬화 오차만 허용한다. 측량값 등 숫자 속성은 정확히 비교한다.
    return same(now.properties, change.original.properties) && same(now.geometry, change.original.geometry, true) ? [] : [change.id];
  });
}

/** 고치거나 지울 피처 ID(충돌 확인에 다시 읽을 것). */
export function changedIds(changes: Change[]): string[] {
  return changes.filter((one) => one.kind !== 'insert').map((one) => one.id);
}
