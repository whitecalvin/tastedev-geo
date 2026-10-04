import type { NextRequest } from 'next/server';
import { getAdminAuthConfig } from '@/lib/auth/config';
import { hashPassword } from '@/lib/auth/crypto';
import { PASSWORD_MAX, PASSWORD_MIN } from '@/lib/auth/credentials';
import { isRole } from '@/lib/auth/roles';
import { addUser, readUsers, toView, UserStoreError, usersFilePath, writeUsers } from '@/lib/auth/users';
import { guard, problem } from '@/lib/servers/api';
import { audited } from '@/lib/tastegeo/auth';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 운영자 계정 — GET 목록(주 관리자 + 계정 파일), POST 더하기 { username, displayName, role, password }. 관리자만(lib/auth/roles.ts).

export async function GET(request: NextRequest) {
  const denied = await guard(request, false); if (denied) return denied;
  const config = getAdminAuthConfig();
  const path = usersFilePath();
  return Response.json({
    editable: Boolean(path),
    builtin: { username: config.username, displayName: config.displayName, role: 'admin', builtin: true },
    users: readUsers(path).map(toView),
  }, { headers: { 'cache-control': 'no-store' } });
}

async function postHandler(request: NextRequest) {
  const t = translatorFor(request);
  const denied = await guard(request, true); if (denied) return denied;
  const path = usersFilePath();
  if (!path) return problem(409, 'NOT_CONFIGURED', t('계정 파일 자리가 없습니다(TASTEGEO_ADMIN_USERS_FILE 또는 TASTEGEO_ADMIN_CREDENTIALS_FILE).'));
  const body = await request.json().catch(() => null) as { username?: unknown; displayName?: unknown; role?: unknown; password?: unknown } | null;
  const username = typeof body?.username === 'string' ? body.username.trim() : '';
  const password = typeof body?.password === 'string' ? body.password : '';
  if (!isRole(body?.role)) return problem(400, 'INVALID_ROLE', t('역할은 viewer · editor · admin 가운데 하나입니다.'));
  if (password.length < PASSWORD_MIN || password.length > PASSWORD_MAX) return problem(400, 'INVALID_PASSWORD', t('첫 비밀번호는 {0}~{1}자입니다.', PASSWORD_MIN, PASSWORD_MAX));
  try {
    const users = addUser(readUsers(path), { username, displayName: typeof body?.displayName === 'string' ? body.displayName : username, role: body.role, passwordHash: await hashPassword(password) }, getAdminAuthConfig().username);
    writeUsers(path, users);
    return Response.json({ user: toView(users[users.length - 1]) }, { status: 201, headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    if (error instanceof UserStoreError) return problem(error.status, 'USER_STORE', error.message);
    return problem(500, 'USER_STORE_FAILED', t('계정 파일에 쓰지 못했습니다. 서비스 계정이 그 폴더에 쓸 수 있는지 확인하세요.'));
  }
}

export const POST = audited(postHandler);
