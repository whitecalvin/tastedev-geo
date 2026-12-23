import { NextRequest } from 'next/server';
import { CredentialStoreUnavailable } from '@/lib/auth/credentials';
import { localAuthRedirect } from '@/lib/auth/redirect';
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
import { recordAudit } from '@/lib/auth/audit';
import { readUsers, usersFilePath } from '@/lib/auth/users';
import { translatorFor } from '@/lib/i18n/server';
import { AUTH_BODY_MAX, BodyReadError, readBodyBytes } from '@/lib/http/bounded-body';
import { k } from '@/lib/i18n/format';

export const runtime = 'nodejs';

export async function POST(request: NextRequest) {
  const t = translatorFor(request);
  if (!hasSameOrigin(request)) {
    return Response.json({ status: 403, code: 'INVALID_ORIGIN', message: t('허용되지 않은 요청입니다.'), details: [] }, { status: 403 });
  }

  let formData: FormData;
  try {
    const bytes = await readBodyBytes(request, AUTH_BODY_MAX, { signal: request.signal });
    formData = await new Response(bytes, { headers: { 'content-type': request.headers.get('content-type') ?? '' } }).formData();
  } catch (error) {
    if (error instanceof BodyReadError) return Response.json({ status: error.status, code: error.code, message: t(error.status === 413 ? k('로그인 요청이 너무 큽니다.') : k('로그인 요청 형식이 올바르지 않습니다.')), details: [] }, { status: error.status });
    return Response.json({ status: 400, code: 'INVALID_FORM', message: t('로그인 요청 형식이 올바르지 않습니다.'), details: [] }, { status: 400 });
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

  // 주 관리자(admin.env) 먼저, 아니면 운영자 계정 파일(lib/auth/users.ts). 없는 이름도 해시를 한 번 맞춰 걸리는 시간을 비슷하게.
  const builtin = secureStringEqual(username, config.username);
  const stored = builtin ? undefined : readUsers(usersFilePath()).find((one) => one.username.toLowerCase() === username.toLowerCase());
  let hash: string;
  try {
    hash = builtin ? currentPasswordHash() : stored?.passwordHash ?? currentPasswordHash();
  } catch (error) {
    if (error instanceof CredentialStoreUnavailable) return redirectToLogin(request, returnTo, 'configuration');
    throw error;
  }
  const passwordMatches = await verifyPassword(password, hash);
  const audit = (ok: boolean, why: string) => recordAudit({
    at: new Date().toISOString(), user: username.slice(0, 64) || t('(빈 이름)'), role: builtin ? 'admin' : stored?.role ?? '-',
    action: 'LOGIN', target: why, status: ok ? 200 : 401, ok,
  });
  if (!passwordMatches || (!builtin && (!stored || stored.disabled))) {
    recordLoginFailure(attemptKey);
    audit(false, stored?.disabled && passwordMatches ? t('막힌 계정') : t('이름이나 비밀번호가 틀림'));
    return redirectToLogin(request, returnTo, 'invalid');
  }

  clearLoginFailures(attemptKey);
  audit(true, builtin ? t('주 관리자') : t('운영자'));
  const { token, maxAge } = createAdminSessionToken(Date.now(), builtin ? undefined : stored);
  const response = localAuthRedirect(returnTo);
  response.cookies.set(ADMIN_SESSION_COOKIE, token, adminSessionCookieOptions(maxAge));
  response.headers.set('cache-control', 'no-store');
  return response;
}

function redirectToLogin(request: NextRequest, returnTo: string, error: string) {
  const url = new URL('/login', 'https://tastegeo.invalid');
  url.searchParams.set('error', error);
  url.searchParams.set('returnTo', returnTo);
  const response = localAuthRedirect(`${url.pathname}${url.search}`);
  response.headers.set('cache-control', 'no-store');
  return response;
}
