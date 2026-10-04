import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { MVT_FORMAT, vectorTileQuery } from '@/lib/tastegeo/vector-tile';
import { k } from '@/lib/i18n/format';

export const dynamic = 'force-dynamic';

// 벡터 타일 대리 — ?layer=&z=&x=&y= 를 고른 연결의 WMTS GetTile(MVT, EPSG:900913)로 보낸다(레이어 상세 미리보기).
export async function GET(request: Request) {
  const denied = await requireApiUser(); if (denied) return denied;
  const query = vectorTileQuery(new URL(request.url).searchParams);
  if (!query) return Response.json({ status: 400, code: 'INVALID_TILE', message: k('타일 주소가 올바르지 않습니다.'), details: [] }, { status: 400 });
  try {
    const response = await tasteGeoRequest('/gwc/service/wmts', { headers: { accept: MVT_FORMAT } }, query);
    return new Response(response.body, { headers: { 'content-type': response.headers.get('content-type') ?? MVT_FORMAT, 'cache-control': 'private, max-age=30' } });
  } catch (error) { return apiErrorResponse(error); }
}
