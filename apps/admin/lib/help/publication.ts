import { IDENTIFIER } from '@/lib/tastegeo/names';
import { k, kf } from '@/lib/i18n/format';

export const publicationSteps = ['workspace', 'datastore', 'featuretype', 'style', 'apply', 'verify'] as const;
export type PublicationStep = typeof publicationSteps[number];
export const publicationLabels: Record<PublicationStep, string> = { workspace: k('워크스페이스 생성'), datastore: k('PostGIS 저장소 등록'), featuretype: k('피처 타입·레이어 발행'), style: k('SLD 스타일 생성'), apply: k('레이어 스타일 적용'), verify: k('피처 조회·지도 확인') };
export type PublicationConfig = { workspace: string; store: string; layer: string; schema: string; table: string; geometry: 'point' | 'line' | 'polygon' };
export type PublicationRecord = { id: string; owner: string; serverId: string; target: string; config: PublicationConfig; revision: number; createdAt: string; steps: Partial<Record<PublicationStep, { state: 'pending' | 'applied' | 'done' | 'failed'; status?: number; message?: string; snapshot?: string; etag?: string; operationKey?: string; operationEtag?: string }>>; layerSnapshot?: string; lockRecoveries?: number };
export class PublicationError extends Error {
  constructor(public status: number, message: string) { super(message); }
}
export function publicationConfig(value: unknown): PublicationConfig {
  const input = value as PublicationConfig;
  if (!input || !['point', 'line', 'polygon'].includes(input.geometry)) throw new PublicationError(400, k('도형 종류를 선택하세요.'));
  const result = { geometry: input.geometry } as PublicationConfig;
  for (const key of ['workspace', 'store', 'layer', 'schema', 'table'] as const) {
    if (typeof input[key] !== 'string' || !IDENTIFIER.test(input[key])) throw new PublicationError(400, kf('{0}: 한글·영문·숫자·밑줄 이름(63자 이하)을 입력하세요.', key));
    result[key] = input[key];
  }
  return result;
}
export function styleSource(config: PublicationConfig): string {
  const symbol = config.geometry === 'point'
    ? '<PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name="fill">#2563eb</CssParameter></Fill></Mark><Size>10</Size></Graphic></PointSymbolizer>'
    : config.geometry === 'line' ? '<LineSymbolizer><Stroke><CssParameter name="stroke">#2563eb</CssParameter><CssParameter name="stroke-width">2</CssParameter></Stroke></LineSymbolizer>'
      : '<PolygonSymbolizer><Fill><CssParameter name="fill">#93c5fd</CssParameter></Fill><Stroke><CssParameter name="stroke">#2563eb</CssParameter></Stroke></PolygonSymbolizer>';
  return `<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld"><NamedLayer><Name>${config.layer}</Name><UserStyle><FeatureTypeStyle><Rule>${symbol}</Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>`;
}
export function publicationRequest(config: PublicationConfig, step: PublicationStep) {
  const ws = `/rest/workspaces/${config.workspace}`, store = `${ws}/datastores/${config.store}`;
  switch (step) {
    case 'workspace': return { method: 'POST', path: '/rest/workspaces.json', detail: `${ws}.json`, body: JSON.stringify({ workspace: { name: config.workspace } }), media: 'application/json' };
    case 'datastore': return { method: 'POST', path: `${ws}/datastores.json`, detail: `${store}.json`, body: JSON.stringify({ dataStore: { name: config.store, type: 'PostGIS', workspace: config.workspace, connectionParameters: { secretReference: { string: 'POSTGIS_URL' }, schema: { string: config.schema } } } }), media: 'application/json' };
    case 'featuretype': return { method: 'POST', path: `${store}/featuretypes.json`, detail: `${store}/featuretypes/${config.layer}.json`, body: JSON.stringify({ featureType: { name: config.layer, nativeName: config.table, srs: 'EPSG:4326', store: { name: config.store } } }), media: 'application/json' };
    case 'style': return { method: 'POST', path: `${ws}/styles?name=${config.layer}_sample`, detail: `${ws}/styles/${config.layer}_sample.sld`, body: styleSource(config), media: 'application/vnd.ogc.sld+xml' };
    case 'apply': return { method: 'PUT', path: `${ws}/layers/${config.layer}.json`, detail: `${ws}/layers/${config.layer}.json`, body: JSON.stringify({ layer: { defaultStyle: { name: `${config.layer}_sample` }, queryable: true } }), media: 'application/json' };
    case 'verify': return { method: 'GET', path: `/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=${config.workspace}:${config.layer}&count=10&outputFormat=application/json`, detail: '', body: undefined, media: 'application/json' };
  }
}
export function nextPublicationStep(record: PublicationRecord): PublicationStep | undefined {
  return publicationSteps.find(step => record.steps[step]?.state !== 'done');
}
export function publicPublication(record: PublicationRecord) {
  const { owner: _owner, target: _target, layerSnapshot: _layer, ...publicRecord } = record;
  void _owner; void _target; void _layer;
  return { ...publicRecord, steps: Object.fromEntries(Object.entries(record.steps).map(([step, entry]) => [step, { state: entry.state, status: entry.status, message: entry.message }])) };
}
