import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { mapQuery } from '@/lib/tastegeo/map-query';

export const dynamic = 'force-dynamic';

export async function GET(request: Request) {
  const denied = await requireApiUser(); if (denied) return denied;
  try {
    const source = new URL(request.url).searchParams;
    const query = mapQuery(source);
    const response = await tasteGeoRequest('/wms', { headers: { accept: 'image/png,application/json,text/plain,application/xml' } }, query);
    const contentType = response.headers.get('content-type') ?? 'application/octet-stream';
    return new Response(response.body, { status: response.status, headers: { 'content-type': contentType, 'cache-control': 'private, max-age=30' } });
  } catch (error) { return apiErrorResponse(error); }
}
