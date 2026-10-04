import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { isResourceId, resourcePath, isStyleResource } from '@/lib/tastegeo/resources';
import { scopeSchema, validateResourceName, validateResourcePayload } from '@/lib/tastegeo/schemas';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

function scopeAndQuery(request: Request) {
  const url = new URL(request.url);
  const scope = scopeSchema.parse({ workspace: url.searchParams.get('workspace') || undefined, store: url.searchParams.get('store') || undefined });
  const query = new URLSearchParams();
  for (const key of ['recurse', 'purge', 'quiet']) if (url.searchParams.has(key)) query.set(key, url.searchParams.get(key)!);
  return { scope, query };
}

async function forward(request: Request, context: { params: Promise<{ resource: string; name: string }> }, method: 'GET' | 'PUT' | 'DELETE') {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const { resource, name: rawName } = await context.params;
    if (!isResourceId(resource)) return Response.json({ status: 404, code: 'NOT_FOUND', message: t('지원하지 않는 리소스입니다.'), details: [] }, { status: 404 });
    const name = validateResourceName(rawName);
    const { scope, query } = scopeAndQuery(request);
    const rawStyle = isStyleResource(resource) && (method === 'PUT' || new URL(request.url).searchParams.get('format') === 'sld');
    const init: RequestInit = { method, headers: { accept: rawStyle ? 'application/vnd.ogc.sld+xml' : 'application/json' } };
    if (method === 'PUT') {
      const body = await request.json() as { payload?: unknown };
      const payload = validateResourcePayload(resource, body.payload);
      init.headers = { ...init.headers, 'content-type': rawStyle ? 'application/vnd.ogc.sld+xml' : 'application/json' };
      init.body = rawStyle ? String(payload) : JSON.stringify(payload);
    }
    const response = await tasteGeoRequest(resourcePath(resource, scope, name, rawStyle), init, query);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? (rawStyle ? 'application/xml' : 'application/json'), 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const GET = (request: Request, context: { params: Promise<{ resource: string; name: string }> }) => forward(request, context, 'GET');
export const PUT = audited((request: Request, context: { params: Promise<{ resource: string; name: string }> }) => forward(request, context, 'PUT'));
export const DELETE = audited((request: Request, context: { params: Promise<{ resource: string; name: string }> }) => forward(request, context, 'DELETE'));
