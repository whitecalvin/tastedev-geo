import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

function forward(response: Response): Response {
  return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
}

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    return forward(await tasteGeoRequest('/rest/security/acl/catalog.json', { headers: { accept: 'application/json' } }));
  } catch (error) { return apiErrorResponse(error); }
}

export const PUT = audited(async (request: Request) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  const body: unknown = await request.json().catch(() => null);
  if (!body || typeof body !== 'object' || Array.isArray(body) || Object.keys(body).length !== 1 || !('mode' in body) || typeof body.mode !== 'string' || !['HIDE', 'CHALLENGE', 'MIXED'].includes(body.mode)) {
    return Response.json({ status: 400, code: 'INVALID_CATALOG_MODE', message: translatorFor(request)('요청이 올바르지 않습니다.'), details: [] }, { status: 400 });
  }
  try {
    return forward(await tasteGeoRequest('/rest/security/acl/catalog.json', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }));
  } catch (error) { return apiErrorResponse(error); }
});
