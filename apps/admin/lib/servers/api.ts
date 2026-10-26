import type { NextRequest } from 'next/server';
import { ZodError } from 'zod';
import { hasSameOrigin } from '@/lib/auth/request';
import { getAdminSession } from '@/lib/auth/session';
import { forbiddenMessage, requiredRole, roleAtLeast } from '@/lib/auth/roles';
import { ConnectionConflict, ServerStoreError } from './connections';
import { k } from '@/lib/i18n/format';

// 서버 연결 route 공통 — 로그인 · (바꾸는 요청이면) 같은 출처 확인, 오류를 한국어 한 줄로.

export function problem(status: number, code: string, message: string): Response {
  return Response.json({ status, code, message }, { status, headers: { 'cache-control': 'no-store' } });
}

export async function guard(request: NextRequest, mutating: boolean): Promise<Response | null> {
  if (mutating && !hasSameOrigin(request)) return problem(403, 'INVALID_ORIGIN', k('허용되지 않은 요청입니다.'));
  const user = await getAdminSession();
  if (!user) return problem(401, 'UNAUTHENTICATED', k('로그인이 필요합니다.'));
  // 역할 — 연결을 더하고 고치고 지우는 일은 관리자만(lib/auth/roles.ts).
  const needed = requiredRole(request.method, request.nextUrl.pathname, request.nextUrl.search);
  if (!roleAtLeast(user.role, needed)) return problem(403, 'FORBIDDEN_ROLE', forbiddenMessage(user.role, needed));
  return null;
}

export function failure(error: unknown): Response {
  if (error instanceof ConnectionConflict) return problem(error.status, error.code, error.message);
  if (error instanceof ServerStoreError) return problem(400, 'SERVER_STORE', error.message);
  if (error instanceof ZodError) return problem(400, 'INVALID_INPUT', error.issues[0]?.message ?? k('입력이 올바르지 않습니다.'));
  if (error instanceof SyntaxError) return problem(400, 'INVALID_JSON', k('요청 형식이 올바르지 않습니다.'));
  return problem(500, 'SERVER_STORE_FAILED', k('서버 연결 목록을 저장하지 못했습니다. 서비스 계정이 연결 파일에 쓸 수 있는지 확인하세요.'));
}
