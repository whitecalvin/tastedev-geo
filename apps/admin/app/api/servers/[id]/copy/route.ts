import { connectionLease } from '@/lib/servers/lease';
import type { NextRequest } from 'next/server';
import { getServerStore } from '@/lib/servers/active';
import { failure, guard } from '@/lib/servers/api';
import { audited } from '@/lib/tastegeo/auth';
import { toView } from '@/lib/servers/connections';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 연결 붙여넣기 — 그 연결을 같은 설정(비밀 값 포함, 브라우저로는 보내지 않음)으로 하나 더 만든다. 이름은 「<이름> 사본」.
async function postHandler(request: NextRequest, context: { params: Promise<{ id: string }> }) {
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const { id } = await context.params;
    const created = await connectionLease('registry', async () => getServerStore().copy(id));
    return Response.json({ server: toView(created) }, { status: 201, headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    return failure(error);
  }
}

export const POST = audited(postHandler);
