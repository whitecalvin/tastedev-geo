import { apiErrorResponse, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { classifyQuery, type ClassMethodId, type RampId } from '@/lib/tastegeo/classify';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 주제도 자동 분류 — 고른 연결의 /rest/sldservice/{레이어}/classify.json(TASTEGEO · GeoServer sldService).
//   GET ?layer=ws:name&attribute=&method=&intervals=&ramp=&reverse=&startColor=&endColor=
//   → {attribute, method, geometry, rules:[{title, filter, color, count}], sld}
// 서버의 스타일 읽기 권한과 그 레이어의 WFS 읽기 권한이 필요하다. 아무것도 바꾸지 않는다.

export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const params = new URL(request.url).searchParams;
  const layer = params.get('layer') ?? '';
  const query = classifyQuery({
    layer,
    attribute: params.get('attribute') ?? '',
    method: (params.get('method') ?? 'equalInterval') as ClassMethodId,
    intervals: Number.parseInt(params.get('intervals') ?? '5', 10),
    ramp: (params.get('ramp') ?? 'red') as RampId,
    reverse: params.get('reverse') === 'true',
    startColor: params.get('startColor') ?? undefined,
    endColor: params.get('endColor') ?? undefined,
  });
  if (!query) return Response.json({ status: 400, code: 'INVALID_REQUEST', message: t('분류 조건이 올바르지 않습니다.'), details: [] }, { status: 400 });
  try {
    const response = await tasteGeoRequest(`/rest/sldservice/${encodeURIComponent(layer)}/classify.json`, { headers: { accept: 'application/json' } }, query);
    return new Response(response.body, { status: response.status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
