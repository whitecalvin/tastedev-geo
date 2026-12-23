import { connectionLease } from '@/lib/servers/lease';
import type { NextRequest } from 'next/server';
import { getServerStore } from '@/lib/servers/active';
import { failure, guard, problem } from '@/lib/servers/api';
import { audited } from '@/lib/tastegeo/auth';
import { connectionInputSchema, toView } from '@/lib/servers/connections';
import { DEFAULT_SERVER_ID } from '@/lib/servers/kinds';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 사용자 연결만 수정/삭제한다. 기본 연결과 기존 override는 보존하며 쓰기를 거부한다.
async function putHandler(request: NextRequest, context: { params: Promise<{ id: string }> }) {
  const t = translatorFor(request);
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const { id } = await context.params;
    if (id === DEFAULT_SERVER_ID) return problem(403, 'BUILTIN_READ_ONLY', t('기본 연결은 화면에서 수정하거나 되돌릴 수 없습니다. 운영자 설정을 사용하세요.'));
    const revision = request.headers.get('if-match');
    if (!revision) return problem(428, 'CONNECTION_REVISION_REQUIRED', t('연결 설정을 다시 조회한 뒤 저장하세요.'));
    const input = connectionInputSchema.parse(await request.json());
    const updated = await connectionLease('registry', () => connectionLease(id, async () => getServerStore().update(id, input, revision)));
    return Response.json({ server: toView(updated) }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    return failure(error);
  }
}

async function deleteHandler(request: NextRequest, context: { params: Promise<{ id: string }> }) {
  const t = translatorFor(request);
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const { id } = await context.params;
    if (id === DEFAULT_SERVER_ID) return problem(403, 'BUILTIN_READ_ONLY', t('기본 연결은 화면에서 수정하거나 되돌릴 수 없습니다. 운영자 설정을 사용하세요.'));
    const revision = request.headers.get('if-match');
    if (!revision) return problem(428, 'CONNECTION_REVISION_REQUIRED', t('연결 설정을 다시 조회한 뒤 삭제하세요.'));
    await connectionLease('registry', () => connectionLease(id, async () => getServerStore().remove(id, revision)));
    return new Response(null, { status: 204 });
  } catch (error) {
    return failure(error);
  }
}

export const PUT = audited(putHandler);

export const DELETE = audited(deleteHandler);
