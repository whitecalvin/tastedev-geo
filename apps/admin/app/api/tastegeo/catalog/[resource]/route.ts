import { catalogGuard, catalogueHeaders, writeConnection } from '@/lib/tastegeo/catalog-guard';
import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { createResourcePath, isResourceId, isStyleResource, resourcePath, resourceDefinitions } from '@/lib/tastegeo/resources';
import { scopeSchema, validateResourceName, validateResourcePayload } from '@/lib/tastegeo/schemas';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { STYLE_CONTENT_TYPE, styleFormatOf } from '@/lib/tastegeo/style-format';
import { translatorFor } from '@/lib/i18n/server';
import { captureEdit, recordEdit } from '@/lib/catalog-bundle/edit-snapshot';

export const dynamic = 'force-dynamic';

function scopeFrom(request: Request) {
  const url = new URL(request.url);
  return scopeSchema.parse({ workspace: url.searchParams.get('workspace') || undefined, store: url.searchParams.get('store') || undefined });
}

export async function GET(request: Request, context: { params: Promise<{ resource: string }> }) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const { resource } = await context.params;
    if (!isResourceId(resource)) return Response.json({ status: 404, code: 'NOT_FOUND', message: t('지원하지 않는 리소스입니다.'), details: [] }, { status: 404 });
    // 외부 WMS 저장소에서 아직 게시하지 않은 레이어(components/resource-form.tsx 의 제안 목록).
    const available = resource === 'wms-layers' && new URL(request.url).searchParams.get('list') === 'available';
    const response = await tasteGeoRequest(resourcePath(resource, scopeFrom(request)), {}, available ? new URLSearchParams({ list: 'available' }) : undefined);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', ...catalogueHeaders(response) } });
  } catch (error) { return apiErrorResponse(error); }
}

async function postHandler(request: Request, context: { params: Promise<{ resource: string }> }) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const { resource } = await context.params;
    if (!isResourceId(resource) || !resourceDefinitions[resource].canCreate) return Response.json({ status: 405, code: 'METHOD_NOT_ALLOWED', message: t('이 리소스는 등록할 수 없습니다.'), details: [] }, { status: 405 });
    const body = await request.json() as { name?: string; payload?: unknown };
    const payload = validateResourcePayload(resource, body.payload);
    const name = isStyleResource(resource) ? validateResourceName(body.name) : body.name;
    const target = createResourcePath(resource, scopeFrom(request), name);
    const isStyle = isStyleResource(resource);
    const guarded = await catalogGuard(request, resourcePath(resource, scopeFrom(request)));
    if (guarded instanceof Response) return guarded;
    // 만든 것의 이름 — 스타일은 ?name=, 그 밖은 문서 안의 name. 스냅샷(되돌리면 지움)에 쓴다.
    const scope = scopeFrom(request);
    const wrapper = resourceDefinitions[resource].itemPath[0];
    const created = isStyle ? name : (payload as Record<string, { name?: unknown } | undefined>)?.[wrapper]?.name;
    const captured = typeof created === 'string' && created ? await captureEdit('create', resource, scope, created) : null;
    const response = await tasteGeoRequest(target.path, { method: 'POST', headers: { ...Object.fromEntries(guarded.headers), 'content-type': isStyle ? STYLE_CONTENT_TYPE[styleFormatOf(String(payload))] : 'application/json' }, body: isStyle ? String(payload) : JSON.stringify(payload) }, target.query, await writeConnection(resource, guarded.connection));
    if (typeof created === 'string' && created) await recordEdit('create', resource, scope, created, captured);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = audited(postHandler);
