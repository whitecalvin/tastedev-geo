import type { NextRequest } from 'next/server';
import { getServerStore } from '@/lib/servers/active';
import { failure, guard } from '@/lib/servers/api';
import { audited } from '@/lib/tastegeo/auth';
import { connectionInputSchema, toView } from '@/lib/servers/connections';
import { DEFAULT_SERVER_ID } from '@/lib/servers/kinds';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 연결 하나 — PUT: 수정(비밀 값을 비워 두면 앞의 값 그대로), DELETE: 지우기. 기본 서버는 PUT 이 화면 값으로 덮어쓰기, DELETE 가 admin.env 값으로 되돌리기.
async function putHandler(request: NextRequest, context: { params: Promise<{ id: string }> }) {
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const { id } = await context.params;
    const updated = getServerStore().update(id, connectionInputSchema.parse(await request.json()));
    return Response.json({ server: toView(updated) }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    return failure(error);
  }
}

async function deleteHandler(request: NextRequest, context: { params: Promise<{ id: string }> }) {
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const { id } = await context.params;
    // 기본 서버는 지울 수 없고, DELETE 는 「admin.env 값으로 되돌리기」다.
    if (id === DEFAULT_SERVER_ID) return Response.json({ server: toView(getServerStore().resetDefault()) }, { headers: { 'cache-control': 'no-store' } });
    getServerStore().remove(id);
    return new Response(null, { status: 204 });
  } catch (error) {
    return failure(error);
  }
}

export const PUT = audited(putHandler);

export const DELETE = audited(deleteHandler);
