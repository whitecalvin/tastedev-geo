import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';
import { stateRestoreMode } from '@/lib/tastegeo/state-restore';

export const dynamic = 'force-dynamic';

// 백업 · 복원 대리 — 고른 연결의 /admin/state(TASTEGEO 카탈로그 · 서비스 설정 문서). GET 받기, POST 복원(?dryRun=true 는 검사만).

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/state', { headers: { accept: 'application/json' } });
    return new Response(response.body, { headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

async function postHandler(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const mode = stateRestoreMode(new URL(request.url).search);
  if (mode === 'invalid') return Response.json({ status: 400, code: 'INVALID_RESTORE_MODE', message: t('요청이 올바르지 않습니다.'), details: [] }, { status: 400, headers: { 'cache-control': 'no-store' } });
  const dryRun = mode === 'check';
  const body = await request.text();
  if (body.length > 16 * 1024 * 1024) return Response.json({ status: 413, code: 'TOO_LARGE', message: t('백업이 너무 큽니다.'), details: [] }, { status: 413 });
  try {
    const response = await tasteGeoRequest(`/admin/state${dryRun ? '?dryRun=true' : ''}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body });
    return new Response(response.body, { status: response.status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = audited(postHandler);
