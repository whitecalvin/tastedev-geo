import type { ResourceId } from './resources';
import { resourceDefinitions } from './resources';
import { k, kf } from '@/lib/i18n/format';

// 묶음 작업(components/bulk-actions.tsx)의 규칙 — 시험이 함께 쓴다. 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.
// 여러 카탈로그 객체를 한 번에 지우거나(레이어는) 기본 스타일을 바꾼다. 요청은 관리 API 를 하나씩 차례로 부른다.

export type BulkItem = { resource: ResourceId; workspace?: string; store?: string; name: string };
export type BulkRequest = { url: string; method: 'DELETE' | 'PUT'; body?: string };

/** 같은 묶음으로 다룰 수 있는지 — 한 종류(자원)여야 한다. */
export function bulkKind(items: BulkItem[]): ResourceId | null {
  const kinds = new Set(items.map((one) => one.resource));
  return items.length > 0 && kinds.size === 1 ? items[0].resource : null;
}

function scopeQuery(item: BulkItem, extra: Record<string, string> = {}): string {
  const query = new URLSearchParams();
  if (item.workspace) query.set('workspace', item.workspace);
  if (item.store) query.set('store', item.store);
  for (const [key, value] of Object.entries(extra)) query.set(key, value);
  const text = query.toString();
  return text ? `?${text}` : '';
}

/** 지우기 요청. recurse 는 딸린 것까지(저장소 → 피처 타입 · 레이어, 레이어 → 원본 등). */
export function deleteRequest(item: BulkItem, recurse: boolean): BulkRequest {
  return { method: 'DELETE', url: `/api/tastegeo/catalog/${item.resource}/${encodeURIComponent(item.name)}${scopeQuery(item, recurse ? { recurse: 'true' } : {})}` };
}

/** 레이어의 기본 스타일 바꾸기 요청. 스타일 이름은 워크스페이스 스타일이면 ws:이름, 전역이면 이름. */
export function styleRequest(item: BulkItem, style: string): BulkRequest {
  if (item.resource !== 'layers') throw new Error(k('기본 스타일은 레이어만 바꿉니다.'));
  return {
    method: 'PUT',
    url: `/api/tastegeo/catalog/layers/${encodeURIComponent(item.name)}${scopeQuery(item)}`,
    body: JSON.stringify({ payload: { layer: { defaultStyle: { name: style } } } }),
  };
}

/** 고를 수 있는 스타일 이름 — 워크스페이스 스타일(ws:이름)과 전역 스타일(이름), 겹침 없이 차례대로. */
export function styleChoices(workspaceStyles: Array<{ workspace: string; names: string[] }>, globalStyles: string[]): Array<{ value: string; label: string }> {
  const seen = new Set<string>();
  const out: Array<{ value: string; label: string }> = [];
  for (const group of workspaceStyles) {
    for (const name of [...group.names].sort((a, b) => a.localeCompare(b))) {
      const value = `${group.workspace}:${name}`;
      if (!seen.has(value)) { seen.add(value); out.push({ value, label: `${name} (${group.workspace})` }); }
    }
  }
  for (const name of [...globalStyles].sort((a, b) => a.localeCompare(b))) {
    if (!seen.has(name)) { seen.add(name); out.push({ value: name, label: kf('{0} (전역)', name) }); }
  }
  return out;
}

/** 이 종류를 지울 때 「딸린 것까지」를 보일지와 그 설명. */
export function recurseHint(resource: ResourceId): string | null {
  switch (resource) {
    case 'workspaces': return k('워크스페이스 안의 저장소 · 레이어 · 스타일까지 지웁니다.');
    case 'datastores': case 'coverage-stores': return k('저장소에 딸린 피처 타입 · 커버리지와 레이어까지 지웁니다.');
    case 'feature-types': case 'coverages': return k('이것으로 게시한 레이어까지 지웁니다.');
    case 'wms-stores': case 'wfs-stores': return k('외부 저장소로 게시한 레이어까지 지웁니다.');
    case 'wms-layers': return k('외부 WMS 레이어는 게시한 레이어와 함께 지워야 합니다.');
    case 'layers': return k('레이어의 원본(피처 타입 · 커버리지)까지 지웁니다.');
    default: return null;
  }
}

export function bulkLabel(resource: ResourceId): string {
  return resourceDefinitions[resource].singular;
}
