import { bounded } from '@/lib/tastegeo/auth';
import { apiErrorResponse, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

// SSO 토큰 시험 — 붙여 넣은 JWT 를 서버가 지금 설정으로 검증한 결과({valid, user, roles} 또는 {valid, error}).
// 토큰은 비밀이라 감사 기록에 남기지 않는다(바꾸는 요청이 아니다).

async function postHandler(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as { token?: unknown } | null;
  const token = typeof body?.token === 'string' ? body.token.trim().slice(0, 16_384) : '';
  try {
    const response = await tasteGeoRequest('/rest/security/jwt/test.json', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ token }) });
    return new Response(response.body, { status: response.status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = bounded(postHandler);
