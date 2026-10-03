import { NextRequest, NextResponse } from 'next/server';
import { getAdminAuthConfig } from '@/lib/auth/config';
import { secureStringEqual, verifyPassword } from '@/lib/auth/crypto';
import { safeReturnPath } from '@/lib/auth/navigation';
import {
  clearLoginFailures,
  hasSameOrigin,
  isLoginRateLimited,
  loginAttemptKey,
  recordLoginFailure,
} from '@/lib/auth/request';
import {
  ADMIN_SESSION_COOKIE,
  adminSessionCookieOptions,
  createAdminSessionToken,
  currentPasswordHash,
} from '@/lib/auth/session';

export const runtime = 'nodejs';

export async function POST(request: NextRequest) {
  if (!hasSameOrigin(request)) {
    return Response.json({ status: 403, code: 'INVALID_ORIGIN', message: '허용되지 않은 요청입니다.', details: [] }, { status: 403 });
  }

  const contentLength = Number(request.headers.get('content-length') ?? '0');
  if (Number.isFinite(contentLength) && contentLength > 8_192) {
    return Response.json({ status: 413, code: 'PAYLOAD_TOO_LARGE', message: '로그인 요청이 너무 큽니다.', details: [] }, { status: 413 });
  }

  let formData: FormData;
  try {
    formData = await request.formData();
  } catch {
    return Response.json({ status: 400, code: 'INVALID_FORM', message: '로그인 요청 형식이 올바르지 않습니다.', details: [] }, { status: 400 });
  }
  const username = String(formData.get('username') ?? '').slice(0, 160);
  const password = String(formData.get('password') ?? '').slice(0, 512);
  const returnTo = safeReturnPath(formData.get('returnTo'));
  const attemptKey = loginAttemptKey(request);

  if (isLoginRateLimited(attemptKey)) {
    return redirectToLogin(request, returnTo, 'rate-limited');
  }

  let config;
  try {
    config = getAdminAuthConfig();
  } catch (error) {
    // 어느 설정이 틀렸는지만 서버 기록에 남긴다(값은 남기지 않는다).
    const fields = error instanceof Error && 'issues' in error && Array.isArray(error.issues)
      ? error.issues.map((issue: { path?: unknown[] }) => (issue.path ?? []).join('.')).join(', ')
      : 'unknown';
    console.error(`TASTEGEO admin authentication is not configured: ${fields}`);
    return redirectToLogin(request, returnTo, 'configuration');
  }

  const usernameMatches = secureStringEqual(username, config.username);
  const passwordMatches = await verifyPassword(password, currentPasswordHash());
  if (!usernameMatches || !passwordMatches) {
    recordLoginFailure(attemptKey);
    return redirectToLogin(request, returnTo, 'invalid');
  }

  clearLoginFailures(attemptKey);
  const { token, maxAge } = createAdminSessionToken();
  const response = NextResponse.redirect(new URL(returnTo, request.url), 303);
  response.cookies.set(ADMIN_SESSION_COOKIE, token, adminSessionCookieOptions(maxAge));
  response.headers.set('cache-control', 'no-store');
  return response;
}

function redirectToLogin(request: NextRequest, returnTo: string, error: string) {
  const url = new URL('/login', request.url);
  url.searchParams.set('error', error);
  url.searchParams.set('returnTo', returnTo);
  const response = NextResponse.redirect(url, 303);
  response.headers.set('cache-control', 'no-store');
  return response;
}
