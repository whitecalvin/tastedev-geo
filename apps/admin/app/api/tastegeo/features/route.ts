import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const LAYER = /^[A-Za-z_][\w.-]{0,159}:[A-Za-z_][\w.-]{0,159}$/;

// 속성 표 — 레이어 상세 화면이 처음 N개 피처를 GeoJSON 으로 받는다(WFS 2.0.0 GetFeature, 읽기만).
// 래스터 레이어 등 WFS 로 낼 수 없는 레이어는 서버의 오류를 그대로 돌려준다(화면이 「속성 표 없음」으로 보인다).
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const params = new URL(request.url).searchParams;
  const layer = params.get('layer') ?? '';
  const count = Math.min(Math.max(Number.parseInt(params.get('count') ?? '20', 10) || 20, 1), 100);
  if (!LAYER.test(layer)) {
    return Response.json({ status: 400, code: 'INVALID_LAYER', message: t('레이어 이름은 워크스페이스:이름 꼴이어야 합니다.'), details: [] }, { status: 400 });
  }
  try {
    const query = new URLSearchParams({ SERVICE: 'WFS', VERSION: '2.0.0', REQUEST: 'GetFeature', TYPENAMES: layer, COUNT: String(count), OUTPUTFORMAT: 'application/json' });
    const response = await tasteGeoRequest('/wfs', { headers: { accept: 'application/json' } }, query);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
