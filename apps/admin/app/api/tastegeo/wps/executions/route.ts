import { apiErrorResponse, requireApiUser } from '@/lib/tastegeo/auth';
import { TasteGeoClientError, tasteGeoRequest } from '@/lib/tastegeo/client';
import { parseExecutions } from '@/lib/tastegeo/wps';

export const dynamic = 'force-dynamic';

// WPS 백그라운드 실행 목록 — 고른 연결의 /rest/wps/executions(TASTEGEO). 최근 것부터.
//   GET  [{id, process, owner, status, percent, message, created, finished}]

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/rest/wps/executions.json', { headers: { accept: 'application/json' } });
    return Response.json(parseExecutions(await response.json()), { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    if (error instanceof TasteGeoClientError && error.body.status === 404) return Response.json([], { headers: { 'cache-control': 'no-store' } });
    return apiErrorResponse(error);
  }
}
