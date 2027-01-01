import { TasteGeoClientError, tasteGeoJson } from '@/lib/tastegeo/client';
import { extractResourceList, resourcePath, type ResourceId } from '@/lib/tastegeo/resources';
import type { ServerConnection } from './kinds';
import { catalogHref, PAGE_OF } from './catalog-links';
import { layerViewHref } from '@/lib/tastegeo/layer-detail';
import { parseLayerGroup, qualifyLayer } from '@/lib/tastegeo/layer-group';
import { styleEditorHref } from '@/lib/tastegeo/sld-editor';
import { k } from '@/lib/i18n/format';

export { catalogHref };

// 서버별 객체 나무 — DB 관리 도구의 "스키마 › 테이블" 처럼 연결 하나 아래의 카탈로그를 펼쳐 본다. 펼칠 때만 그 서버에 묻는다.
//
//   (서버)
//   ├─ 대시보드 · 지도 미리보기  dashboard · map(잎)
//   ├─ 워크스페이스            workspaces
//   │  └─ <ws>                 workspaces/<ws>
//   │     ├─ 데이터스토어       workspaces/<ws>/datastores
//   │     │  └─ <ds>           workspaces/<ws>/datastores/<ds>   → 피처 타입(잎)
//   │     ├─ 커버리지스토어     workspaces/<ws>/coveragestores
//   │     │  └─ <cs>           workspaces/<ws>/coveragestores/<cs> → 커버리지(잎)
//   │     ├─ 외부 WMS 저장소    workspaces/<ws>/wmsstores/<store> → 외부 WMS 레이어(잎)
//   │     ├─ 외부 WFS 저장소(잎, TASTEGEO 만)
//   │     ├─ 레이어 · 스타일 · 레이어 그룹(잎)
//   ├─ 네임스페이스            namespaces → <ns>(잎)
//   ├─ 전역 스타일             styles → <style>(잎, /rest/styles)
//   ├─ 서비스                  services → WMS · WFS · WMTS · WCS(잎)
//   └─ 시스템                  system → 시스템 상태 · 전역 설정 · 로깅 · 보안 · 외부 주소 허용 규칙 · 운영 작업(잎)
// 레일의 묶음(운영 · 카탈로그 · 서비스 · 시스템)은 모두 이 나무의 마디다 — 연결에 딸린 화면이므로(사용자 지적 2026-10-03).
//
// 마디 경로의 이름 칸은 encodeURIComponent 로 적는다(이름에 `/` 가 있어도 칸이 섞이지 않게).

export type TreeNodeKind =
  | 'folder' | 'workspace' | 'datastore' | 'coveragestore' | 'featuretype' | 'coverage' | 'wmsstore' | 'wfsstore'
  | 'layer' | 'style' | 'layergroup' | 'service' | 'namespace'
  | 'dashboard' | 'map' | 'status' | 'settings' | 'logging' | 'logs' | 'monitor' | 'backup' | 'security' | 'operations' | 'control-flow' | 'tilecache';

export type TreeNode = {
  /** 마디 경로(이 서버 안에서 하나). */
  path: string;
  label: string;
  kind: TreeNodeKind;
  expandable: boolean;
  /** 누르면 열 화면(그 서버로 바꾼 뒤). */
  href?: string;
  /** 끌어 놓기 — 레이어 노드의 ws:이름(끌 수 있음). */
  layer?: string;
  /** 끌어 놓기 — 레이어 그룹 노드(여기에 놓으면 끝에 넣는다). */
  group?: { workspace: string; name: string };
  /** 끌어 놓기 — 그룹 구성원 노드(여기에 놓으면 그 앞에 넣거나 옮긴다). */
  member?: { workspace: string; group: string; index: number };
};

const SERVICES = [
  { id: 'wms', label: 'WMS' }, { id: 'wfs', label: 'WFS' }, { id: 'wmts', label: 'WMTS' }, { id: 'wcs', label: 'WCS' }, { id: 'wps', label: 'WPS' }, { id: 'csw', label: 'CSW' }, { id: 'ogc', label: 'OGC API' },
] as const;

const SYSTEM_PAGES = [
  { id: 'status', label: k('시스템 상태') }, { id: 'monitor', label: k('모니터링') }, { id: 'settings', label: k('전역 설정') }, { id: 'logging', label: k('로깅') }, { id: 'logs', label: k('서버 로그') },
  { id: 'security', label: k('보안') }, { id: 'control-flow', label: k('요청 제한') }, { id: 'backup', label: k('백업 · 복원') }, { id: 'operations', label: k('운영 작업') },
] as const;

