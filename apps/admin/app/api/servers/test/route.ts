import { bounded } from '@/lib/tastegeo/auth';
import type { NextRequest } from 'next/server';
import { getServerStore } from '@/lib/servers/active';
import { failure, guard, problem } from '@/lib/servers/api';
import { connectionInputSchema, normalizeBaseUrl, type ServerConnection } from '@/lib/servers/connections';
import { probeConnection } from '@/lib/servers/probe';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 연결 시험 — { id } 면 저장된 연결을, { connection, id? } 면 서식의 값을(저장 전) 묻는다.
// 서식에서 비밀 값을 비워 두고 고치는 중이면 저장된 비밀 값으로 시험한다.
async function postHandler(request: NextRequest) {
  const t = translatorFor(request);
  const denied = await guard(request, true); if (denied) return denied;
  try {
    const body = (await request.json()) as { id?: unknown; connection?: unknown };
    const store = getServerStore();
    const saved = typeof body.id === 'string' ? store.get(body.id) : undefined;
    let target: ServerConnection | undefined = saved;
    if (body.connection !== undefined) {
      const input = connectionInputSchema.parse(body.connection);
      const secret = input.secret === '' && saved && saved.authMode === input.authMode ? saved.secret : input.secret;
      target = {
        id: saved?.id ?? 'draft', name: input.name, kind: input.kind, baseUrl: normalizeBaseUrl(input.baseUrl),
        authMode: input.authMode, username: input.authMode === 'basic' ? input.username : '',
        secret: input.authMode === 'none' ? '' : secret, timeoutMs: input.timeoutMs, builtin: false,
      };
    }
    if (!target) return problem(404, 'NOT_FOUND', t('그 연결이 없습니다.'));
    return Response.json(await probeConnection(target), { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    return failure(error);
  }
}

export const POST = bounded(postHandler);
