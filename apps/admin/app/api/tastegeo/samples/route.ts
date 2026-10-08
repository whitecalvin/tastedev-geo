import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

// GeoServer 샘플 데이터 대리 — 고른 연결(TASTEGEO)의 /admin/samples. GET 은 설치본의 샘플과 이미 있는 워크스페이스,
// POST 는 없는 샘플 워크스페이스(topp · sf · tiger · nurc · ne)를 카탈로그에 등록한다(관리자만, lib/auth/roles.ts).

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/samples', { headers: { accept: 'application/json' } });
    return new Response(response.body, { headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = audited(async (request: Request) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/samples', { method: 'POST', headers: { accept: 'application/json' } });
    return new Response(response.body, { status: response.status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
});
