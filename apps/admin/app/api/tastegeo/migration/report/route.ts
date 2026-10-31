import { bounded } from '@/lib/tastegeo/auth';
import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const SOURCE = /^[^./\:][^/\:]{0,127}$/;

// 마이그레이션 — 고른 TASTEGEO 서버가 data_dir 폴더 하나에 실제 가져오기를 돌려 낸 보고(/admin/migration/report).
async function postHandler(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const body = await request.json().catch(() => null) as { source?: unknown } | null;
  const source = typeof body?.source === 'string' ? body.source : '';
  if (!SOURCE.test(source)) return Response.json({ status: 400, code: 'INVALID_SOURCE', message: t('폴더 이름이 올바르지 않습니다.'), details: [] }, { status: 400 });
  try {
    const response = await tasteGeoRequest('/admin/migration/report', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ source }) });
    return new Response(response.body, { headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = bounded(postHandler);
