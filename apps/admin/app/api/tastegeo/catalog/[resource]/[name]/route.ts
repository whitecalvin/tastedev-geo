import { catalogGuard, catalogueHeaders, writeConnection } from '@/lib/tastegeo/catalog-guard';
import { audited, auditBefore, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { isResourceId, resourcePath, isStyleResource } from '@/lib/tastegeo/resources';
import { scopeSchema, validateResourceName, validateResourcePayload } from '@/lib/tastegeo/schemas';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { STYLE_CONTENT_TYPE, styleFormatOf } from '@/lib/tastegeo/style-format';
import { translatorFor } from '@/lib/i18n/server';
import { captureEdit, recordEdit } from '@/lib/catalog-bundle/edit-snapshot';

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
    const guarded = method === 'GET' ? { headers: new Headers(), connection: undefined } : await catalogGuard(request, resourcePath(resource, scope, name, rawStyle), query);
    if (guarded instanceof Response) return guarded;
    const init: RequestInit = { method, headers: { accept: rawStyle ? 'application/vnd.ogc.sld+xml' : 'application/json' } };
    if (method === 'PUT') {
      const body = await request.json() as { payload?: unknown };
      const payload = validateResourcePayload(resource, body.payload);
      init.headers = { ...init.headers, 'content-type': rawStyle ? STYLE_CONTENT_TYPE[styleFormatOf(String(payload))] : 'application/json' };
      init.body = rawStyle ? String(payload) : JSON.stringify(payload);
    }
    const outgoing = new Headers(init.headers);
    for (const [key, value] of guarded.headers) outgoing.set(key, value);
    init.headers = outgoing;
    if (method !== 'GET') {
      // 감사 기록의 「전」 — 바꾸기 전 서버의 문서(스타일 고치기는 SLD 원문). 못 받아도 바꾸기는 그대로 한다.
      try {
        const before = await tasteGeoRequest(resourcePath(resource, scope, name, rawStyle), { headers: { accept: rawStyle ? 'application/vnd.ogc.sld+xml' : 'application/json' } });
        auditBefore(request, await before.text());
      } catch { /* 없거나 못 읽음 */ }
    }
    // 스냅샷(가져오기 기록에서 되돌림) — 고치기는 그 항목, 지우기는 그 아래 전부의 이전 상태.
    const kind = method === 'PUT' ? 'update' as const : 'delete' as const;
    const captured = method === 'GET' ? null : await captureEdit(kind, resource, scope, name);
    const response = await tasteGeoRequest(resourcePath(resource, scope, name, rawStyle), init, query, method === 'PUT' ? await writeConnection(resource, guarded.connection) : guarded.connection);
    if (method !== 'GET') await recordEdit(kind, resource, scope, name, captured);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? (rawStyle ? 'application/xml' : 'application/json'), ...catalogueHeaders(response) } });
  } catch (error) { return apiErrorResponse(error); }
}

export const GET = (request: Request, context: { params: Promise<{ resource: string; name: string }> }) => forward(request, context, 'GET');
export const PUT = audited((request: Request, context: { params: Promise<{ resource: string; name: string }> }) => forward(request, context, 'PUT'));
export const DELETE = audited((request: Request, context: { params: Promise<{ resource: string; name: string }> }) => forward(request, context, 'DELETE'));
