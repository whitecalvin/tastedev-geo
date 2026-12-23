import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { TasteGeoClientError, tasteGeoRequest } from '@/lib/tastegeo/client';
import { packageRequestProblem, parsePackages, type PackageRequest } from '@/lib/tastegeo/tile-packages';
import { translatorFor } from '@/lib/i18n/server';
import { k } from '@/lib/i18n/format';

export const dynamic = 'force-dynamic';

// 타일 패키지 — 고른 연결의 /rest/tilepackages(TASTEGEO).
//   GET   {exports:[…], packages:[…]}
//   POST  {name, layer, package, format, zoomStart, zoomStop} → 백그라운드 내보내기 시작(202)

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const response = await tasteGeoRequest('/rest/tilepackages.json', { headers: { accept: 'application/json' } });
    return Response.json(parsePackages(await response.json()), { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    if (error instanceof TasteGeoClientError && error.body.status === 404) return Response.json({ exports: [], packages: [], unsupported: true }, { headers: { 'cache-control': 'no-store' } });
    return apiErrorResponse(error);
  }
}

export const POST = audited(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as PackageRequest | null;
  const problem = body ? packageRequestProblem(body) : k('요청이 올바르지 않습니다.');
  if (!body || problem) return Response.json({ status: 400, code: 'INVALID_REQUEST', message: t(problem ?? '요청이 올바르지 않습니다.'), details: [] }, { status: 400 });
  try {
    const response = await tasteGeoRequest('/rest/tilepackages', {
      method: 'POST',
      headers: { 'content-type': 'application/json', accept: 'application/json' },
      body: JSON.stringify({ name: body.name, layer: body.layer, package: body.package, format: body.format, zoomStart: body.zoomStart, zoomStop: body.zoomStop }),
    });
    return new Response(response.body, { status: response.status, headers: { 'content-type': 'application/json' } });
  } catch (error) { return apiErrorResponse(error); }
});
