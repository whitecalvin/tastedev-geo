import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { TasteGeoClientError, tasteGeoRequest } from '@/lib/tastegeo/client';
import { exceptionText, executeXml, parseDescription, parseExecutionStatus, parseProcesses, type WpsInput } from '@/lib/tastegeo/wps';

export const dynamic = 'force-dynamic';

// WPS 대리 — 고른 연결의 /wps(TASTEGEO 의 JTS: 공정, GeoServer 의 WPS 확장).
//   GET                 공정 목록 [{id, title, abstract}]
//   GET ?identifier=ID  그 공정의 입력 · 결과 종류
//   POST {identifier, inputs:[{input, value}], format:'wkt'|'json'}  실행 → {contentType, result}
//   POST {…, stored:true}  백그라운드 실행 → {executionId} (진행은 /api/tastegeo/wps/executions)
// 계산만 하고 아무것도 바꾸지 않아 보기 권한으로도 쓸 수 있다.

const fail = (error: unknown) => {
  if (error instanceof TasteGeoClientError) {
    return Response.json({ ...error.body, message: exceptionText(error.body.message) }, { status: error.body.status });
  }
  return apiErrorResponse(error);
};

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const identifier = new URL(request.url).searchParams.get('identifier');
  try {
    const query = new URLSearchParams({ service: 'WPS', version: '1.0.0', request: identifier ? 'DescribeProcess' : 'GetCapabilities' });
    if (identifier) query.set('identifier', identifier);
    const xml = await (await tasteGeoRequest('/wps', { headers: { accept: 'application/xml' } }, query)).text();
    const body = identifier ? parseDescription(xml) : parseProcesses(xml);
    return Response.json(body, { headers: { 'cache-control': 'no-store' } });
  } catch (error) { return fail(error); }
}

type Run = { identifier?: unknown; inputs?: unknown; format?: unknown; stored?: unknown };

export const POST = audited(async (request: Request) => {
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as Run | null;
  const identifier = typeof body?.identifier === 'string' && /^[\w:.-]{1,128}$/.test(body.identifier) ? body.identifier : null;
  const inputs = Array.isArray(body?.inputs) ? body.inputs as Array<{ input?: WpsInput; value?: unknown }> : null;
  if (!identifier || !inputs || inputs.length > 64) return Response.json({ status: 400, code: 'INVALID_REQUEST', message: 'identifier and inputs are required', details: [] }, { status: 400 });
  const values = inputs.filter((one) => one.input && typeof one.input.id === 'string' && typeof one.value === 'string')
    .map((one) => ({ input: one.input as WpsInput, value: one.value as string }));
  try {
    const response = await tasteGeoRequest('/wps', {
      method: 'POST',
      headers: { 'content-type': 'application/xml', accept: '*/*' },
      body: executeXml(identifier, values, body?.format === 'json' ? 'json' : 'wkt', body?.stored === true),
    });
    if (body?.stored === true) {
      const status = parseExecutionStatus(await response.text());
      if (!status.executionId) return Response.json({ status: 502, code: 'NO_EXECUTION', message: status.message ?? 'the server did not keep the execution', details: [] }, { status: 502 });
      return Response.json({ executionId: status.executionId });
    }
    const result = (await response.text()).slice(0, 2 * 1024 * 1024);
    return Response.json({ contentType: response.headers.get('content-type') ?? 'text/plain', result: exceptionText(result) });
  } catch (error) { return fail(error); }
});
