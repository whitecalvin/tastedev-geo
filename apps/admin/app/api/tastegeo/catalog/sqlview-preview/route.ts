import { CATALOG_NAME } from '@/lib/tastegeo/names';
import { bounded } from '@/lib/tastegeo/auth';
import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest, TasteGeoClientError } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// SQL 미리 실행 — 피처 타입 양식의 SQL 뷰를 저장 전에 기본값으로 실행해 컬럼과 처음 10행을 본다
// (TASTEGEO REST POST …/datastores/{저장소}/sqlview-preview.json). DB 오류 문구는 그대로 보여 준다.
async function postHandler(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as { workspace?: unknown; store?: unknown; virtualTable?: unknown } | null;
  const workspace = typeof body?.workspace === 'string' && CATALOG_NAME.test(body.workspace) ? body.workspace : null;
  const store = typeof body?.store === 'string' && CATALOG_NAME.test(body.store) ? body.store : null;
  if (!workspace || !store || !body?.virtualTable || typeof body.virtualTable !== 'object') {
    return Response.json({ status: 400, code: 'INVALID_REQUEST', message: t('워크스페이스 · 저장소와 SQL 뷰가 필요합니다.'), details: [] }, { status: 400 });
  }
  try {
    const response = await tasteGeoRequest(`/rest/workspaces/${encodeURIComponent(workspace)}/datastores/${encodeURIComponent(store)}/sqlview-preview.json`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ virtualTable: body.virtualTable }),
    });
    return new Response(response.body, { status: 200, headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) {
    // 서버가 돌려준 DB 오류 문구({"message": …})를 꺼내 보인다.
    if (error instanceof TasteGeoClientError && error.body.status === 400) {
      let message = error.message;
      try { message = (JSON.parse(error.message) as { message?: string }).message ?? message; } catch { /* 글자 그대로 */ }
      return Response.json({ status: 400, code: 'SQL_VIEW_FAILED', message, details: [] }, { status: 400 });
    }
    return apiErrorResponse(error);
  }
}

export const POST = bounded(postHandler);
