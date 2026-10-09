import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { parseExecutionStatus, validExecutionId } from '@/lib/tastegeo/wps';

export const dynamic = 'force-dynamic';

// WPS 백그라운드 실행 하나 — /rest/wps/executions/{id}.
//   GET     상태 {status, percent, result, message}
//   DELETE  멈추고 지운다

type Context = { params: Promise<{ id: string }> };

const invalid = () => Response.json({ status: 400, code: 'INVALID_REQUEST', message: 'invalid execution id', details: [] }, { status: 400 });

export async function GET(request: Request, context: Context) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const { id } = await context.params;
  if (!validExecutionId(id)) return invalid();
  try {
    const response = await tasteGeoRequest(`/rest/wps/executions/${encodeURIComponent(id)}`, { headers: { accept: 'application/xml' } });
    const status = parseExecutionStatus(await response.text());
    return Response.json({ ...status, result: status.result === null ? null : status.result.slice(0, 2 * 1024 * 1024) }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const DELETE = audited(async (request: Request, context: Context) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  const { id } = await context.params;
  if (!validExecutionId(id)) return invalid();
  try {
    await tasteGeoRequest(`/rest/wps/executions/${encodeURIComponent(id)}`, { method: 'DELETE' });
    return new Response(null, { status: 204 });
  } catch (error) { return apiErrorResponse(error); }
});
