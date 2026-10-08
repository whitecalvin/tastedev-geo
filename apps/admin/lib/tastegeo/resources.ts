import type { NamedResource } from './types';
import { k, kf } from '@/lib/i18n/format';

export type ResourceId =
  | 'workspaces' | 'namespaces' | 'datastores' | 'feature-types' | 'layers'
  | 'styles' | 'global-styles' | 'layer-groups' | 'global-layer-groups' | 'coverage-stores' | 'coverages';

export type ResourceScope = 'none' | 'workspace' | 'workspace-store';

export type ResourceDefinition = {
  id: ResourceId;
  label: string;
  singular: string;
  scope: ResourceScope;
  canCreate: boolean;
  wrapperPath: string[];
  itemPath: string[];
  sample: (scope: { workspace?: string; store?: string }) => Record<string, unknown> | string;
};

export const resourceDefinitions: Record<ResourceId, ResourceDefinition> = {
  workspaces: { id: 'workspaces', label: k('워크스페이스'), singular: k('워크스페이스'), scope: 'none', canCreate: true, wrapperPath: ['workspaces', 'workspace'], itemPath: ['workspace'], sample: () => ({ workspace: { name: 'sample' } }) },
  namespaces: { id: 'namespaces', label: k('네임스페이스'), singular: k('네임스페이스'), scope: 'none', canCreate: true, wrapperPath: ['namespaces', 'namespace'], itemPath: ['namespace'], sample: () => ({ namespace: { prefix: 'sample', uri: 'https://example.com/sample' } }) },
  datastores: { id: 'datastores', label: k('데이터스토어'), singular: k('데이터스토어'), scope: 'workspace', canCreate: true, wrapperPath: ['dataStores', 'dataStore'], itemPath: ['dataStore'], sample: ({ workspace }) => ({ dataStore: { name: 'postgis', workspace: { name: workspace ?? 'sample' }, type: 'PostGIS', connectionParameters: { secretReference: { string: 'POSTGIS_URL' } } } }) },
  'feature-types': { id: 'feature-types', label: k('피처 타입'), singular: k('피처 타입'), scope: 'workspace-store', canCreate: true, wrapperPath: ['featureTypes', 'featureType'], itemPath: ['featureType'], sample: ({ store }) => ({ featureType: { name: 'roads', nativeName: 'roads', srs: 'EPSG:4326', store: { name: store ?? 'postgis' } } }) },
  layers: { id: 'layers', label: k('레이어'), singular: k('레이어'), scope: 'workspace', canCreate: false, wrapperPath: ['layers', 'layer'], itemPath: ['layer'], sample: () => ({ layer: { queryable: true, defaultStyle: { name: 'default' } } }) },
  styles: { id: 'styles', label: k('스타일'), singular: k('스타일'), scope: 'workspace', canCreate: true, wrapperPath: ['styles', 'style'], itemPath: ['style'], sample: () => '<?xml version="1.0" encoding="UTF-8"?>\n<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld" xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><Name>sample</Name><UserStyle><Title>Sample</Title><FeatureTypeStyle /></UserStyle></NamedLayer></StyledLayerDescriptor>' },
  // 전역 스타일 — 워크스페이스에 딸리지 않은 /rest/styles(GeoServer 의 기본 스타일 point · line · polygon 등).
  'global-styles': { id: 'global-styles', label: k('전역 스타일'), singular: k('스타일'), scope: 'none', canCreate: true, wrapperPath: ['styles', 'style'], itemPath: ['style'], sample: () => '<?xml version="1.0" encoding="UTF-8"?>\n<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld" xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><Name>sample</Name><UserStyle><Title>Sample</Title><FeatureTypeStyle /></UserStyle></NamedLayer></StyledLayerDescriptor>' },
  'layer-groups': { id: 'layer-groups', label: k('레이어 그룹'), singular: k('레이어 그룹'), scope: 'workspace', canCreate: true, wrapperPath: ['layerGroups', 'layerGroup'], itemPath: ['layerGroup'], sample: ({ workspace }) => ({ layerGroup: { name: 'transport', workspace: { name: workspace ?? 'sample' }, publishables: { published: [] }, styles: { style: [] } } }) },
  // 전역 레이어 그룹 — 워크스페이스에 딸리지 않은 /rest/layergroups. 어느 워크스페이스의 레이어든(ws:이름) 담는다.
  'global-layer-groups': { id: 'global-layer-groups', label: k('전역 레이어 그룹'), singular: k('레이어 그룹'), scope: 'none', canCreate: true, wrapperPath: ['layerGroups', 'layerGroup'], itemPath: ['layerGroup'], sample: () => ({ layerGroup: { name: 'overview', publishables: { published: [{ name: 'workspace:layer' }] }, styles: { style: [null] } } }) },
  'coverage-stores': { id: 'coverage-stores', label: k('커버리지스토어'), singular: k('커버리지스토어'), scope: 'workspace', canCreate: true, wrapperPath: ['coverageStores', 'coverageStore'], itemPath: ['coverageStore'], sample: ({ workspace }) => ({ coverageStore: { name: 'elevation', workspace: { name: workspace ?? 'sample' }, type: 'GeoTIFF', url: 'file:data/elevation.tif' } }) },
  coverages: { id: 'coverages', label: k('커버리지'), singular: k('커버리지'), scope: 'workspace-store', canCreate: true, wrapperPath: ['coverages', 'coverage'], itemPath: ['coverage'], sample: ({ store }) => ({ coverage: { name: 'elevation', nativeName: 'elevation', srs: 'EPSG:4326', store: { name: store ?? 'elevation' } } }) },
};

