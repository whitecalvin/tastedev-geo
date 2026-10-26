import { executionConnection } from '@/lib/servers/connections';
import { createHmac, randomUUID } from 'node:crypto';
import { readdir } from 'node:fs/promises';
import { getAdminSession } from '@/lib/auth/session';
import { draftOwner } from '@/lib/auth/draft-owner';
import { requireApiUser, auditRequest } from '@/lib/tastegeo/auth';
import { activeConnection } from '@/lib/servers/active';
import { tasteGeoRequest, TasteGeoClientError } from '@/lib/tastegeo/client';
import { publicationConfig, publicPublication, PublicationError, type PublicationRecord } from '@/lib/help/publication';
import { createPublication, publicationDirectory, publicationTarget, readPublication, savePublication, withPublicationLock } from '@/lib/help/publication-store';
import { publicationLayerPath, publicationSnapshot, runPublication, type PublicationTransport } from '@/lib/help/publication-runner';
import { safeSampleText } from '@/lib/help/rest-api';

export const dynamic = 'force-dynamic';
async function bytes(response: Request | Response, limit: number) {
  const reader = response.body?.getReader(); if (!reader) return Buffer.alloc(0);
  const parts: Uint8Array[] = []; let total = 0;
  try { while (true) { const { value, done } = await reader.read(); if (done) break; total += value.length; if (total > limit) { await reader.cancel(); throw new PublicationError(413, '발행 요청 또는 응답 크기 한도를 초과했습니다.'); } parts.push(value); } }
  finally { reader.releaseLock(); }
  return Buffer.concat(parts);
}
async function handle(request: Request): Promise<Response> {
  const denied = await requireApiUser(request); if (denied) return denied;
  const user = await getAdminSession(); if (!user) throw new PublicationError(401, '로그인이 필요합니다.');
  const owner = draftOwner(user.userId, process.env.TASTEGEO_OIDC_ISSUER);
  if (request.headers.get('x-tastegeo-draft-owner') !== owner) throw new PublicationError(409, '로그인 계정이 바뀌었습니다. 화면을 다시 여세요.');
  const connection = await activeConnection();
  if (!connection || request.headers.get('x-tastegeo-server-id') !== connection.id) throw new PublicationError(409, '선택한 연결이 바뀌었습니다.');
  if (connection.kind !== 'tastegeo') throw new PublicationError(409, '이 발행 흐름은 TASTEGEO 연결에서 지원합니다.');
  const directory = publicationDirectory(), target = publicationTarget(executionConnection(connection));
  const targetRevision = createHmac('sha256', process.env.TASTEGEO_ADMIN_SESSION_SECRET ?? '').update(target).digest('hex');
  if (request.method !== 'GET' && request.headers.get('x-tastegeo-publication-target') !== null && request.headers.get('x-tastegeo-publication-target') !== targetRevision) throw new PublicationError(409, '연결 설정이 바뀌었습니다. 현재 연결과 기록을 다시 확인하세요.');
  if (request.method !== 'GET' && request.headers.get('x-tastegeo-publication-wizard') === '1' && request.headers.get('x-tastegeo-publication-target') !== targetRevision) throw new PublicationError(409, '발행 대상 확인이 필요합니다. 기록을 다시 조회하세요.');
  const operationScope = createHmac('sha256', process.env.TASTEGEO_ADMIN_SESSION_SECRET ?? '').update(JSON.stringify([owner, target])).digest('hex');
  const transport: PublicationTransport = async (path, init) => {
    try {
      const operation = init?.operationKey && init.operation;
      const response = await tasteGeoRequest(operation ? `/rest/publication-operations/${init!.operationKey}` : path, { method: operation ? init?.lookup ? 'GET' : 'POST' : init?.method ?? 'GET', body: operation ? init?.lookup ? undefined : JSON.stringify(operation) : init?.body, headers: { ...(operation ? { 'content-type': 'application/json', 'x-tastegeo-publication-owner': operationScope } : init?.body ? { 'content-type': init.media ?? 'application/json' } : {}), ...(init?.etag && !operation ? { 'if-match': init.etag } : {}) } }, undefined, connection);
      const body = await bytes(response, 1_048_576);
      if (operation) {
        const result = JSON.parse(body.toString('utf8'));
        if (typeof result.resultFingerprint !== 'string' || !/^(?:"[0-9a-f]{64}"|[0-9a-f]{64})$/.test(result.resultFingerprint)) throw new PublicationError(502, '서버의 처리 결과 지문을 확인하지 못했습니다. 같은 키로 다시 확인하세요.');
        if (init?.lookup && (!Number.isInteger(result.status) || result.status < 200 || result.status >= 300)) throw new PublicationError(502, '원래 처리 결과의 상태를 확인하지 못했습니다.');
        return { status: init?.lookup ? result.status : response.status, text: '', resultFingerprint: result.resultFingerprint };
      }
      if (response.headers.get('content-type')?.startsWith('image/png') && body.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))) return { status: response.status, text: '', image: body.toString('base64') };
      return { status: response.status, text: safeSampleText(body.toString('utf8')), etag: response.headers.get('etag') ?? undefined };
    } catch (error) { if (error instanceof TasteGeoClientError) return { status: error.body.status, text: safeSampleText(error.message) }; throw error; }
  };
  if (request.method === 'GET') {
    const id = new URL(request.url).searchParams.get('id');
    if (id) {
      const record = await readPublication(directory, id, owner, connection.id);
      if (record.target !== target) return Response.json({ record: publicPublication(record), targetRevision, targetChanged: true }, { headers: { 'cache-control': 'no-store' } });
      const layer = record.layerSnapshot ? await transport(publicationLayerPath(record)) : undefined;
      const operationResults: Record<string, { status: number; found: boolean }> = {};
      for (const [step, receipt] of Object.entries(record.steps)) if (receipt.operationKey && receipt.state !== 'done') {
        const result = await transport('', { lookup: true, operationKey: receipt.operationKey, operation: { step, config: record.config, etag: receipt.operationEtag } });
        operationResults[step] = { status: result.status, found: result.status >= 200 && result.status < 300 };
      }
      return Response.json({ record: publicPublication(record), targetRevision, operationResults, currentLayer: layer?.status === 200 ? layer.text : undefined, currentLayerStatus: layer?.status, currentLayerChanged: layer?.status === 200 && publicationSnapshot(layer.text) !== record.layerSnapshot }, { headers: { 'cache-control': 'no-store' } });
    }
    const names = await readdir(directory).catch((error: NodeJS.ErrnoException) => { if (error.code === 'ENOENT') return []; throw error; });
    const records = [];
    for (const name of names.filter(name => /^[0-9a-f-]{36}\.json$/.test(name))) {
      try { const record = await readPublication(directory, name.slice(0, -5), owner, connection.id); if (record.target === target) records.push(publicPublication(record)); } catch (error) { if (!(error instanceof PublicationError && error.status === 404)) throw error; }
    }
    return Response.json({ records: records.sort((a, b) => b.createdAt.localeCompare(a.createdAt)).slice(0, 100), targetRevision }, { headers: { 'cache-control': 'no-store' } });
  }
  let input;
  try { input = JSON.parse((await bytes(request, 8_192)).toString('utf8')); } catch (error) { if (error instanceof PublicationError) throw error; throw new PublicationError(400, '요청 JSON을 확인하세요.'); }
  if (!input || input.confirm !== true) throw new PublicationError(400, '실제 서버 변경을 확인하세요.');
  if (input.action === 'create') {
    if (input.createKey !== undefined && (typeof input.createKey !== 'string' || !/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(input.createKey))) throw new PublicationError(400, '발행 의도 키를 확인하세요.');
    const record: PublicationRecord = { id: input.createKey ?? randomUUID(), owner, serverId: connection.id, target, config: publicationConfig(input.config), revision: 0, createdAt: new Date().toISOString(), steps: {} };
    const result = await createPublication(directory, record);
    return Response.json({ record: publicPublication(result.record), targetRevision }, { status: result.created ? 201 : 200, headers: { 'cache-control': 'no-store' } });
  }
  if (!['next', 'refresh-layer'].includes(input.action) || typeof input.id !== 'string' || !Number.isSafeInteger(input.revision)) throw new PublicationError(400, '발행 기록과 버전을 확인하세요.');
  // Check ownership before any attempt to recover another process's lease.
  await readPublication(directory, input.id, owner, connection.id);
  return withPublicationLock(directory, input.id, async recovered => {
    const record = await readPublication(directory, input.id, owner, connection.id);
    if (record.target !== target || record.revision !== input.revision) throw new PublicationError(409, '다른 실행 또는 연결 변경이 있습니다. 기록을 다시 조회하세요.');
    if (recovered) { record.lockRecoveries = (record.lockRecoveries ?? 0) + 1; record.revision++; await savePublication(directory, record); }
    if (input.action === 'refresh-layer') {
      if (record.steps.featuretype?.state !== 'done' || record.steps.apply?.state === 'done') throw new PublicationError(409, '스타일 적용 전 레이어만 기준을 갱신할 수 있습니다.');
      if (record.steps.apply?.state === 'pending') throw new PublicationError(409, '미확정 실행을 같은 키로 먼저 확인한 뒤 기준을 갱신하세요.');
      const layer = await transport(publicationLayerPath(record));
      if (layer.status !== 200) throw new PublicationError(layer.status, '현재 레이어를 조회하지 못했습니다.');
      record.layerSnapshot = publicationSnapshot(layer.text); delete record.steps.apply; record.revision++; await savePublication(directory, record);
      return Response.json({ record: publicPublication(record), currentLayer: layer.text }, { headers: { 'cache-control': 'no-store' } });
    }
    const result = await runPublication(record, transport, () => savePublication(directory, record));
    return Response.json({ record: publicPublication(record), ...result }, { headers: { 'cache-control': 'no-store' } });
  });
}
async function run(request: Request) {
  let response: Response;
  try { response = await handle(request); }
  catch (error) { const status = error instanceof PublicationError ? error.status : 500; response = Response.json({ message: error instanceof PublicationError ? error.message : '발행 기록을 처리하지 못했습니다.' }, { status, headers: { 'cache-control': 'no-store' } }); }
  if (request.method === 'POST') auditRequest(request, await getAdminSession().catch(() => null), response.status);
  return response;
}
export const GET = run;
export const POST = run;
