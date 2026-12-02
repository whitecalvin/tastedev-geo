import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { TasteGeoClientError, tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

// 요청 제한 — 고른 연결(TASTEGEO)의 /admin/control-flow. GET 은 규칙 본문과 규칙별 실행 중 · 대기 · 거부 수,
// PUT {text, previous} 은 저장하고 바로 적용한다(관리자만). 규칙에 문제가 있으면 422 {problems} 를 그대로 돌려준다.

const json = { 'content-type': 'application/json', 'cache-control': 'no-store' };

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/control-flow');
    return new Response(response.body, { headers: json });
  } catch (error) { return apiErrorResponse(error); }
}

export const PUT = audited(async (request: Request) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/control-flow', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: await request.text() });
    return new Response(response.body, { headers: json });
  } catch (error) {
    if (error instanceof TasteGeoClientError && error.body.status === 422 && error.body.message.startsWith('{"problems"')) {
      return new Response(error.body.message, { status: 422, headers: json });
    }
    return apiErrorResponse(error);
  }
});
