import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { TasteGeoClientError, tasteGeoRequest } from '@/lib/tastegeo/client';
import { jwtSettingsDocument, jwtSettingsProblem, parseJwtSettings } from '@/lib/tastegeo/jwt-settings';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// SSO(JWT · OIDC) 설정 — 고른 연결의 /rest/security/jwt.json(TASTEGEO).
//   GET 설정(없으면 {enabled:false}) · PUT 저장 · DELETE 지우기. 바꾸기는 관리자만(감사 기록에 남는다).

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/rest/security/jwt.json', { headers: { accept: 'application/json' } });
    return Response.json(parseJwtSettings(await response.json()), { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    if (error instanceof TasteGeoClientError && error.body.status === 404) return Response.json({ unsupported: true }, { headers: { 'cache-control': 'no-store' } });
    return apiErrorResponse(error);
  }
}

export const PUT = audited(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const settings = parseJwtSettings(await request.json().catch(() => null));
  const problem = jwtSettingsProblem(settings);
  if (problem) return Response.json({ status: 400, code: 'INVALID_SETTINGS', message: t(problem), details: [] }, { status: 400 });
  try {
    await tasteGeoRequest('/rest/security/jwt.json', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(jwtSettingsDocument(settings)) });
    return new Response(null, { status: 204 });
  } catch (error) { return apiErrorResponse(error); }
});

export const DELETE = audited(async (request: Request) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    await tasteGeoRequest('/rest/security/jwt.json', { method: 'DELETE' });
    return new Response(null, { status: 204 });
  } catch (error) { return apiErrorResponse(error); }
});
