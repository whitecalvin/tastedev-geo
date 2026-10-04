import { getAdminSession, type AdminUser } from '@/lib/auth/session';
import { forbiddenMessage, requiredRole, roleAtLeast } from '@/lib/auth/roles';
import { describeRequest, recordAudit } from '@/lib/auth/audit';
import { normalizeClientError } from './client';
import type { ApiErrorBody } from './types';
import { k } from '@/lib/i18n/format';

/**
 * 로그인했는지, 그리고 요청이 바꾸는 일이면 그 일을 할 역할인지 본다(lib/auth/roles.ts 의 requiredRole).
 * request 를 넘기지 않으면 읽기로 본다. 통과하면 null, 아니면 401 · 403 응답.
 */
export async function requireApiUser(request?: Request): Promise<Response | null> {
  const user = await getAdminSession();
  if (!user) {
    const body: ApiErrorBody = { status: 401, code: 'UNAUTHENTICATED', message: k('로그인이 필요합니다.'), details: [] };
    return Response.json(body, { status: 401 });
  }
  if (request) {
    const url = new URL(request.url);
    const needed = requiredRole(request.method, url.pathname, url.search);
    if (!roleAtLeast(user.role, needed)) {
      const body: ApiErrorBody = { status: 403, code: 'FORBIDDEN_ROLE', message: forbiddenMessage(user.role, needed), details: [] };
      return Response.json(body, { status: 403 });
    }
  }
  return null;
}

function clientAddress(request: Request): string | undefined {
  if (process.env.TASTEGEO_TRUST_PROXY !== 'true') return undefined;
  return request.headers.get('x-forwarded-for')?.split(',')[0]?.trim() || undefined;
}

export function auditRequest(request: Request, user: AdminUser | null, status: number): void {
  const { action, target } = describeRequest(request.method, request.url);
  recordAudit({
    at: new Date().toISOString(),
    user: user?.username ?? k('(로그인 안 함)'),
    role: user?.role ?? '-',
    action,
    target,
    status,
    ok: status < 400,
    ip: clientAddress(request),
  });
}

/**
 * 바꾸는 API 처리기를 감싸 결과까지 감사 기록에 남긴다(누가 · 언제 · 무엇을 · 상태). 처리기 안의 requireApiUser 가 막은 것(401 · 403)도 남는다.
 */
export function audited<R extends Request, C extends unknown[]>(handler: (request: R, ...rest: C) => Promise<Response>) {
  return async (request: R, ...rest: C): Promise<Response> => {
    let response: Response;
    try {
      response = await handler(request, ...rest);
    } catch (error) {
      auditRequest(request, await getAdminSession().catch(() => null), 500);
      throw error;
    }
    auditRequest(request, await getAdminSession().catch(() => null), response.status);
    return response;
  };
}

export function apiErrorResponse(error: unknown): Response {
  const body = normalizeClientError(error);
  return Response.json(body, { status: body.status });
}
