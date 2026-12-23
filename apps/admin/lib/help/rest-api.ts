import { roleAtLeast, type Role } from '@/lib/auth/roles';
import reference from './rest-routes.json';
import { k, kf } from '@/lib/i18n/format';

export const restReference = reference;
export type Sample = { id: string; title: string; method: 'GET' | 'POST' | 'PUT' | 'DELETE'; path: string; fields: string[]; description: string; expected: number[]; minimum?: Role };
const read = (id: string, title: string, path: string, fields: string[] = [], description = k('JSON 문서를 조회합니다.')): Sample => ({ id, title, method: 'GET', path, fields, description, expected: [200] });
export const restSamples: Sample[] = [
  { ...read('catalog-mode', k('카탈로그 공개 모드'), '/rest/security/acl/catalog.json'), minimum: 'admin' },
  read('version', k('서버 버전'), '/rest/about/version.json'),
  read('status', k('서버 상태'), '/rest/about/status.json'),
  read('workspaces', k('워크스페이스 목록'), '/rest/workspaces.json', [], k('workspaces.workspace 배열을 반환합니다.')),
  read('workspace', k('워크스페이스 상세'), '/rest/workspaces/{workspace}.json', ['workspace']),
  read('namespaces', k('네임스페이스 목록'), '/rest/namespaces.json'),
  read('datastores', k('데이터스토어 목록'), '/rest/workspaces/{workspace}/datastores.json', ['workspace']),
  read('featuretypes', k('피처 타입 목록'), '/rest/workspaces/{workspace}/datastores/{store}/featuretypes.json', ['workspace', 'store']),
  read('layers', k('레이어 목록'), '/rest/workspaces/{workspace}/layers.json', ['workspace']),
  read('layer', k('레이어 상세'), '/rest/workspaces/{workspace}/layers/{name}.json', ['workspace', 'name']),
  read('styles', k('스타일 목록'), '/rest/workspaces/{workspace}/styles.json', ['workspace']),
  read('global-styles', k('전역 스타일 목록'), '/rest/styles.json'),
  read('groups', k('레이어 그룹 목록'), '/rest/workspaces/{workspace}/layergroups.json', ['workspace']),
  read('coverage-stores', k('커버리지스토어 목록'), '/rest/workspaces/{workspace}/coveragestores.json', ['workspace']),
  read('coverages', k('커버리지 목록'), '/rest/workspaces/{workspace}/coveragestores/{store}/coverages.json', ['workspace', 'store']),
  read('wms-stores', k('원격 WMS 저장소 목록'), '/rest/workspaces/{workspace}/wmsstores.json', ['workspace']),
  read('wfs-stores', k('원격 WFS 저장소 목록'), '/rest/workspaces/{workspace}/wfsstores.json', ['workspace']),
  ...['wms', 'wfs', 'wmts', 'wcs'].map(service => read(service, kf('{0} 설정', service.toUpperCase()), `/rest/services/${service}/settings.json`)),
  { id: 'workspace-service-wms-read', title: k('워크스페이스 WMS · 서비스 설정'), method: 'GET', path: '/rest/services/wms/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200, 404], minimum: 'viewer' },
  { id: 'workspace-service-wms-disable', title: k('워크스페이스 WMS · 설정 저장'), method: 'PUT', path: '/rest/services/wms/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200], minimum: 'admin' },
  { id: 'workspace-service-wms-inherit', title: k('워크스페이스 WMS · 삭제'), method: 'DELETE', path: '/rest/services/wms/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200], minimum: 'admin' },
  { id: 'workspace-service-wfs-read', title: k('워크스페이스 WFS · 서비스 설정'), method: 'GET', path: '/rest/services/wfs/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200, 404], minimum: 'viewer' },
  { id: 'workspace-service-wfs-disable', title: k('워크스페이스 WFS · 설정 저장'), method: 'PUT', path: '/rest/services/wfs/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200], minimum: 'admin' },
  { id: 'workspace-service-wfs-inherit', title: k('워크스페이스 WFS · 삭제'), method: 'DELETE', path: '/rest/services/wfs/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200], minimum: 'admin' },
  { id: 'workspace-service-wcs-read', title: k('워크스페이스 WCS · 서비스 설정'), method: 'GET', path: '/rest/services/wcs/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200, 404], minimum: 'viewer' },
  { id: 'workspace-service-wcs-disable', title: k('워크스페이스 WCS · 설정 저장'), method: 'PUT', path: '/rest/services/wcs/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200], minimum: 'admin' },
  { id: 'workspace-service-wcs-inherit', title: k('워크스페이스 WCS · 삭제'), method: 'DELETE', path: '/rest/services/wcs/workspaces/{workspace}/settings.json', fields: ['workspace'], description: k('서비스 설정'), expected: [200], minimum: 'admin' },
  read('settings', k('전역 설정'), '/rest/settings.json'),
  read('logging', k('로깅 설정'), '/rest/logging.json'),
  read('crs', k('좌표계 목록'), '/rest/crs.json'),
  read('tile-packages', k('타일 패키지 목록'), '/rest/tilepackages.json'),
  read('wps-jobs', k('WPS 작업 목록'), '/rest/wps/executions.json'),
  { id: 'create-workspace', title: k('샘플 워크스페이스 생성'), method: 'POST', path: '/rest/workspaces.json', fields: ['workspace'], description: k('workspace.name으로 새 워크스페이스를 생성합니다. 같은 이름이 있으면 409이며 덮어쓰지 않습니다.'), expected: [201], minimum: 'editor' },
  { id: 'rename-workspace', title: k('샘플 워크스페이스 이름 변경'), method: 'PUT', path: '/rest/workspaces/{workspace}.json', fields: ['workspace', 'newName'], description: k('기존 이름과 새 이름을 지정합니다. 참조 중인 리소스 등 서버 제약에 따라 409가 발생할 수 있습니다.'), expected: [200], minimum: 'editor' },
  { id: 'delete-workspace', title: k('샘플 워크스페이스 삭제'), method: 'DELETE', path: '/rest/workspaces/{workspace}.json', fields: ['workspace'], description: k('지정한 워크스페이스를 삭제합니다. 소속 리소스가 남아 있으면 409입니다. 재귀 삭제는 하지 않습니다.'), expected: [200], minimum: 'editor' },
];

export type SampleInput = { sample: string; params: Record<string, string>; confirmMutation?: boolean };
export function prepareRestSample(input: SampleInput, role: Role, transport: 'GET' | 'POST') {
  const sample = restSamples.find(one => one.id === input.sample);
  if (!sample) throw new Error(k('지원하지 않는 샘플입니다.'));
  if (!roleAtLeast(role, sample.minimum ?? 'viewer')) throw new Error('FORBIDDEN_ROLE');
  if ((sample.method === 'GET') !== (transport === 'GET')) throw new Error(k('샘플 요청 방식이 맞지 않습니다.'));
  if (sample.method !== 'GET' && input.confirmMutation !== true) throw new Error(k('실제 서버 변경을 확인해 주세요.'));
  const params: Record<string, string> = {};
  for (const field of sample.fields) {
    const value = input.params?.[field];
    if (typeof value !== 'string' || !/^[\p{L}\p{N}_][\p{L}\p{N}_.:-]{0,79}$/u.test(value)) throw new Error(kf('{0}: 이름은 문자·숫자로 시작하는 80자 이내 값이어야 합니다.', field));
    params[field] = value;
  }
  const path = sample.path.replace(/\{(\w+)\}/g, (_, key: string) => encodeURIComponent(params[key]));
  let body = sample.method === 'POST' || sample.method === 'PUT' ? JSON.stringify({ workspace: { name: params.newName ?? params.workspace } }) : undefined;
  if (sample.id.startsWith('workspace-service-') && sample.method === 'PUT') {
    const service = sample.id.split('-')[2] as 'wms' | 'wfs' | 'wcs';
    const version = { wms: '1.3.0', wfs: '2.0.0', wcs: '2.0.1' }[service];
    body = JSON.stringify({ [service]: { name: service.toUpperCase(), enabled: true, title: service.toUpperCase(), disabledVersions: { 'org.geotools.util.Version': [{ version }] }, ...(service === 'wfs' ? { serviceLevel: 'BASIC', maxFeatures: 1000000 } : {}) } });
  }
  return { sample, path, method: sample.method, body };
}

const SECRET = /password|passwd|secret|token|authorization|credential|private.?key|connection.?string|connection.?url/i;
export function safeSampleText(text: string): string {
  const hide = (value: unknown): unknown => {
    if (typeof value === 'string') return value.replace(/(https?:\/\/|postgres(?:ql)?:\/\/)[^\s/]+@/gi, '$1***@');
    if (Array.isArray(value)) return value.map(hide);
    if (value && typeof value === 'object') {
      const entries = Object.entries(value);
      const secretEntry = entries.some(([key, v]) => ['key', '@key', 'name'].includes(key) && typeof v === 'string' && SECRET.test(v));
      return Object.fromEntries(entries.map(([key, v]) => [key, SECRET.test(key) || (secretEntry && ['value', '$', 'string'].includes(key)) ? '***' : hide(v)]));
    }
    return value;
  };
  try { return JSON.stringify(hide(JSON.parse(text)), null, 2); }
  catch { return text.replace(/("(?:[^"\n]*(?:password|passwd|secret|token|authorization|credential)[^"\n]*)"\s*:\s*")[^"\n]*(?:"|$)/gi, '$1***"').replace(/(https?:\/\/|postgres(?:ql)?:\/\/)[^\s/]+@/gi, '$1***@'); }
}

export function sampleCurl(path: string, method: string, body?: string): string {
  const quote = (value: string) => "'" + value.replaceAll("'", "'\\''") + "'";
  return `curl -i -X ${method} -H 'Accept: application/json' -H "Authorization: Bearer $TASTEGEO_TOKEN"${body ? ` -H 'Content-Type: application/json' --data ${quote(body)}` : ''} "$TASTEGEO_URL${path}"`;
}
