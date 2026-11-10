import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { validFeatureId } from '@/lib/tastegeo/feature-edit';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const LAYER = /^[A-Za-z_][\w.-]{0,159}:[A-Za-z_][\w.-]{0,159}$/;
const BBOX = /^-?\d+(?:\.\d+)?(?:,-?\d+(?:\.\d+)?){3}$/;
const SRS = /^EPSG:\d{4,6}$/;
const IDS = /^[A-Za-z0-9_.:-]{1,512}(?:,[A-Za-z0-9_.:-]{1,512}){0,199}$/;

// 속성 표 — 레이어 상세 화면이 처음 N개 피처를 GeoJSON 으로 받는다(WFS 2.0.0 GetFeature, 읽기만).
// 래스터 레이어 등 WFS 로 낼 수 없는 레이어는 서버의 오류를 그대로 돌려준다(화면이 「속성 표 없음」으로 보인다).
// 피처 편집은 bbox(지도 범위) · srsName(지도 좌표계) · ids(충돌 확인용 피처 ID)를 더 보낸다.
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const params = new URL(request.url).searchParams;
  const layer = params.get('layer') ?? '';
  const count = Math.min(Math.max(Number.parseInt(params.get('count') ?? '20', 10) || 20, 1), 500);
  const bbox = params.get('bbox');
  const srsName = params.get('srsName');
  const ids = params.get('ids');
  let literalIds: string[] | null = null;
  if (params.has('idsJson')) {
    try {
      const parsed: unknown = JSON.parse(params.get('idsJson')!);
      if (ids !== null || !Array.isArray(parsed) || !parsed.length || parsed.length > 200
        || !parsed.every((id): id is string => typeof id === 'string' && validFeatureId(id))) throw new Error();
      literalIds = parsed;
    } catch {
      return Response.json({ status: 400, code: 'INVALID_REQUEST', message: t('요청이 올바르지 않습니다.'), details: [] }, { status: 400 });
    }
  }
  if ((bbox && !BBOX.test(bbox)) || (srsName && !SRS.test(srsName)) || (ids && !IDS.test(ids))) {
    return Response.json({ status: 400, code: 'INVALID_REQUEST', message: t('요청이 올바르지 않습니다.'), details: [] }, { status: 400 });
  }
  if (!LAYER.test(layer)) {
    return Response.json({ status: 400, code: 'INVALID_LAYER', message: t('레이어 이름은 워크스페이스:이름 꼴이어야 합니다.'), details: [] }, { status: 400 });
  }
  try {
    if (literalIds) {
      const xmlEscape = (value: string) => value.replace(/[&<>"']/g, character => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&apos;' })[character]!);
      const filter = `<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0">${literalIds.map(id => `<fes:ResourceId rid="${xmlEscape(id)}"/>`).join('')}</fes:Filter>`;
      const query = new URLSearchParams({ SERVICE: 'WFS', VERSION: '2.0.0', REQUEST: 'GetFeature', TYPENAMES: layer, COUNT: String(count), OUTPUTFORMAT: 'application/json', FILTER: filter, SRSNAME: srsName ?? 'EPSG:4326' });
      const response = await tasteGeoRequest('/wfs', { headers: { accept: 'application/json' } }, query);
      return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
    }
    const query = new URLSearchParams({ SERVICE: 'WFS', VERSION: '2.0.0', REQUEST: 'GetFeature', TYPENAMES: layer, COUNT: String(count), OUTPUTFORMAT: 'application/json' });
    if (srsName) query.set('SRSNAME', srsName);
    if (ids) query.set('RESOURCEID', ids);
    else if (bbox) query.set('BBOX', `${bbox},${srsName ?? 'EPSG:4326'}`);
    const response = await tasteGeoRequest('/wfs', { headers: { accept: 'application/json' } }, query);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
