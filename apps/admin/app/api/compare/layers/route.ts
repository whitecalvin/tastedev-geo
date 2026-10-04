import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { parseLayerNames } from '@/lib/tastegeo/compare';
import { connectionById } from '@/lib/servers/compare-server';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 서버 비교 — 한 연결의 레이어 이름 목록(고르기 칸의 자동 완성).
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const connection = connectionById(new URL(request.url).searchParams.get('server'));
  if (!connection) return Response.json({ status: 404, code: 'NO_SERVER', message: t('연결을 찾지 못했습니다.'), details: [] }, { status: 404 });
  try {
    const response = await tasteGeoRequest('/rest/layers.json', { headers: { accept: 'application/json' } }, undefined, connection);
    return Response.json({ layers: parseLayerNames(await response.json()) }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
