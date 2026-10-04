import type { BundleRoot } from './model';

// 트리 마디 경로(lib/servers/tree.ts) → 내보내기 시작 노드. 경로 칸은 encodeURIComponent 로 적혀 있다.
//   workspaces/<ws>[/datastores|coveragestores/<store>[/<리소스>] | /layers|styles|layergroups/<이름>[/<구성원>]]
//   styles/<이름>(전역 스타일)
// 폴더 · 서비스 · 시스템 마디는 null(묶음으로 옮길 설정이 아니다).
export function bundleRootOfPath(path: string): BundleRoot | null {
  let parts: string[];
  try { parts = path === '' ? [] : path.split('/').map(decodeURIComponent); } catch { return null; }
  if (parts[0] === 'styles' && parts.length === 2) return { kind: 'style', workspace: null, name: parts[1] };
  if (parts[0] !== 'workspaces' || parts.length < 2) return null;
  const [, workspace, folder, name, child] = parts;
  if (parts.length === 2) return { kind: 'workspace', workspace };
  if (!name || parts.length > 5) return null;
  switch (folder) {
    case 'datastores': return child ? { kind: 'featuretype', workspace, store: name, name: child } : { kind: 'datastore', workspace, store: name };
    case 'coveragestores': return child ? { kind: 'coverage', workspace, store: name, name: child } : { kind: 'coveragestore', workspace, store: name };
    case 'layers': return child ? null : { kind: 'layer', workspace, name };
    case 'styles': return child ? null : { kind: 'style', workspace, name };
    case 'layergroups': {
      if (!child) return { kind: 'layergroup', workspace, name };
      // 그룹 구성원 — ws:레이어 이거나 그룹 워크스페이스의 레이어.
      const colon = child.indexOf(':');
      return colon > 0 ? { kind: 'layer', workspace: child.slice(0, colon), name: child.slice(colon + 1) } : { kind: 'layer', workspace, name: child };
    }
    default: return null;
  }
}

/** 시작 노드의 읽기 좋은 이름 — 파일 이름 · 알림에. */
export function bundleRootLabel(root: BundleRoot): string {
  switch (root.kind) {
    case 'server': return 'server';
    case 'workspace': return root.workspace;
    case 'datastore': case 'coveragestore': return `${root.workspace}:${root.store}`;
    case 'featuretype': case 'coverage': return `${root.workspace}:${root.store}:${root.name}`;
    case 'layer': case 'layergroup': return `${root.workspace}:${root.name}`;
    case 'style': return root.workspace ? `${root.workspace}:${root.name}` : root.name;
  }
}
