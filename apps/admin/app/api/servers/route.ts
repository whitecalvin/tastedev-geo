import { connectionLease } from '@/lib/servers/lease';
import type { NextRequest } from 'next/server';
import { getServerStore, selectedServerId } from '@/lib/servers/active';
import { failure, guard } from '@/lib/servers/api';
import { audited } from '@/lib/tastegeo/auth';
import { connectionInputSchema, toView } from '@/lib/servers/connections';
import { getAdminSession } from '@/lib/auth/session';
import { roleAtLeast } from '@/lib/auth/roles';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 서버 연결 목록 — GET: 목록(비밀 값 없음) · 지금 고른 연결 · 더할 수 있는지. POST: 연결 더하기.
export async function GET(request: NextRequest) {
  const denied = await guard(request, false); if (denied) return denied;
  try {
    const store = getServerStore();
    const servers = store.list().map(toView);
    const selected = await selectedServerId();
    const activeId = selected && servers.some((one) => one.id === selected) ? selected : null;
    const user = await getAdminSession();
    return Response.json({ servers, activeId, editable: store.editable && !!user && roleAtLeast(user.role, 'admin') }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    return failure(error);
  }
}

async function postHandler(request: NextRequest) {
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const input = connectionInputSchema.parse(await request.json());
    const created = await connectionLease('registry', async () => getServerStore().add(input));
    return Response.json({ server: toView(created) }, { status: 201, headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    return failure(error);
  }
}

export const POST = audited(postHandler);
