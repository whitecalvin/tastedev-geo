import { activeConnection } from '@/lib/servers/active';
import { assertConnectionVersion } from '@/lib/servers/request-version';
import { headers as requestHeaders } from 'next/headers';
import { getAdminSession, type AdminUser } from '@/lib/auth/session';
import { forbiddenMessage, requiredRole, roleAtLeast } from '@/lib/auth/roles';
import { describeRequest, recordAudit, redactBody } from '@/lib/auth/audit';
import { normalizeClientError } from './client';
import type { ApiErrorBody } from './types';
import { k } from '@/lib/i18n/format';
import { draftOwner } from '@/lib/auth/draft-owner';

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
  let owner: string | null = null;
  if (request) owner = request.headers.get('x-tastegeo-draft-owner');
  else { try { owner = (await requestHeaders()).get('x-tastegeo-draft-owner'); } catch { /* No incoming request. */ } }
  // Read-only routes may omit Request; they still must reject the former account.
  if (owner !== null && owner !== draftOwner(user.userId, process.env.TASTEGEO_OIDC_ISSUER)) {
    return Response.json({ status: 409, code: 'ACCOUNT_CHANGED', message: k('로그인 계정이 바뀌었습니다. 화면을 다시 여세요.'), details: [] }, { status: 409, headers: { 'cache-control': 'private, no-store' } });
  }
  if (request) {
    const url = new URL(request.url);
    const needed = requiredRole(request.method, url.pathname, url.search);
    if (!roleAtLeast(user.role, needed)) {
      const body: ApiErrorBody = { status: 403, code: 'FORBIDDEN_ROLE', message: forbiddenMessage(user.role, needed), details: [] };
      return Response.json(body, { status: 403 });
    }
  }
  if (request && /^\/api\/(?:tastegeo(?:\/|$)|help\/publication(?:\/|$))/.test(new URL(request.url).pathname)) {
    try { const connection = await activeConnection(); if (connection) assertConnectionVersion(connection, request.headers, !['GET', 'HEAD', 'OPTIONS'].includes(request.method)); }
    catch (error) { const body = normalizeClientError(error); return Response.json(body, { status: body.status, headers: { 'cache-control': 'private, no-store' } }); }
  }
  return null;
}

function clientAddress(request: Request): string | undefined {
  if (process.env.TASTEGEO_TRUST_PROXY !== 'true') return undefined;
  return request.headers.get('x-forwarded-for')?.split(',')[0]?.trim() || undefined;
}

const befores = new WeakMap<Request, string>();

/** 처리기가 바꾸기 전의 서버 문서를 감사 기록에 남기게 한다(카탈로그 고치기 · 지우기). */
export function auditBefore(request: Request, text: string): void {
  befores.set(request, redactBody(text));
}

export function auditRequest(request: Request, user: AdminUser | null, status: number, body?: string): void {
  const { action, target } = describeRequest(request.method, request.url);
  const before = befores.get(request);
  const detail = before !== undefined || body ? { ...(before !== undefined ? { before } : {}), ...(body ? { after: redactBody(body) } : {}) } : undefined;
  recordAudit({
    at: new Date().toISOString(),
    user: user?.username ?? k('(로그인 안 함)'),
    role: user?.role ?? '-',
    action,
    target,
    status,
    ok: status < 400,
    ip: clientAddress(request),
    ...(detail ? { detail } : {}),
  });
}

/**
 * 바꾸는 API 처리기를 감싸 결과까지 감사 기록에 남긴다(누가 · 언제 · 무엇을 · 상태). 처리기 안의 requireApiUser 가 막은 것(401 · 403)도 남는다.
 */
export function audited<R extends Request, C extends unknown[]>(handler: (request: R, ...rest: C) => Promise<Response>) {
  return async (request: R, ...rest: C): Promise<Response> => {
    // 보낸 본문(처리기가 읽기 전에 사본으로) — 바꾸는 요청만, 비밀은 redactBody 가 가린다.
    const body = ['POST', 'PUT', 'PATCH'].includes(request.method.toUpperCase()) ? await request.clone().text().catch(() => '') : '';
    let response: Response;
    try {
      response = await handler(request, ...rest);
    } catch (error) {
      auditRequest(request, await getAdminSession().catch(() => null), 500, body);
      throw error;
    }
    auditRequest(request, await getAdminSession().catch(() => null), response.status, body);
    return response;
  };
}

export function apiErrorResponse(error: unknown): Response {
  const body = normalizeClientError(error);
  return Response.json(body, { status: body.status });
}
