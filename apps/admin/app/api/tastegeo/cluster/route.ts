import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';

export const dynamic = 'force-dynamic';

// 클러스터 설정 맞추기 대리 — 고른 연결(TASTEGEO)의 /admin/cluster. GET 은 이 서버 이름 · 적용한 판 · 공유 상태 파일의 판,
// POST 는 공유 상태 파일을 지금 확인해 다른 서버가 쓴 새 판을 받는다(관리자만, lib/auth/roles.ts).

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/cluster', { headers: { accept: 'application/json' } });
    return new Response(response.body, { headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = audited(async (request: Request) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/admin/cluster/sync', { method: 'POST', headers: { accept: 'application/json' } });
    return new Response(response.body, { status: response.status, headers: { 'content-type': 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
});
