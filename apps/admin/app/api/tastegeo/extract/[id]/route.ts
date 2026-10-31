import { copyDownloadHeaders } from '@/lib/servers/server-response-version';
import { apiErrorResponse, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { validExecutionId } from '@/lib/tastegeo/wps';

export const dynamic = 'force-dynamic';

// 추출한 파일 받기 — /wps?request=GetExecutionResult(그대로 흘려 보낸다).

export async function GET(request: Request, context: { params: Promise<{ id: string }> }) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const { id } = await context.params;
  if (!validExecutionId(id)) return Response.json({ status: 400, code: 'INVALID_REQUEST', message: 'invalid execution id', details: [] }, { status: 400 });
  try {
    const query = new URLSearchParams({ service: 'WPS', version: '1.0.0', request: 'GetExecutionResult', executionId: id });
    const response = await tasteGeoRequest('/wps', { signal: request.signal, headers: { accept: '*/*' } }, query, undefined, 'download');
    const headers = new Headers({ 'content-type': response.headers.get('content-type') ?? 'application/octet-stream', 'cache-control': 'no-store' });
    headers.set('content-disposition', response.headers.get('content-disposition') ?? `attachment; filename=extract-${id}`);
    copyDownloadHeaders(response, headers);
    return new Response(response.body, { status: response.status, headers });
  } catch (error) { return apiErrorResponse(error); }
}
