import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { extractExecuteXml, extractProblem, type ExtractRequest } from '@/lib/tastegeo/extract';
import { parseExecutionStatus } from '@/lib/tastegeo/wps';
import { translatorFor } from '@/lib/i18n/server';
import { k } from '@/lib/i18n/format';

export const dynamic = 'force-dynamic';

// 데이터 추출 시작 — 고른 연결의 /wps 로 gs:Download 를 백그라운드 실행하고 실행 번호를 돌려준다.
//   POST {layer, format, filter?, targetCRS?, roi?, roiCRS?} → {executionId}
// 진행은 /api/tastegeo/wps/executions/{id}, 파일은 /api/tastegeo/extract/{id}.

export const POST = audited(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as ExtractRequest | null;
  const problem = body ? extractProblem(body) : k('요청이 올바르지 않습니다.');
  if (!body || problem) return Response.json({ status: 400, code: 'INVALID_REQUEST', message: t(problem ?? '요청이 올바르지 않습니다.'), details: [] }, { status: 400 });
  try {
    const response = await tasteGeoRequest('/wps', { method: 'POST', headers: { 'content-type': 'application/xml', accept: 'application/xml' }, body: extractExecuteXml(body) });
    const status = parseExecutionStatus(await response.text());
    if (!status.executionId) return Response.json({ status: 502, code: 'NO_EXECUTION', message: status.message ?? t('서버가 추출 작업을 받지 않았습니다.'), details: [] }, { status: 502 });
    return Response.json({ executionId: status.executionId });
  } catch (error) { return apiErrorResponse(error); }
});
