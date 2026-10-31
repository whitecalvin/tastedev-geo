import { copyDownloadHeaders } from '@/lib/servers/server-response-version';
import { bounded } from '@/lib/tastegeo/auth';
import { apiErrorResponse, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const MAX_BODY = 16 * 1024;

// 지도 인쇄 — 고른 연결(TASTEGEO)의 POST /rest/print 로 쪽 하나를 PDF 로 받아 그대로 넘긴다.
// 문서 검사는 서버가 한다(레이어 · 범위 · 축척 · 용지 · 해상도). 서버의 축척 · 해상도 머리글도 함께 넘긴다.
async function postHandler(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.text();
  if (!body || body.length > MAX_BODY) return Response.json({ status: 400, code: 'INVALID_REQUEST', message: t('요청이 올바르지 않습니다.'), details: [] }, { status: 400 });
  try { JSON.parse(body); } catch { return Response.json({ status: 400, code: 'INVALID_REQUEST', message: t('요청이 올바르지 않습니다.'), details: [] }, { status: 400 }); }
  try {
    const response = await tasteGeoRequest('/rest/print', { method: 'POST', signal: request.signal, headers: { 'content-type': 'application/json', accept: 'application/pdf, image/png' }, body }, undefined, undefined, 'download');
    const headers = new Headers({ 'content-type': response.headers.get('content-type') ?? 'application/octet-stream', 'cache-control': 'no-store' });
    for (const name of ['content-disposition', 'x-print-scale', 'x-print-dpi', 'x-print-bbox']) {
      const value = response.headers.get(name);
      if (value) headers.set(name, value);
    }
    copyDownloadHeaders(response, headers);
    return new Response(response.body, { status: response.status, headers });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = bounded(postHandler, MAX_BODY);
