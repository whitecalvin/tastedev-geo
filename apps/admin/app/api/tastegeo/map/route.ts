import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

const allowed = new Set(['SERVICE', 'VERSION', 'REQUEST', 'LAYERS', 'QUERY_LAYERS', 'STYLES', 'CRS', 'SRS', 'BBOX', 'WIDTH', 'HEIGHT', 'FORMAT', 'TRANSPARENT', 'INFO_FORMAT', 'I', 'J', 'X', 'Y', 'FEATURE_COUNT',
  // GetLegendGraphic(레이어 상세의 범례)
  'LAYER', 'STYLE', 'RULE', 'SCALE', 'LEGEND_OPTIONS']);

export async function GET(request: Request) {
  const denied = await requireApiUser(); if (denied) return denied;
  try {
    const source = new URL(request.url).searchParams;
    const query = new URLSearchParams();
    for (const [key, value] of source) {
      const upper = key.toUpperCase();
      if (allowed.has(upper) && value.length <= 2_048) query.set(upper, value);
    }
    query.set('SERVICE', 'WMS');
    if (!query.has('REQUEST')) query.set('REQUEST', 'GetMap');
    const response = await tasteGeoRequest('/wms', { headers: { accept: 'image/png,application/json,text/plain,application/xml' } }, query);
    const contentType = response.headers.get('content-type') ?? 'application/octet-stream';
    return new Response(response.body, { status: response.status, headers: { 'content-type': contentType, 'cache-control': 'private, max-age=30' } });
  } catch (error) { return apiErrorResponse(error); }
}
