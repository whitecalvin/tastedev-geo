import type { ServerKind } from '@/lib/servers/kinds';

// 레이어 그룹의 구성원 — 트리의 끌어 놓기(레이어를 그룹에 넣기 · 차례 바꾸기)가 쓴다. 브라우저 · 서버 모두에서 쓴다(node 모듈 없음).
//
// 두 서버 모두 구성원은 publishables.published(이름 목록, ws:레이어)와 같은 길이의 styles.style(없으면 기본 스타일)로 적는다.
//   GeoServer: published 는 하나면 배열이 아닌 객체로 오고 "@type" 을 붙이며, 기본 스타일은 빈 글("")로 둔다.
//   TASTEGEO : published 는 {name}, 기본 스타일은 null.

export type GroupMember = { name: string; style: string | null };
export type LayerGroup = { name: string; workspace: string | null; members: GroupMember[] };

const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : value === undefined || value === null ? [] : [value]);
const nameOf = (value: unknown): string | null => {
  if (typeof value === 'string') return value.trim() || null;
  const name = (value as { name?: unknown } | null)?.name;
  return typeof name === 'string' && name.trim() ? name.trim() : null;
};

/** REST 레이어 그룹 문서(TASTEGEO · GeoServer)를 한 꼴로. 레이어가 아닌 구성원(그룹 안의 그룹)도 이름으로 남긴다. */
export function parseLayerGroup(value: unknown): LayerGroup | null {
  const group = (value as { layerGroup?: Record<string, unknown> } | null)?.layerGroup;
  if (!group || typeof group !== 'object') return null;
  const published = list((group.publishables as { published?: unknown } | undefined)?.published);
  const styles = list((group.styles as { style?: unknown } | undefined)?.style);
  const members = published
    .map((one, index) => ({ name: nameOf(one), style: nameOf(styles[index]) }))
    .filter((one): one is GroupMember => one.name !== null);
  return { name: nameOf(group.name) ?? '', workspace: nameOf(group.workspace), members };
}

/** 레이어를 넣는다 — before 자리(없으면 끝). 이미 있으면 그 자리로 옮긴다(스타일은 따라간다). */
export function placeMember(members: GroupMember[], layer: string, before: number | null): GroupMember[] {
  const existing = members.findIndex((one) => one.name === layer);
  const moving = existing >= 0 ? members[existing] : { name: layer, style: null };
  const rest = members.filter((_, index) => index !== existing);
  let at = before === null ? rest.length : before;
  if (existing >= 0 && before !== null && existing < before) at -= 1;
  at = Math.max(0, Math.min(at, rest.length));
  return [...rest.slice(0, at), moving, ...rest.slice(at)];
}

/** 구성원 하나를 뺀다. */
export function removeMember(members: GroupMember[], layer: string): GroupMember[] {
  return members.filter((one) => one.name !== layer);
}

/** 고친 구성원으로 보낼 문서(PUT) — 서버 종류마다 꼴이 조금 다르다. */
export function groupPayload(kind: ServerKind, group: LayerGroup, members: GroupMember[]): Record<string, unknown> {
  const published = members.map((one) => (kind === 'geoserver' ? { '@type': 'layer', name: one.name } : { name: one.name }));
  const style = members.map((one) => (one.style ? { name: one.style } : kind === 'geoserver' ? '' : null));
  return { layerGroup: { name: group.name, ...(group.workspace ? { workspace: { name: group.workspace } } : {}), publishables: { published }, styles: { style } } };
}

/** ws:레이어 꼴로(이미 워크스페이스가 붙어 있으면 그대로). */
export function qualifyLayer(workspace: string, layer: string): string {
  return layer.includes(':') ? layer : `${workspace}:${layer}`;
}