const WORKSPACE_FOLDERS: Array<{ segment: string; label: string; resource: ResourceId; leaf: TreeNodeKind; expandable: boolean }> = [
  { segment: 'datastores', label: k('데이터스토어'), resource: 'datastores', leaf: 'datastore', expandable: true },
  { segment: 'coveragestores', label: k('커버리지스토어'), resource: 'coverage-stores', leaf: 'coveragestore', expandable: true },
  { segment: 'wmsstores', label: k('외부 WMS 저장소'), resource: 'wms-stores', leaf: 'wmsstore', expandable: true },
  { segment: 'wfsstores', label: k('외부 WFS 저장소'), resource: 'wfs-stores', leaf: 'wfsstore', expandable: false },
  { segment: 'layers', label: k('레이어'), resource: 'layers', leaf: 'layer', expandable: false },
  { segment: 'styles', label: k('스타일'), resource: 'styles', leaf: 'style', expandable: false },
  // 레이어 그룹은 펼치면 구성원(레이어) — 트리에서 끌어 놓아 넣고 차례를 바꾼다(components/servers/server-explorer.tsx).
  { segment: 'layergroups', label: k('레이어 그룹'), resource: 'layer-groups', leaf: 'layergroup', expandable: true },
];

const encode = encodeURIComponent;

export class TreePathError extends Error {}

