import { isResourceId, type ResourceId } from '@/lib/tastegeo/resources';

// 카탈로그 화면 주소 — 서버 노드(lib/servers/tree.ts)와 브라우저 화면(저장소 마법사 등)이 함께 쓴다. node 모듈을 가져오지 않는다.

export const PAGE_OF: Record<ResourceId, string> = {
  workspaces: '/admin/catalog/workspaces', namespaces: '/admin/catalog/namespaces', datastores: '/admin/catalog/datastores',
  'feature-types': '/admin/catalog/feature-types', layers: '/admin/catalog/layers', styles: '/admin/catalog/styles',
  'global-styles': '/admin/catalog/global-styles', 'layer-groups': '/admin/catalog/layer-groups', 'global-layer-groups': '/admin/catalog/global-layer-groups', 'coverage-stores': '/admin/catalog/coverage-stores', coverages: '/admin/catalog/coverages',
  'wms-stores': '/admin/catalog/wms-stores', 'wms-layers': '/admin/catalog/wms-layers', 'wfs-stores': '/admin/catalog/wfs-stores', 'url-checks': '/admin/catalog/url-checks',
};

/** 카탈로그 화면 주소 — 워크스페이스 · 저장소를 미리 고르고, 이름이 있으면 상세를 연다(components/resource-manager.tsx). */
export function catalogHref(resource: ResourceId, scope: { workspace?: string; store?: string; name?: string }): string {
  const query = new URLSearchParams();
  if (scope.workspace) query.set('workspace', scope.workspace);
  if (scope.store) query.set('store', scope.store);
  if (scope.name) query.set('name', scope.name);
  const text = query.toString();
  return text ? `${PAGE_OF[resource]}?${text}` : PAGE_OF[resource];
}

/** 노드 주소에서 카탈로그 자원 · 범위 · 이름을 읽는다(레이어 상세 · 스타일 편집기 주소 포함). 속성 판 · 묶음 작업이 함께 쓴다. */
export function resourceOfHref(href: string | undefined): { resource: ResourceId; workspace?: string; store?: string; name: string } | null {
  if (!href) return null;
  const [path, query = ''] = href.split('?');
  const params = new URLSearchParams(query);
  const name = params.get('name');
  if (!name) return null;
  const workspace = params.get('workspace') ?? undefined;
  const store = params.get('store') ?? undefined;
  if (path === '/admin/catalog/layers/view') return { resource: 'layers', workspace, name };
  if (path === '/admin/catalog/styles/edit') return { resource: workspace ? 'styles' : 'global-styles', workspace, name };
  const slug = path.startsWith('/admin/catalog/') ? path.slice('/admin/catalog/'.length) : '';
  return isResourceId(slug) ? { resource: slug, workspace, store, name } : null;
}
