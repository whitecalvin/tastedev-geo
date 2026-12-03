import { attachmentHeader, LAYER_NAME } from '@/lib/tastegeo/names';
import { copyDownloadHeaders } from '@/lib/servers/server-response-version';
import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { featureDownload } from '@/lib/tastegeo/feature-download';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 피처 내려받기 — 레이어의 피처를 고른 형식(GeoJSON · CSV · GML · KML · Shapefile ZIP · GeoPackage)으로 받아 그대로 넘긴다.
// 서버의 개수 · 크기 한도가 그대로 걸리고, 서버가 파일 이름을 주지 않으면 레이어 이름으로 붙인다.
export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const params = new URL(request.url).searchParams;
  const layer = params.get('layer') ?? '';
  if (!LAYER_NAME.test(layer)) {
    return Response.json({ status: 400, code: 'INVALID_LAYER', message: t('레이어 이름은 워크스페이스:이름 꼴이어야 합니다.'), details: [] }, { status: 400 });
  }
  const download = featureDownload(layer, params.get('format') ?? '');
  if (!download) {
    return Response.json({ status: 400, code: 'INVALID_FORMAT', message: t('모르는 내려받기 형식입니다.'), details: [] }, { status: 400 });
  }
  try {
    const response = await tasteGeoRequest('/wfs', { signal: request.signal, headers: { accept: '*/*' } }, download.query, undefined, 'download');
    const headers = new Headers({ 'content-type': response.headers.get('content-type') ?? 'application/octet-stream', 'cache-control': 'no-store' });
    if (response.ok) headers.set('content-disposition', response.headers.get('content-disposition') ?? attachmentHeader(download.filename));
    copyDownloadHeaders(response, headers);
    return new Response(response.body, { status: response.status, headers });
  } catch (error) { return apiErrorResponse(error); }
}
