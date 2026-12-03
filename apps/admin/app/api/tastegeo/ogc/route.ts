import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// OGC API 화면이 서버의 /ogc/{features|tiles|styles}/v1 JSON 문서를 읽는다(읽기만).
const PATH = /^\/(features|tiles|styles)\/v1(\/[\p{L}\p{N}_:.-]+)*$/u;
const KEYS = new Set(['limit', 'offset', 'f', 'bbox', 'filter', 'filter-lang', 'properties']);

export async function GET(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(); if (denied) return denied;
  const params = new URL(request.url).searchParams;
  const path = params.get('path') ?? '';
  if (!PATH.test(path) || path.length > 400) {
    return Response.json({ status: 400, code: 'INVALID_PATH', message: t('OGC API 경로가 아닙니다.'), details: [] }, { status: 400 });
  }
  const query = new URLSearchParams();
  for (const [key, value] of params) if (KEYS.has(key) && value.length <= 1_000) query.set(key, value);
  try {
    const response = await tasteGeoRequest(`/ogc${path}`, { headers: { accept: 'application/json' } }, query);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}
