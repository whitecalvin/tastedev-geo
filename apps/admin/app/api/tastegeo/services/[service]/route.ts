import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { capabilitiesQuery, isServiceId, services } from '@/lib/tastegeo/capabilities';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { z } from 'zod';
import { translatorFor } from '@/lib/i18n/server';
import { k } from '@/lib/i18n/format';
import { captureServiceEdit, recordServiceEdit } from '@/lib/catalog-bundle/edit-snapshot';

export const dynamic = 'force-dynamic';
const settingsSchema = z.record(z.string(), z.unknown()).refine((value) => Object.keys(value).length === 1, k('서비스 wrapper가 필요합니다.'));

export async function GET(request: Request, context: { params: Promise<{ service: string }> }) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  try {
    const { service } = await context.params;
    if (!isServiceId(service)) return Response.json({ status: 404, code: 'NOT_FOUND', message: t('지원하지 않는 서비스입니다.'), details: [] }, { status: 404 });
    const view = new URL(request.url).searchParams.get('view');
    const response = view === 'capabilities'
      ? await tasteGeoRequest(services[service].endpoint, { headers: { accept: 'application/xml,text/xml' } }, capabilitiesQuery(service))
      : await tasteGeoRequest(`/rest/services/${service}/settings.json`);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? (view === 'capabilities' ? 'application/xml' : 'application/json'), 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

async function putHandler(request: Request, context: { params: Promise<{ service: string }> }) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const { service } = await context.params;
    if (!isServiceId(service)) return Response.json({ status: 404, code: 'NOT_FOUND', message: t('지원하지 않는 서비스입니다.'), details: [] }, { status: 404 });
    const payload = settingsSchema.parse(await request.json());
    const captured = await captureServiceEdit(service);
    const response = await tasteGeoRequest(`/rest/services/${service}/settings.json`, { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(payload) });
    await recordServiceEdit(service, captured);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const PUT = audited(putHandler);
