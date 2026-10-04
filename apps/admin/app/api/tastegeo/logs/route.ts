import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { logQueryProblem } from '@/lib/tastegeo/server-log';

export const dynamic = 'force-dynamic';

// 서버 로그 대리 — 고른 연결의 /admin/logs(TASTEGEO 의 최근 로그 고리)로 보낸다(components/server-log.tsx).
// 질의는 after · level · q · limit 만 넘긴다.

export async function GET(request: Request) {
  const denied = await requireApiUser(); if (denied) return denied;
  try {
    const params = new URL(request.url).searchParams;
    const problem = logQueryProblem(params);
    if (problem) return Response.json({ status: 400, code: 'INVALID_LOG_QUERY', message: problem, details: [] }, { status: 400 });
    const query = params.toString();
    const response = await tasteGeoRequest(`/admin/logs${query ? `?${query}` : ''}`, { headers: { accept: 'application/json' } });
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
