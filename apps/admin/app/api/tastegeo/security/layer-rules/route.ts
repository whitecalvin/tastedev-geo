import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 데이터 접근 규칙 — 고른 연결의 /rest/security/acl/layers(GeoServer · 새 TASTEGEO)를 그대로 잇는다.
//   GET            {"ws.layer.r": "ROLE_A,ROLE_B", …}
//   POST · PUT     {"rules": {"ws.layer.r": "ROLE_A"}} — POST 는 새 규칙, PUT 은 있는 규칙 바꾸기
//   DELETE ?rule=ws.layer.r
// 바꾸기는 관리자만(lib/auth/roles.ts), 감사 기록에 남는다.

const RULE = /^[^/\\?#\s]{1,520}$/;

function forward(response: Response): Response {
  return new Response(response.body, { status: response.status, headers: { 'content-type': response.headers.get('content-type') ?? 'application/json', 'cache-control': 'no-store' } });
}

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    return forward(await tasteGeoRequest('/rest/security/acl/layers.json', { headers: { accept: 'application/json' } }));
  } catch (error) { return apiErrorResponse(error); }
}

async function write(request: Request, method: 'POST' | 'PUT') {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as { rules?: unknown } | null;
  const rules = body?.rules;
  if (!rules || typeof rules !== 'object' || Array.isArray(rules) || !Object.entries(rules).every(([rule, roles]) => RULE.test(rule) && typeof roles === 'string' && roles.length <= 2_000)) {
    return Response.json({ status: 400, code: 'INVALID_RULES', message: t('규칙 문서가 올바르지 않습니다.'), details: [] }, { status: 400 });
  }
  try {
    return forward(await tasteGeoRequest('/rest/security/acl/layers.json', { method, headers: { 'content-type': 'application/json', accept: 'application/json' }, body: JSON.stringify(rules) }));
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = audited((request: Request) => write(request, 'POST'));
export const PUT = audited((request: Request) => write(request, 'PUT'));

export const DELETE = audited(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const rule = new URL(request.url).searchParams.get('rule') ?? '';
  if (!RULE.test(rule)) return Response.json({ status: 400, code: 'INVALID_RULES', message: t('규칙 문서가 올바르지 않습니다.'), details: [] }, { status: 400 });
  try {
    return forward(await tasteGeoRequest(`/rest/security/acl/layers/${encodeURIComponent(rule)}`, { method: 'DELETE' }));
  } catch (error) { return apiErrorResponse(error); }
});
