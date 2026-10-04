import type { ResourceId } from '@/lib/tastegeo/resources';

// 카탈로그 화면 주소 — 서버 노드(lib/servers/tree.ts)와 브라우저 화면(저장소 마법사 등)이 함께 쓴다. node 모듈을 가져오지 않는다.

export const PAGE_OF: Record<ResourceId, string> = {
  workspaces: '/admin/catalog/workspaces', namespaces: '/admin/catalog/namespaces', datastores: '/admin/catalog/datastores',
  'feature-types': '/admin/catalog/feature-types', layers: '/admin/catalog/layers', styles: '/admin/catalog/styles',
  'global-styles': '/admin/catalog/global-styles', 'layer-groups': '/admin/catalog/layer-groups', 'coverage-stores': '/admin/catalog/coverage-stores', coverages: '/admin/catalog/coverages',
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
