import type { NextRequest } from 'next/server';
import { getServerStore } from '@/lib/servers/active';
import { failure, guard } from '@/lib/servers/api';
import { connectionInputSchema, toView } from '@/lib/servers/connections';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 연결 하나 — PUT: 고치기(비밀 값을 비워 두면 앞의 값 그대로), DELETE: 지우기. 기본 서버는 admin.env 에서만 고친다.
export async function PUT(request: NextRequest, context: { params: Promise<{ id: string }> }) {
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const { id } = await context.params;
    const updated = getServerStore().update(id, connectionInputSchema.parse(await request.json()));
    return Response.json({ server: toView(updated) }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    return failure(error);
  }
}

export async function DELETE(request: NextRequest, context: { params: Promise<{ id: string }> }) {
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const { id } = await context.params;
    getServerStore().remove(id);
    return new Response(null, { status: 204 });
  } catch (error) {
    return failure(error);
  }
}
