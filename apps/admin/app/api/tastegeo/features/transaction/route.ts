import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { tasteGeoRequest } from '@/lib/tastegeo/client';
import { fetchFeatureSchema, LAYER_NAME } from '@/lib/tastegeo/feature-edit-server';
import { changesProblem, type Change } from '@/lib/tastegeo/feature-edit';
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
  const body = await request.json().catch(() => null) as { layer?: unknown; changes?: unknown; overwrite?: unknown } | null;
  const invalid = (message: string) => Response.json({ status: 400, code: 'INVALID_REQUEST', message: t(message), details: [] }, { status: 400 });
  if (!body || typeof body.layer !== 'string' || !LAYER_NAME.test(body.layer)) return invalid('레이어 이름은 워크스페이스:이름 꼴이어야 합니다.');
  if (!Array.isArray(body.changes) || !body.changes.length || body.changes.length > MAX_CHANGES) return invalid('저장할 변경이 없습니다.');
  const changes = body.changes as Change[];
  if (!changes.every((one) => one && ['insert', 'update', 'delete'].includes(one.kind) && typeof one.id === 'string')) return invalid('요청이 올바르지 않습니다.');
  if (body.overwrite !== undefined && typeof body.overwrite !== 'boolean') return invalid('요청이 올바르지 않습니다.');
  if (!changes.every((one) => one.kind === 'insert' || (one.original && one.original.id === one.id && one.original.properties && typeof one.original.properties === 'object' && !Array.isArray(one.original.properties)))) return invalid('요청이 올바르지 않습니다.');
  if (new Set(changes.map((one) => one.id)).size !== changes.length) return invalid('요청이 올바르지 않습니다.');
  try {
    const found = await fetchFeatureSchema(body.layer);
    if (!('schema' in found)) return Response.json({ status: found.status, code: 'NO_SCHEMA', message: found.message, details: [] }, { status: found.status });
    const problem = changesProblem(found.schema, changes);
    if (problem) return invalid(problem);
    const result = await saveFeatureChanges(found.schema, body.layer, changes, (input) => typeof input === 'string'
      ? tasteGeoRequest('/wfs', { method: 'POST', headers: { 'content-type': 'application/xml', accept: 'application/xml' }, body: input })
      : tasteGeoRequest('/wfs', { headers: { accept: 'application/json' } }, input), body.overwrite === true);
    if ('status' in result) return Response.json({ ...result, message: t(result.message) }, { status: result.status });
    return Response.json(result);
  } catch (error) { return apiErrorResponse(error); }
});
