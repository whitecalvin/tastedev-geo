import { TasteGeoClientError, tasteGeoJson } from '@/lib/tastegeo/client';
import { extractResourceList, resourcePath, type ResourceId } from '@/lib/tastegeo/resources';
import type { ServerConnection } from './kinds';

// 서버별 객체 나무 — DB 관리 도구의 "스키마 › 테이블" 처럼 연결 하나 아래의 카탈로그를 펼쳐 본다. 펼칠 때만 그 서버에 묻는다.
//
//   (서버)
//   ├─ 워크스페이스            workspaces
//   │  └─ <ws>                 workspaces/<ws>
//   │     ├─ 데이터스토어       workspaces/<ws>/datastores
//   │     │  └─ <ds>           workspaces/<ws>/datastores/<ds>   → 피처 타입(잎)
//   │     ├─ 커버리지스토어     workspaces/<ws>/coveragestores
//   │     │  └─ <cs>           workspaces/<ws>/coveragestores/<cs> → 커버리지(잎)
//   │     ├─ 레이어 · 스타일 · 레이어 그룹(잎)
//   └─ 서비스                  services → WMS · WFS · WMTS · WCS(잎)
//
// 마디 경로의 이름 칸은 encodeURIComponent 로 적는다(이름에 `/` 가 있어도 칸이 섞이지 않게).

export type TreeNodeKind =
  | 'folder' | 'workspace' | 'datastore' | 'coveragestore' | 'featuretype' | 'coverage'
  | 'layer' | 'style' | 'layergroup' | 'service';

export type TreeNode = {
  /** 마디 경로(이 서버 안에서 하나). */
  path: string;
  label: string;
  kind: TreeNodeKind;
  expandable: boolean;
  /** 누르면 열 화면(그 서버로 바꾼 뒤). */
  href?: string;
};

const SERVICES = [
  { id: 'wms', label: 'WMS' }, { id: 'wfs', label: 'WFS' }, { id: 'wmts', label: 'WMTS' }, { id: 'wcs', label: 'WCS' },
] as const;

const WORKSPACE_FOLDERS: Array<{ segment: string; label: string; resource: ResourceId; leaf: TreeNodeKind; expandable: boolean }> = [
  { segment: 'datastores', label: '데이터스토어', resource: 'datastores', leaf: 'datastore', expandable: true },
  { segment: 'coveragestores', label: '커버리지스토어', resource: 'coverage-stores', leaf: 'coveragestore', expandable: true },
  { segment: 'layers', label: '레이어', resource: 'layers', leaf: 'layer', expandable: false },
  { segment: 'styles', label: '스타일', resource: 'styles', leaf: 'style', expandable: false },
  { segment: 'layergroups', label: '레이어 그룹', resource: 'layer-groups', leaf: 'layergroup', expandable: false },
];

const PAGE_OF: Record<ResourceId, string> = {
  workspaces: '/admin/catalog/workspaces', namespaces: '/admin/catalog/namespaces', datastores: '/admin/catalog/datastores',
  'feature-types': '/admin/catalog/feature-types', layers: '/admin/catalog/layers', styles: '/admin/catalog/styles',
  'layer-groups': '/admin/catalog/layer-groups', 'coverage-stores': '/admin/catalog/coverage-stores', coverages: '/admin/catalog/coverages',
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

const encode = encodeURIComponent;

export class TreePathError extends Error {}

function decodeSegments(path: string): string[] {
  if (path === '') return [];
  if (path.length > 1_024) throw new TreePathError('마디 경로가 너무 깁니다.');
  return path.split('/').map((segment) => {
    const value = decodeURIComponent(segment);
    if (!value || value.length > 160) throw new TreePathError('마디 경로가 올바르지 않습니다.');
    return value;
  });
}

async function list(connection: ServerConnection, resource: ResourceId, scope: { workspace?: string; store?: string }) {
  let payload: unknown;
  try {
    payload = await tasteGeoJson<unknown>(resourcePath(resource, scope), undefined, undefined, connection);
  } catch (error) {
    // 목록 자리가 없으면(404) 빈 목록으로 본다 — 저장소에 아직 피처 타입이 없는 경우 등. 다른 오류는 그대로 알린다.
    if (error instanceof TasteGeoClientError && error.body.status === 404) return [];
    throw error;
  }
  const names = extractResourceList(resource, payload).map((one) => one.name);
  return [...new Set(names)].sort((a, b) => a.localeCompare(b, 'ko'));
}

/** 마디 하나의 아이들. 경로가 틀리면 TreePathError, 서버 오류는 TasteGeoClientError 그대로. */
export async function treeChildren(connection: ServerConnection, path: string): Promise<TreeNode[]> {
  const parts = decodeSegments(path);

  if (parts.length === 0) {
    return [
      { path: 'workspaces', label: '워크스페이스', kind: 'folder', expandable: true, href: PAGE_OF.workspaces },
      { path: 'services', label: '서비스', kind: 'folder', expandable: true },
    ];
  }
  if (parts.length === 1 && parts[0] === 'services') {
    return SERVICES.map((one) => ({ path: `services/${one.id}`, label: one.label, kind: 'service', expandable: false, href: `/admin/services/${one.id}` }));
  }
  if (parts[0] !== 'workspaces') throw new TreePathError('알 수 없는 마디입니다.');

  if (parts.length === 1) {
    return (await list(connection, 'workspaces', {})).map((name) => ({
      path: `workspaces/${encode(name)}`, label: name, kind: 'workspace', expandable: true, href: catalogHref('workspaces', { name }),
    }));
  }
  const workspace = parts[1];
  const base = `workspaces/${encode(workspace)}`;
  if (parts.length === 2) {
    return WORKSPACE_FOLDERS.map((folder) => ({
      path: `${base}/${folder.segment}`, label: folder.label, kind: 'folder', expandable: true, href: catalogHref(folder.resource, { workspace }),
    }));
  }
  const folder = WORKSPACE_FOLDERS.find((one) => one.segment === parts[2]);
  if (!folder) throw new TreePathError('알 수 없는 마디입니다.');
  if (parts.length === 3) {
    return (await list(connection, folder.resource, { workspace })).map((name) => ({
      path: `${base}/${folder.segment}/${encode(name)}`, label: name, kind: folder.leaf, expandable: folder.expandable,
      href: catalogHref(folder.resource, { workspace, name }),
    }));
  }
  if (parts.length === 4 && folder.expandable) {
    const store = parts[3];
    const child: ResourceId = folder.segment === 'datastores' ? 'feature-types' : 'coverages';
    return (await list(connection, child, { workspace, store })).map((name) => ({
      path: `${base}/${folder.segment}/${encode(store)}/${encode(name)}`, label: name,
      kind: child === 'feature-types' ? 'featuretype' : 'coverage', expandable: false,
      href: catalogHref(child, { workspace, store, name }),
    }));
  }
  throw new TreePathError('알 수 없는 마디입니다.');
}
