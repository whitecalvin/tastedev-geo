import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { catalogGuard, catalogueHeaders } from '@/lib/tastegeo/catalog-guard';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { resourcePath } from '@/lib/tastegeo/resources';
import { validateResourceName } from '@/lib/tastegeo/schemas';
import { validGeneration } from '@/lib/tastegeo/feature-save-intent';

export const dynamic = 'force-dynamic';

export const POST = audited(async (request: Request) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    if (request.headers.get('x-tastegeo-catalog-draft') !== '1') return Response.json({ code: 'CATALOG_VERSION_REQUIRED' }, { status: 428 });
    const body = await request.json() as { workspace?: unknown; name?: unknown; generation?: unknown };
    const workspace = validateResourceName(typeof body?.workspace === 'string' ? body.workspace : '');
    const name = validateResourceName(typeof body?.name === 'string' ? body.name : '');
    if (!validGeneration(body?.generation)) return Response.json({ code: 'INVALID_GENERATION' }, { status: 400 });
    const guarded = await catalogGuard(request, resourcePath('datastores', { workspace }, name));
    if (guarded instanceof Response) return guarded;
    const headers = new Headers(guarded.headers);
    headers.set('x-tastegeo-edit-generation', body.generation as string);
    const response = await tasteGeoRequest(`/rest/workspaces/${encodeURIComponent(workspace)}/datastores/${encodeURIComponent(name)}/edit-preparation.json`, {
      method: 'POST', headers,
    }, undefined, guarded.connection);
    return new Response(response.body, { status: response.status, headers: {
      'content-type': response.headers.get('content-type') ?? 'text/plain', ...catalogueHeaders(response),
    } });
  } catch (error) { return apiErrorResponse(error); }
});
