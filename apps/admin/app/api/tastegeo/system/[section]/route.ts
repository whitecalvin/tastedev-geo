import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { dangerConfirmationSchema } from '@/lib/tastegeo/schemas';
import { translatorFor } from '@/lib/i18n/server';
import { z } from 'zod';

export const dynamic = 'force-dynamic';

const paths = {
  status: '/rest/about/system-status.json',
  settings: '/rest/settings.json',
  contact: '/rest/settings/contact.json',
  logging: '/rest/logging.json',
  security: '/rest/security/acl/catalog.json',
  roles: '/rest/security/roles.json',
} as const;

export async function GET(_request: Request, context: { params: Promise<{ section: string }> }) {
  const t = translatorFor(_request);
  const denied = await requireApiUser(_request); if (denied) return denied;
  try {
    const { section } = await context.params;
    if (!Object.hasOwn(paths, section)) return Response.json({ status: 404, code: 'NOT_FOUND', message: t('지원하지 않는 시스템 항목입니다.'), details: [] }, { status: 404 });
    const response = await tasteGeoRequest(paths[section as keyof typeof paths]);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

async function postHandler(request: Request, context: { params: Promise<{ section: string }> }) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const { section } = await context.params;
    if (section !== 'operations') return Response.json({ status: 405, code: 'METHOD_NOT_ALLOWED', message: t('지원하지 않는 작업입니다.'), details: [] }, { status: 405 });
    const { confirmation } = dangerConfirmationSchema.parse(await request.json());
    const response = await tasteGeoRequest(`/rest/${confirmation.toLowerCase()}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}' });
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json' } });
  } catch (error) { return apiErrorResponse(error); }
}

const contactSchema = z.object({ contact: z.record(z.string().max(64), z.string().max(2048)) });

async function putHandler(request: Request, context: { params: Promise<{ section: string }> }) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const { section } = await context.params;
    if (section !== 'contact') return Response.json({ status: 405, code: 'METHOD_NOT_ALLOWED', message: t('지원하지 않는 작업입니다.'), details: [] }, { status: 405 });
    const payload = contactSchema.parse(await request.json());
    await tasteGeoRequest('/rest/settings/contact', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(payload) });
    return Response.json({ ok: true });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = audited(postHandler);
export const PUT = audited(putHandler);
