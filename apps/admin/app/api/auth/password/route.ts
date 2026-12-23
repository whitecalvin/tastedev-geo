import { NextRequest, NextResponse } from 'next/server';
import { getAdminAuthConfig } from '@/lib/auth/config';
import { hashPassword, verifyPassword } from '@/lib/auth/crypto';
import { newPasswordProblem, PASSWORD_MAX, writeStoredPasswordHash } from '@/lib/auth/credentials';
import { clearLoginFailures, hasSameOrigin, isLoginRateLimited, loginAttemptKey, recordLoginFailure } from '@/lib/auth/request';
import {
  ADMIN_SESSION_COOKIE,
  adminSessionCookieOptions,
  createAdminSessionToken,
  currentPasswordHash,
  getAdminSession,
  storedUserOf,
} from '@/lib/auth/session';
import { recordAudit } from '@/lib/auth/audit';
import { readUsers, updateUser, usersFilePath, writeUsers } from '@/lib/auth/users';
import { translatorFor } from '@/lib/i18n/server';
import { AUTH_BODY_MAX, BodyReadError, readBodyText } from '@/lib/http/bounded-body';
import { k } from '@/lib/i18n/format';

export const runtime = 'nodejs';

// 관리자 비밀번호 바꾸기 — POST { currentPassword, newPassword, confirmPassword }(JSON).
// 로그인한 관리자만, 같은 출처만, 지금 비밀번호가 맞아야 한다(틀린 횟수는 로그인과 같은 규칙으로 막는다).
// 새 해시는 TASTEGEO_ADMIN_CREDENTIALS_FILE 에 쓰고(lib/auth/credentials.ts), 이 브라우저에는 새 세션을 준다.
// 다른 곳의 세션은 비밀번호 표가 맞지 않아 끝난다.

function problem(status: number, code: string, message: string) {
  return Response.json({ status, code, message }, { status, headers: { 'cache-control': 'no-store' } });
}

export async function POST(request: NextRequest) {
  const t = translatorFor(request);
  if (!hasSameOrigin(request)) return problem(403, 'INVALID_ORIGIN', t('허용되지 않은 요청입니다.'));
  const user = await getAdminSession();
  if (!user) return problem(401, 'UNAUTHENTICATED', t('다시 로그인하세요.'));
  if (user.sso) return problem(409, 'SSO_ACCOUNT', t('SSO 계정의 비밀번호는 회사 IdP 에서 바꿉니다.'));
  // 운영자 계정이면 계정 파일의 자기 해시를 바꾼다(주 관리자는 아래의 자격 증명 파일).
  const stored = user.builtin ? null : storedUserOf(user.userId);
  if (!user.builtin && !stored) return problem(401, 'UNAUTHENTICATED', t('다시 로그인하세요.'));

  let body: { currentPassword?: unknown; newPassword?: unknown; confirmPassword?: unknown };
  try {
    body = JSON.parse(await readBodyText(request, AUTH_BODY_MAX, { signal: request.signal }));
  } catch (error) {
    if (error instanceof BodyReadError) return problem(error.status, error.code, t(error.status === 413 ? k('요청이 너무 큽니다.') : k('요청 형식이 올바르지 않습니다.')));
    return problem(400, 'INVALID_JSON', t('요청 형식이 올바르지 않습니다.'));
  }
  const text = (value: unknown) => (typeof value === 'string' ? value.slice(0, PASSWORD_MAX + 1) : '');
  const current = text(body.currentPassword);
  const next = text(body.newPassword);
  const confirm = text(body.confirmPassword);

  const config = getAdminAuthConfig();
  if (user.builtin && !config.credentialsFile) {
    return problem(409, 'NOT_CONFIGURED', t('이 설치는 화면에서 비밀번호를 바꿀 수 없습니다(TASTEGEO_ADMIN_CREDENTIALS_FILE 없음). 설치 스크립트를 다시 실행하세요.'));
  }

  const attemptKey = `password:${loginAttemptKey(request)}`;
  if (isLoginRateLimited(attemptKey)) return problem(429, 'RATE_LIMITED', t('틀린 시도가 많습니다. 15분 뒤 다시 시도하세요.'));
  if (!(await verifyPassword(current, stored ? stored.passwordHash : currentPasswordHash()))) {
    recordLoginFailure(attemptKey);
    return problem(400, 'WRONG_PASSWORD', t('지금 비밀번호가 맞지 않습니다.'));
  }
  clearLoginFailures(attemptKey);

  const reason = newPasswordProblem(current, next, confirm);
  if (reason) return problem(400, 'INVALID_PASSWORD', reason);

  let session: { token: string; maxAge: number };
  try {
    const hash = await hashPassword(next);
    if (stored) {
      const path = usersFilePath()!;
      const users = updateUser(readUsers(path), stored.id, { passwordHash: hash });
      writeUsers(path, users);
      session = createAdminSessionToken(Date.now(), users.find((one) => one.id === stored.id));
    } else {
      writeStoredPasswordHash(config.credentialsFile!, hash);
      session = createAdminSessionToken();
    }
  } catch {
    return problem(500, 'WRITE_FAILED', t('새 비밀번호를 저장하지 못했습니다. 서비스 계정이 자격 증명 파일에 쓸 수 있는지 확인하세요.'));
  }
  recordAudit({ at: new Date().toISOString(), user: user.username, role: user.role, action: 'PASSWORD', target: t('자기 비밀번호 바꿈'), status: 200, ok: true });

  const { token, maxAge } = session;
  const response = NextResponse.json({ status: 200, message: t('비밀번호를 바꿨습니다. 다른 곳의 로그인은 끝났습니다.') }, { headers: { 'cache-control': 'no-store' } });
  response.cookies.set(ADMIN_SESSION_COOKIE, token, adminSessionCookieOptions(maxAge));
  return response;
}