export function isResourceId(value: string): value is ResourceId { return value in resourceDefinitions; }

/** SLD 로 주고받는 스타일인지(워크스페이스 스타일 · 전역 스타일). */
export function isStyleResource(id: ResourceId): boolean { return id === 'styles' || id === 'global-styles'; }

function segment(value: string, label: string): string {
  if (!value || value.length > 160) throw new Error(kf('{0} 값이 필요합니다.', label));
  return encodeURIComponent(value);
}

export function resourcePath(
  id: ResourceId,
  scope: { workspace?: string; store?: string },
  name?: string,
  rawStyle = false,
): string {
  let base: string;
  if (id === 'workspaces') base = '/rest/workspaces';
  else if (id === 'namespaces') base = '/rest/namespaces';
  else if (id === 'global-styles') base = '/rest/styles';
  else if (id === 'global-layer-groups') base = '/rest/layergroups';
  else {
    const workspace = segment(scope.workspace ?? '', k('워크스페이스'));
    if (id === 'datastores') base = `/rest/workspaces/${workspace}/datastores`;
    else if (id === 'feature-types') base = `/rest/workspaces/${workspace}/datastores/${segment(scope.store ?? '', k('데이터스토어'))}/featuretypes`;
    else if (id === 'layers') base = `/rest/workspaces/${workspace}/layers`;
    else if (id === 'styles') base = `/rest/workspaces/${workspace}/styles`;
    else if (id === 'layer-groups') base = `/rest/workspaces/${workspace}/layergroups`;
    else if (id === 'coverage-stores') base = `/rest/workspaces/${workspace}/coveragestores`;
    else base = `/rest/workspaces/${workspace}/coveragestores/${segment(scope.store ?? '', k('커버리지스토어'))}/coverages`;
  }
  if (name) {
    const suffix = isStyleResource(id) && rawStyle ? '.sld' : '.json';
    return `${base}/${segment(name, k('리소스 이름'))}${suffix}`;
  }
  return `${base}.json`;
}

export function createResourcePath(id: ResourceId, scope: { workspace?: string; store?: string }, name?: string): { path: string; query?: URLSearchParams } {
  const path = resourcePath(id, scope).replace(/\.json$/, isStyleResource(id) ? '' : '.json');
  if (!isStyleResource(id)) return { path };
  const query = new URLSearchParams();
  if (name) query.set('name', name);
  return { path, query };
}

export function extractAtPath(value: unknown, path: string[]): unknown {
  let current = value;
  for (const key of path) {
    if (!current || typeof current !== 'object') return undefined;
    current = (current as Record<string, unknown>)[key];
  }
  return current;
}

export function extractResourceList(id: ResourceId, payload: unknown): NamedResource[] {
  const value = extractAtPath(payload, resourceDefinitions[id].wrapperPath);
  return Array.isArray(value) ? value.filter((item): item is NamedResource => Boolean(item && typeof item === 'object' && typeof (item as NamedResource).name === 'string')) : [];
}
