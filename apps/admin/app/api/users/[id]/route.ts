import type { NextRequest } from 'next/server';
import { hashPassword } from '@/lib/auth/crypto';
import { PASSWORD_MAX, PASSWORD_MIN } from '@/lib/auth/credentials';
import { isRole } from '@/lib/auth/roles';
import { getAdminSession } from '@/lib/auth/session';
import { readUsers, removeUser, toView, updateUser, UserStoreError, usersFilePath, writeUsers, type StoredUser } from '@/lib/auth/users';
import { guard, problem } from '@/lib/servers/api';
import { audited } from '@/lib/tastegeo/auth';
import { translatorFor } from '@/lib/i18n/server';
import type { Translate } from '@/lib/i18n/format';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 운영자 계정 하나 — PUT { displayName?, role?, disabled?, password? }(비밀번호를 주면 새로 정함), DELETE 지우기. 관리자만.
// 자기 계정의 역할을 낮추거나 막거나 지울 수는 없다(관리자가 아무도 없게 되는 일을 막는다).

type Context = { params: Promise<{ id: string }> };

function failed(error: unknown, t: Translate): Response {
  if (error instanceof UserStoreError) return problem(error.status, 'USER_STORE', t(error.message));
  return problem(500, 'USER_STORE_FAILED', t('계정 파일에 쓰지 못했습니다.'));
}

async function putHandler(request: NextRequest, context: Context) {
  const t = translatorFor(request);
  const denied = await guard(request, true); if (denied) return denied;
  const path = usersFilePath();
  if (!path) return problem(409, 'NOT_CONFIGURED', t('계정 파일 자리가 없습니다.'));
  const { id } = await context.params;
  const me = await getAdminSession();
  const body = await request.json().catch(() => null) as { displayName?: unknown; role?: unknown; disabled?: unknown; password?: unknown } | null;
  if (!body) return problem(400, 'INVALID_JSON', t('요청 형식이 올바르지 않습니다.'));
  const change: Partial<Pick<StoredUser, 'displayName' | 'role' | 'disabled' | 'passwordHash'>> = {};
  if (typeof body.displayName === 'string') change.displayName = body.displayName;
  if (body.role !== undefined) {
    if (!isRole(body.role)) return problem(400, 'INVALID_ROLE', t('역할은 viewer · editor · admin 가운데 하나입니다.'));
    change.role = body.role;
  }
  if (typeof body.disabled === 'boolean') change.disabled = body.disabled;
  if (me?.userId === `user:${id}` && ((change.role && change.role !== 'admin') || change.disabled)) {
    return problem(400, 'SELF_LOCKOUT', t('자기 계정의 역할을 낮추거나 막을 수 없습니다.'));
  }
  if (body.password !== undefined) {
    if (typeof body.password !== 'string' || body.password.length < PASSWORD_MIN || body.password.length > PASSWORD_MAX) {
      return problem(400, 'INVALID_PASSWORD', t('비밀번호는 {0}~{1}자입니다.', PASSWORD_MIN, PASSWORD_MAX));
    }
    change.passwordHash = await hashPassword(body.password);
  }
  try {
    const users = updateUser(readUsers(path), id, change);
    writeUsers(path, users);
    return Response.json({ user: toView(users.find((one) => one.id === id)!) }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) { return failed(error, t); }
}

async function deleteHandler(request: NextRequest, context: Context) {
  const t = translatorFor(request);
  const denied = await guard(request, true); if (denied) return denied;
  const path = usersFilePath();
  if (!path) return problem(409, 'NOT_CONFIGURED', t('계정 파일 자리가 없습니다.'));
  const { id } = await context.params;
  if ((await getAdminSession())?.userId === `user:${id}`) return problem(400, 'SELF_LOCKOUT', t('자기 계정은 지울 수 없습니다.'));
  try {
    writeUsers(path, removeUser(readUsers(path), id));
    return new Response(null, { status: 204 });
  } catch (error) { return failed(error, t); }
}

export const PUT = audited(putHandler);
export const DELETE = audited(deleteHandler);
