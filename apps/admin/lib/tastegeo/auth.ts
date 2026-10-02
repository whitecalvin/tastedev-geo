import { getAdminSession } from '@/lib/auth/session';
import { normalizeClientError } from './client';
import type { ApiErrorBody } from './types';

export async function requireApiUser(): Promise<Response | null> {
  const user = await getAdminSession();
  if (user) return null;
  const body: ApiErrorBody = { status: 401, code: 'UNAUTHENTICATED', message: '로그인이 필요합니다.', details: [] };
  return Response.json(body, { status: 401 });
}

export function apiErrorResponse(error: unknown): Response {
  const body = normalizeClientError(error);
  return Response.json(body, { status: body.status });
}
