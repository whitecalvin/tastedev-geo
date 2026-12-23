import { executionConnection } from '@/lib/servers/connections';
import { createHash, createHmac } from 'node:crypto';
import { getAdminSession } from '@/lib/auth/session';
import { draftOwner } from '@/lib/auth/draft-owner';
import { activeConnection } from '@/lib/servers/active';
import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { fetchFeatureSchema, LAYER_NAME } from '@/lib/tastegeo/feature-edit-server';
import { changesProblem, transactionXml, type Change } from '@/lib/tastegeo/feature-edit';
import { bindEditIntent, editIntentDirectory, EditIntentError, validGeneration, storeEditQuery, nativeEditKey } from '@/lib/tastegeo/feature-save-intent';
import { saveFeatureChanges } from '@/lib/tastegeo/feature-transaction';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const MAX_CHANGES = 500;

// 피처 편집 저장 — 대기 목록을 WFS 2.0 Transaction 하나로 고른 연결의 /wfs 에 보낸다(모두 저장되거나 하나도 안 된다).
//   POST {layer, changes} → {inserted, updated, deleted, insertedIds} 또는 서버의 까닭(409)
// 스키마는 서버에서 다시 읽고(화면이 보낸 것을 믿지 않는다), 감사 기록에 남는다.
export const POST = audited(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as { layer?: unknown; changes?: unknown; overwrite?: unknown; operationKey?: unknown; generation?: unknown } | null;
  const invalid = (message: string) => Response.json({ status: 400, code: 'INVALID_REQUEST', message: t(message), details: [] }, { status: 400 });
  if (!body || typeof body.layer !== 'string' || !LAYER_NAME.test(body.layer)) return invalid(t('레이어 이름은 워크스페이스:이름 꼴이어야 합니다.'));
  if (!Array.isArray(body.changes) || !body.changes.length || body.changes.length > MAX_CHANGES) return invalid(t('저장할 변경이 없습니다.'));
  if (typeof body.operationKey !== 'string' || !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(body.operationKey)) return invalid(t('저장 작업 키를 확인하세요.'));
  if (!validGeneration(body.generation)) return Response.json({code:'EDIT_GENERATION_MISMATCH',message:t('이전 저장 요청의 복구 세대를 확인할 수 없습니다. 재전송하지 않았습니다.')},{status:409});
  const user = await getAdminSession();
  const connection = await activeConnection();
  if (!user || !connection || connection.kind !== 'tastegeo') return invalid(t('TASTEGEO 연결과 로그인 상태를 확인하세요.'));
  if (request.headers.get('x-tastegeo-draft-owner') !== draftOwner(user.userId, process.env.TASTEGEO_OIDC_ISSUER)) return invalid(t('로그인 계정이 바뀌었습니다.'));
  const secret = process.env.TASTEGEO_ADMIN_SESSION_SECRET;
  if (!secret) return Response.json({ message: t('저장 복구 설정이 필요합니다.') }, { status: 503 });
  const headers = { 'x-tastegeo-edit-generation': body.generation, 'content-type': 'application/xml', accept: 'application/xml',
    'x-tastegeo-edit-owner': createHmac('sha256', secret).update(JSON.stringify([draftOwner(user.userId, process.env.TASTEGEO_OIDC_ISSUER), connection])).digest('hex'),
    'x-tastegeo-edit-digest': createHash('sha256').update(JSON.stringify([body.layer, body.changes, body.overwrite === true])).digest('hex') };
  let operationPath = '/rest/feature-edit-operations/' + body.operationKey;
  const changes = body.changes as Change[];
  if (!changes.every((one) => one && ['insert', 'update', 'delete'].includes(one.kind) && typeof one.id === 'string')) return invalid(t('요청이 올바르지 않습니다.'));
  if (body.overwrite !== undefined && typeof body.overwrite !== 'boolean') return invalid(t('요청이 올바르지 않습니다.'));
  if (!changes.every((one) => one.kind === 'insert' || (one.original && one.original.id === one.id && one.original.properties && typeof one.original.properties === 'object' && !Array.isArray(one.original.properties)))) return invalid(t('요청이 올바르지 않습니다.'));
  if (new Set(changes.map((one) => one.id)).size !== changes.length) return invalid(t('요청이 올바르지 않습니다.'));
  try {
    const found = await fetchFeatureSchema(body.layer, connection);
    if (!('schema' in found)) return Response.json({ status: found.status, code: 'NO_SCHEMA', message: found.message, details: [] }, { status: found.status });
    const problem = changesProblem(found.schema, changes);
    if (problem) return invalid(problem);
    const probe = await tasteGeoRequest('/rest/feature-edit-operations/' + body.operationKey, {method:'POST',headers:{...headers,'x-tastegeo-edit-mode':'generation'},body:transactionXml(found.schema,changes)},undefined,connection);
    if (!probe.ok) throw new EditIntentError(503,t('복구 세대와 DB 상태를 확인하지 못했습니다.'));
    const metadata = await probe.json();
    if (metadata.generation !== body.generation) throw new EditIntentError(409,t('이전 저장 요청의 복구 세대를 확인할 수 없습니다. 재전송하지 않았습니다.'));
    const binding = await bindEditIntent(editIntentDirectory(), body.operationKey, {
      owner: draftOwner(user.userId, process.env.TASTEGEO_OIDC_ISSUER),
      target: createHash('sha256').update(JSON.stringify(executionConnection(connection))).digest('hex'),
      digest: headers['x-tastegeo-edit-digest'],
      generation: body.generation,
      nativeTarget: metadata.targetNamespace,
    });
    operationPath = '/rest/feature-edit-operations/' + nativeEditKey(body.operationKey,binding.nativeTarget);
    await storeEditQuery(editIntentDirectory(),body.operationKey,{owner:draftOwner(user.userId,process.env.TASTEGEO_OIDC_ISSUER),target:createHash('sha256').update(JSON.stringify(executionConnection(connection))).digest('hex'),digest:headers['x-tastegeo-edit-digest'],generation:body.generation,nativeTarget:binding.nativeTarget,layer:body.layer,xml:transactionXml(found.schema,changes),createdAt:new Date().toISOString(),request:JSON.stringify({layer:body.layer,changes,overwrite:body.overwrite===true})});
    const result = await saveFeatureChanges(found.schema, body.layer, changes, (input) => typeof input === 'string'
      ? tasteGeoRequest(/<wfs:(?:Insert|Update|Delete)\b/.test(input) ? operationPath : '/wfs', { method: 'POST', headers: { ...headers, 'x-tastegeo-edit-mode': 'execute' }, body: input }, undefined, connection)
      : tasteGeoRequest('/wfs', { headers: { accept: 'application/json' } }, input, connection), body.overwrite === true, () => tasteGeoRequest(operationPath, { method: 'POST', headers: { ...headers, 'x-tastegeo-edit-mode': 'lookup' }, body: transactionXml(found.schema, changes) }, undefined, connection));
    if ('status' in result) return Response.json({ ...result, message: t(result.message) }, { status: result.status });
    return Response.json(result);
  } catch (error) { if (error instanceof EditIntentError) return Response.json({status:error.status,code:'EDIT_INTENT_CONFLICT',message:t(error.message),details:[]},{status:error.status}); return apiErrorResponse(error); }
});
