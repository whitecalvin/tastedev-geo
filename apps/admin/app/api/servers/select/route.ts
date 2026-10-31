import { bounded } from '@/lib/tastegeo/auth';
import { NextResponse, type NextRequest } from 'next/server';
import { getServerStore, SERVER_COOKIE, serverCookieOptions } from '@/lib/servers/active';
import { guard, problem } from '@/lib/servers/api';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 쓸 서버 고르기 — 이 브라우저에서만(쿠키). 카탈로그 · 서비스 · 지도 · 시스템 화면이 모두 그 서버를 본다.
async function postHandler(request: NextRequest) {
  const t = translatorFor(request);
  const denied = await guard(request, true); if (denied) return denied;
  let id: string | null = '';
  try {
    const body = (await request.json()) as { id?: unknown };
    id = body.id === null ? null : typeof body.id === 'string' ? body.id : '';
  } catch {
    return problem(400, 'INVALID_JSON', t('요청 형식이 올바르지 않습니다.'));
  }
  if (id === null) {
    const response = NextResponse.json({ activeId: null }, { headers: { 'cache-control': 'no-store' } });
    response.cookies.set(SERVER_COOKIE, '', { ...serverCookieOptions(), maxAge: 0 });
    return response;
  }
  const server = getServerStore().get(id);
  if (!server) return problem(404, 'NOT_FOUND', t('그 연결이 없습니다.'));
  const response = NextResponse.json({ activeId: server.id, name: server.name }, { headers: { 'cache-control': 'no-store' } });
  response.cookies.set(SERVER_COOKIE, server.id, serverCookieOptions());
  return response;
}

export const POST = bounded(postHandler);
