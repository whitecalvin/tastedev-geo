import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { gwcPathProblem } from '@/lib/tastegeo/tile-cache';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 타일 캐시(GeoWebCache REST) 대리 — 고른 연결의 /gwc/rest/<경로>로 보낸다(components/tile-cache.tsx).
// 정해 둔 경로와 방법만 연다: 읽기(layers · seed · diskquota · gridsets)와 seed/<레이어> · masstruncate 쓰기,
// layers/<레이어> 고치기(PUT, TASTEGEO 의 만료 · 용량 한도), gridsets/<이름> 만들기 · 고치기 · 지우기(PUT · DELETE, TASTEGEO).
// GeoServer 는 GeoWebCache 를 품고 있고, TASTEGEO 는 같은 꼴의 API 를 서버에 더하는 중이다.

async function forward(request: Request, context: { params: Promise<{ path: string[] }>, }, method: 'GET' | 'POST' | 'PUT' | 'DELETE') {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const { path } = await context.params;
    const problem = gwcPathProblem(path, method);
    if (problem) return Response.json({ status: 400, code: 'INVALID_GWC_PATH', message: problem, details: [] }, { status: 400 });
    // 레이어 이름의 ':' 는 그대로 둔다(GeoWebCache 문서 꼴 /gwc/rest/seed/topp:states.json). 그 밖의 글자는 경로 검사에서 이미 막았다.
    const target = `/gwc/rest/${path.map((segment) => encodeURIComponent(segment).replace(/%3A/gi, ':')).join('/')}`;
    const init: RequestInit = { method, headers: { accept: 'application/json' } };
    if (method === 'POST' || method === 'PUT') {
      const type = request.headers.get('content-type') ?? 'application/json';
      const body = await request.text();
      if (body.length > 64_000) return Response.json({ status: 413, code: 'TOO_LARGE', message: t('요청이 너무 큽니다.'), details: [] }, { status: 413 });
      init.headers = { accept: 'application/json', 'content-type': type.startsWith('text/xml') || type.startsWith('application/xml') ? 'text/xml' : type.startsWith('application/x-www-form-urlencoded') ? 'application/x-www-form-urlencoded' : 'application/json' };
      init.body = body;
    }
    const response = await tasteGeoRequest(target, init);
    return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

export const GET = (request: Request, context: { params: Promise<{ path: string[] }> }) => forward(request, context, 'GET');
export const POST = audited((request: Request, context: { params: Promise<{ path: string[] }> }) => forward(request, context, 'POST'));
export const PUT = audited((request: Request, context: { params: Promise<{ path: string[] }> }) => forward(request, context, 'PUT'));
export const DELETE = audited((request: Request, context: { params: Promise<{ path: string[] }> }) => forward(request, context, 'DELETE'));
