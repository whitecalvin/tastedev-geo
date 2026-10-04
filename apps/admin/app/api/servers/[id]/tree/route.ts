import type { NextRequest } from 'next/server';
import { getServerStore } from '@/lib/servers/active';
import { guard, problem } from '@/lib/servers/api';
import { treeChildren, TreePathError } from '@/lib/servers/tree';
import { normalizeClientError } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 서버별 객체 나무 — GET /api/servers/<id>/tree?path=<마디 경로>. 지금 고른 서버가 아니어도 그 연결로 묻는다(읽기만).
export async function GET(request: NextRequest, context: { params: Promise<{ id: string }> }) {
  const t = translatorFor(request);
  const denied = await guard(request, false); if (denied) return denied;
  const { id } = await context.params;
  const connection = getServerStore().get(id);
  if (!connection) return problem(404, 'NOT_FOUND', t('그 연결이 없습니다.'));
  const path = new URL(request.url).searchParams.get('path') ?? '';
  try {
    return Response.json({ nodes: await treeChildren(connection, path) }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    if (error instanceof TreePathError) return problem(400, 'INVALID_PATH', error.message);
    const body = normalizeClientError(error);
    return problem(body.status >= 400 ? body.status : 502, body.code, body.message);
  }
}
