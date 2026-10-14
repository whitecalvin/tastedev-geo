import { requireApiUser, apiErrorResponse, auditRequest } from '@/lib/tastegeo/auth';
import { getAdminSession } from '@/lib/auth/session';
import { selectedServerId } from '@/lib/servers/active';
import { tasteGeoRequest, TasteGeoClientError } from '@/lib/tastegeo/client';
import { prepareRestSample, safeSampleText, type SampleInput } from '@/lib/help/rest-api';

export const dynamic = 'force-dynamic';
const LIMIT = 65_536;

async function boundedText(response: Response | Request, limit: number): Promise<{ text: string; truncated: boolean }> {
  const reader = response.body?.getReader();
  if (!reader) return { text: '', truncated: false };
  const chunks: Uint8Array[] = []; let size = 0, truncated = false;
  try {
    while (true) {
      const { done, value } = await reader.read(); if (done) break;
      const remaining = limit - size;
      chunks.push(value.subarray(0, remaining)); size += Math.min(value.length, remaining);
      if (value.length > remaining) { truncated = true; await reader.cancel(); break; }
    }
  } finally { reader.releaseLock(); }
  const bytes = new Uint8Array(size); let offset = 0;
  for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.length; }
  return { text: new TextDecoder().decode(bytes), truncated };
}

async function run(request: Request, transport: 'GET' | 'POST'): Promise<Response> {
  const denied = await requireApiUser(request);
  if (denied) { if (transport === 'POST') auditRequest(request, await getAdminSession(), denied.status); return denied; }
  const user = await getAdminSession(); if (!user) return Response.json({ message: '로그인이 필요합니다.' }, { status: 401 });
  const serverId = await selectedServerId();
  if (!serverId || request.headers.get('x-tastegeo-server-id') !== serverId) return Response.json({ message: '선택한 연결이 바뀌었습니다. 연결을 확인해 주세요.' }, { status: 409 });
  if (transport === 'POST' && !request.headers.has('x-tastegeo-draft-owner')) return Response.json({ message: '로그인 상태를 확인한 뒤 실행해 주세요.' }, { status: 400 });
  let prepared: ReturnType<typeof prepareRestSample>;
  try {
    let input: SampleInput;
    if (transport === 'GET') {
      const query = new URL(request.url).searchParams;
      input = { sample: query.get('sample') ?? '', params: Object.fromEntries(query) };
    } else {
      const body = await boundedText(request, 4_096);
      if (body.truncated) return Response.json({ message: '샘플 요청은 4KiB 이하여야 합니다.' }, { status: 413 });
      input = JSON.parse(body.text) as SampleInput;
    }
    if (!input || typeof input.sample !== 'string') throw Error('샘플을 선택해 주세요.');
    prepared = prepareRestSample(input, user.role, transport);
  } catch (error) {
    const message = error instanceof Error ? error.message : '요청이 올바르지 않습니다.';
    const status = message === 'FORBIDDEN_ROLE' ? 403 : 400;
    if (transport === 'POST') auditRequest(request, user, status);
    return Response.json({ message }, { status });
  }
  const started = performance.now();
  try {
    const response = await tasteGeoRequest(prepared.path, { method: prepared.method, headers: { accept: 'application/json', ...(prepared.body ? { 'content-type': 'application/json' } : {}) }, body: prepared.body });
    const body = await boundedText(response, LIMIT);
    const headers: Record<string, string> = {};
    for (const key of ['content-type', 'x-request-id', 'x-catalog-generation']) { const value = response.headers.get(key); if (value) headers[key] = value; }
    if (transport === 'POST') auditRequest(request, user, response.status, JSON.stringify({ sample: prepared.sample.id, path: prepared.path, body: prepared.body }));
    return Response.json({ serverId, method: prepared.method, path: prepared.path, upstreamStatus: response.status, elapsedMs: Math.round(performance.now() - started), headers, text: safeSampleText(body.text), truncated: body.truncated }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    if (error instanceof TasteGeoClientError) {
      if (transport === 'POST') auditRequest(request, user, error.body.status);
      return Response.json({ serverId, method: prepared.method, path: prepared.path, upstreamStatus: error.body.status, elapsedMs: Math.round(performance.now() - started), headers: {}, text: safeSampleText(JSON.stringify(error.body)), truncated: false }, { headers: { 'cache-control': 'no-store' } });
    }
    if (transport === 'POST') auditRequest(request, user, 500);
    return apiErrorResponse(error);
  }
}

export async function GET(request: Request) { return run(request, 'GET'); }
export async function POST(request: Request) { return run(request, 'POST'); }