function decodeSegments(path: string): string[] {
  if (path === '') return [];
  if (path.length > 1_024) throw new TreePathError(k('노드 경로가 너무 깁니다.'));
  return path.split('/').map((segment) => {
    const value = decodeURIComponent(segment);
    if (!value || value.length > 160) throw new TreePathError(k('노드 경로가 올바르지 않습니다.'));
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
      { path: 'dashboard', label: k('대시보드'), kind: 'dashboard', expandable: false, href: '/admin/dashboard' },
      { path: 'map', label: k('지도 미리보기'), kind: 'map', expandable: false, href: '/admin/map-preview' },
      { path: 'workspaces', label: k('워크스페이스'), kind: 'folder', expandable: true, href: PAGE_OF.workspaces },
      { path: 'namespaces', label: k('네임스페이스'), kind: 'folder', expandable: true, href: PAGE_OF.namespaces },
      { path: 'styles', label: k('전역 스타일'), kind: 'folder', expandable: true, href: PAGE_OF['global-styles'] },
      { path: 'layergroups', label: k('전역 레이어 그룹'), kind: 'folder', expandable: true, href: PAGE_OF['global-layer-groups'] },
      { path: 'services', label: k('서비스'), kind: 'folder', expandable: true },
      { path: 'system', label: k('시스템'), kind: 'folder', expandable: true },
    ];
  }
  if (parts.length === 1 && parts[0] === 'services') {
    return [
      ...SERVICES.map((one) => ({ path: `services/${one.id}`, label: one.label, kind: 'service' as const, expandable: false, href: `/admin/services/${one.id}` })),
      // 타일 캐시(GeoWebCache REST) — WMTS 타일을 미리 만들고 비운다(components/tile-cache.tsx).
      { path: 'services/tilecache', label: k('타일 캐시'), kind: 'tilecache' as const, expandable: false, href: '/admin/tile-cache' },
    ];
  }
  if (parts.length === 1 && parts[0] === 'system') {
    return SYSTEM_PAGES.flatMap((one) => {
      const page: TreeNode = { path: `system/${one.id}`, label: one.label, kind: one.id, expandable: false, href: `/admin/system/${one.id}` };
      return one.id === 'security' ? [page, { path: 'system/url-checks', label: k('외부 주소 허용 규칙'), kind: 'security', expandable: false, href: PAGE_OF['url-checks'] }] : [page];
    });
  }
  if (parts.length === 1 && parts[0] === 'namespaces') {
    return (await list(connection, 'namespaces', {})).map((name) => ({
      path: `namespaces/${encode(name)}`, label: name, kind: 'namespace', expandable: false, href: catalogHref('namespaces', { name }),
    }));
  }
  if (parts.length === 1 && parts[0] === 'styles') {
    return (await list(connection, 'global-styles', {})).map((name) => ({
      path: `styles/${encode(name)}`, label: name, kind: 'style', expandable: false, href: styleEditorHref({ name }),
    }));
  }
  // 전역 레이어 그룹(/rest/layergroups) — 펼치면 구성원(ws:레이어). 옛 TASTEGEO 처럼 목록이 없으면(404) 빈 폴더.
  if (parts[0] === 'layergroups' && parts.length === 1) {
    let names: string[];
    try { names = await list(connection, 'global-layer-groups', {}); } catch (error) {
      if (error instanceof TasteGeoClientError && error.body.status === 404) return [];
      throw error;
    }
    return names.map((name) => ({
      path: `layergroups/${encode(name)}`, label: name, kind: 'layergroup', expandable: true, href: catalogHref('global-layer-groups', { name }),
    }));
  }
  if (parts[0] === 'layergroups' && parts.length === 2) {
    let document: unknown;
    try {
      document = await tasteGeoJson<unknown>(resourcePath('global-layer-groups', {}, parts[1]), undefined, undefined, connection);
    } catch (error) {
      if (error instanceof TasteGeoClientError && error.body.status === 404) return [];
      throw error;
    }
    return (parseLayerGroup(document)?.members ?? []).map((member) => {
      const bar = member.name.indexOf(':');
      const memberWorkspace = bar > 0 ? member.name.slice(0, bar) : '';
      const local = bar > 0 ? member.name.slice(bar + 1) : member.name;
      return {
        path: `layergroups/${encode(parts[1])}/${encode(member.name)}`, label: member.name, kind: 'layer' as const, expandable: false,
        ...(memberWorkspace ? { href: layerViewHref(memberWorkspace, local) } : {}),
      };
    });
  }
  if (parts[0] !== 'workspaces') throw new TreePathError(k('알 수 없는 노드입니다.'));

  if (parts.length === 1) {
    return (await list(connection, 'workspaces', {})).map((name) => ({
      path: `workspaces/${encode(name)}`, label: name, kind: 'workspace', expandable: true, href: catalogHref('workspaces', { name }),
    }));
  }
  const workspace = parts[1];
  const base = `workspaces/${encode(workspace)}`;
  if (parts.length === 2) {
    // GeoServer 는 외부 WFS 를 데이터스토어로 다루어 별도 목록이 없다.
    return WORKSPACE_FOLDERS.filter((folder) => folder.segment !== 'wfsstores' || connection.kind !== 'geoserver').map((folder) => ({
      path: `${base}/${folder.segment}`, label: folder.label, kind: 'folder', expandable: true, href: catalogHref(folder.resource, { workspace }),
    }));
  }
  const folder = WORKSPACE_FOLDERS.find((one) => one.segment === parts[2]);
  if (!folder) throw new TreePathError(k('알 수 없는 노드입니다.'));
  if (parts.length === 3) {
    return (await list(connection, folder.resource, { workspace })).map((name) => ({
      path: `${base}/${folder.segment}/${encode(name)}`, label: name, kind: folder.leaf, expandable: folder.expandable,
      // 레이어는 상세 화면(지도 · 속성 · 범례)으로, 나머지는 카탈로그 목록의 상세로.
      href: folder.resource === 'layers' ? layerViewHref(workspace, name)
        : folder.resource === 'styles' ? styleEditorHref({ workspace, name })
          : catalogHref(folder.resource, { workspace, name }),
      ...(folder.resource === 'layers' ? { layer: qualifyLayer(workspace, name) } : {}),
      ...(folder.resource === 'layer-groups' ? { group: { workspace, name } } : {}),
    }));
  }
  if (parts.length === 4 && folder.segment === 'layergroups') {
    // 그룹 구성원 — 차례대로. 다른 워크스페이스의 레이어는 ws:이름 그대로 보인다.
    const groupName = parts[3];
    let document: unknown;
    try {
      document = await tasteGeoJson<unknown>(resourcePath('layer-groups', { workspace }, groupName), undefined, undefined, connection);
    } catch (error) {
      if (error instanceof TasteGeoClientError && error.body.status === 404) return [];
      throw error;
    }
    return (parseLayerGroup(document)?.members ?? []).map((member, index) => {
      const bar = member.name.indexOf(':');
      const memberWorkspace = bar > 0 ? member.name.slice(0, bar) : workspace;
      const local = bar > 0 ? member.name.slice(bar + 1) : member.name;
      return {
        path: `${base}/layergroups/${encode(groupName)}/${encode(member.name)}`, label: memberWorkspace === workspace ? local : member.name,
        kind: 'layer' as const, expandable: false, href: layerViewHref(memberWorkspace, local),
        layer: qualifyLayer(workspace, member.name), member: { workspace, group: groupName, index },
      };
    });
  }
  if (parts.length === 4 && folder.expandable) {
    const store = parts[3];
    const child: ResourceId = folder.segment === 'datastores' ? 'feature-types' : folder.segment === 'wmsstores' ? 'wms-layers' : 'coverages';
    return (await list(connection, child, { workspace, store })).map((name) => ({
      path: `${base}/${folder.segment}/${encode(store)}/${encode(name)}`, label: name,
      kind: child === 'feature-types' ? 'featuretype' : child === 'wms-layers' ? 'layer' : 'coverage', expandable: false,
      href: catalogHref(child, { workspace, store, name }),
    }));
  }
  throw new TreePathError(k('알 수 없는 노드입니다.'));
}
