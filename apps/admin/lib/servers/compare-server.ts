import 'server-only';
import { getServerStore } from './active';
import type { ServerConnection } from './connections';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { parseLatLonBox, parseHits, type CompareSide } from '@/lib/tastegeo/compare';
import { parseLayerRest } from '@/lib/tastegeo/layer-detail';
import { k, kf } from '@/lib/i18n/format';

// 서버 비교의 서버 쪽 — 고른 연결과 상관없이 id 로 연결을 찾아 읽기 요청만 보낸다(app/api/compare/*).

export function connectionById(id: string | null): ServerConnection | null {
  if (!id || id.length > 80) return null;
  return getServerStore().get(id) ?? null;
}

async function json(connection: ServerConnection, path: string): Promise<unknown> {
  const response = await tasteGeoRequest(path, { headers: { accept: 'application/json' } }, undefined, connection);
  return response.json();
}

/** 오류 글 — 서버가 준 XML(OWS 예외)이면 태그를 걷어 낸다. */
const message = (error: unknown) => {
  const raw = error && typeof error === 'object' && 'message' in error ? String((error as { message: unknown }).message) : k('요청이 실패했습니다.');
  return raw.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 300) || k('요청이 실패했습니다.');
};

/** 한 연결에서 레이어 하나를 모은다 — REST 레이어 · 원본(피처 타입 또는 커버리지) · WFS 피처 수 · 경위도 범위. */
export async function compareSide(connection: ServerConnection, layerName: string): Promise<CompareSide> {
  const [workspace, name] = layerName.split(':');
  const side: CompareSide = {
    server: { id: connection.id, name: connection.name, kind: connection.kind },
    layer: null, resource: null, resourceKind: null, hits: null, bbox: null, errors: [],
  };
  try {
    side.layer = await json(connection, `/rest/workspaces/${encodeURIComponent(workspace)}/layers/${encodeURIComponent(name)}.json`);
  } catch (error) {
    side.errors.push(kf('레이어: {0}', message(error)));
    return side;
  }
  const resource = parseLayerRest(side.layer)?.resource ?? layerName;
  const resourceName = resource.includes(':') ? resource.split(':')[1] : resource;
  for (const kind of ['featuretypes', 'coverages'] as const) {
    try {
      side.resource = await json(connection, `/rest/workspaces/${encodeURIComponent(workspace)}/${kind}/${encodeURIComponent(resourceName)}.json`);
      side.resourceKind = kind === 'featuretypes' ? 'featuretype' : 'coverage';
      break;
    } catch { /* 다른 종류로 */ }
  }
  if (!side.resource) side.errors.push(k('원본(피처 타입 · 커버리지)을 찾지 못했습니다.'));
  side.bbox = parseLatLonBox(side.resource);
  if (side.resourceKind === 'featuretype') {
    try {
      const query = new URLSearchParams({ SERVICE: 'WFS', VERSION: '2.0.0', REQUEST: 'GetFeature', TYPENAMES: layerName, RESULTTYPE: 'hits' });
      const response = await tasteGeoRequest('/wfs', { headers: { accept: 'application/xml' } }, query, connection);
      side.hits = parseHits(await response.text());
      if (side.hits === null) side.errors.push(k('피처 수 응답을 읽지 못했습니다.'));
    } catch (error) {
      side.errors.push(kf('피처 수: {0}', message(error)));
    }
  }
  return side;
}
