import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { connectionById } from '@/lib/servers/compare-server';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const allowed = new Set(['LAYERS', 'STYLES', 'VERSION', 'SRS', 'CRS', 'BBOX', 'WIDTH', 'HEIGHT', 'FORMAT', 'TRANSPARENT']);

// 서버 비교 — 연결 하나에 WMS GetMap 을 보내 그림을 그대로 돌려준다(두 서버를 같은 범위 · 크기로 그려 맞댄다).
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const source = new URL(request.url).searchParams;
  const connection = connectionById(source.get('server'));
  if (!connection) return Response.json({ status: 404, code: 'NO_SERVER', message: t('연결을 찾지 못했습니다.'), details: [] }, { status: 404 });
  const query = new URLSearchParams({ SERVICE: 'WMS', REQUEST: 'GetMap' });
  for (const [key, value] of source) {
    const upper = key.toUpperCase();
    if (allowed.has(upper) && value.length <= 2_048) query.set(upper, value);
  }
  const width = Number(query.get('WIDTH')); const height = Number(query.get('HEIGHT'));
  if (!(width > 0 && width <= 1024 && height > 0 && height <= 1024)) return Response.json({ status: 400, code: 'INVALID_SIZE', message: t('그림 크기는 1~1024 입니다.'), details: [] }, { status: 400 });
  try {
    const response = await tasteGeoRequest('/wms', { headers: { accept: 'image/png' } }, query, connection);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/octet-stream', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
