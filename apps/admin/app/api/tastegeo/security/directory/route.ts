import { apiErrorResponse, audited, requireApiUser } from '@/lib/tastegeo/auth';
import { TasteGeoClientError, tasteGeoRequest } from '@/lib/tastegeo/client';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

// 사용자 · 그룹 · 역할 — 고른 연결의 GeoServer 꼴 보안 REST(/rest/security/usergroup · /rest/security/roles)를 잇는다.
//   GET   {users:[{name, roles, groups, authKey}], groups:[{name, roles}], roles:[…]}
//   POST  {action, …} — addUser{name,password,enabled} · updateUser{name,password?,enabled?} · removeUser{name}
//         addGroup{name} · removeGroup{name} · addRole{name} · removeRole{name}
//         assignRole{role,user|group} · unassignRole{role,user|group} · addMember{user,group} · removeMember{user,group}
//         issueKey{name} → {authkey}(한 번만 보인다) · revokeKey{name} — 인증 키(?authkey=, TASTEGEO)
// 바꾸기는 관리자만(lib/auth/roles.ts), 비밀번호는 감사 기록에서 가려진다.

const NAME = /^[^/\\?#:,\s]{1,256}$/;
const MAX_USERS = 300;
const enc = encodeURIComponent;

async function json(path: string): Promise<unknown> {
  try { return await (await tasteGeoRequest(path, { headers: { accept: 'application/json' } })).json(); }
  catch (error) { if (error instanceof TasteGeoClientError && error.body.status === 404) return null; throw error; }
}
const list = (value: unknown, key: string): string[] => {
  const raw = (value as Record<string, unknown> | null)?.[key];
  const items = Array.isArray(raw) ? raw : raw === undefined || raw === null ? [] : [raw];
  return items.map((one) => (typeof one === 'string' ? one : typeof (one as { userName?: unknown })?.userName === 'string' ? (one as { userName: string }).userName : null)).filter((one): one is string => Boolean(one));
};
const pool = async <T, R>(items: T[], work: (item: T) => Promise<R>): Promise<R[]> => {
  const out: R[] = new Array(items.length);
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(6, items.length) }, async () => { while (next < items.length) { const index = next++; out[index] = await work(items[index]); } }));
  return out;
};

export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const [rolesDocument, usersDocument, groupsDocument] = await Promise.all([json('/rest/security/roles.json'), json('/rest/security/usergroup/users.json'), json('/rest/security/usergroup/groups.json')]);
    const userNames = list(usersDocument, 'users').slice(0, MAX_USERS);
    const listed = (usersDocument as { users?: Array<{ userName?: string; enabled?: unknown; authKey?: unknown }> } | null)?.users ?? [];
    const enabled = new Map(listed.map((one) => [one.userName, one.enabled !== false]));
    const withKey = new Set(listed.filter((one) => one.authKey === true).map((one) => one.userName));
    const users = await pool(userNames, async (name) => ({
      name,
      enabled: enabled.get(name) ?? true,
      authKey: withKey.has(name),
      roles: list(await json(`/rest/security/roles/user/${enc(name)}.json`), 'roles'),
      groups: list(await json(`/rest/security/usergroup/user/${enc(name)}/groups.json`), 'groups'),
    }));
    const groups = await pool(list(groupsDocument, 'groups'), async (name) => ({ name, roles: list(await json(`/rest/security/roles/group/${enc(name)}.json`), 'roles') }));
    return Response.json({ users, groups, roles: list(rolesDocument, 'roles'), truncated: list(usersDocument, 'users').length > MAX_USERS }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) { return apiErrorResponse(error); }
}

type Action = { action?: unknown; name?: unknown; password?: unknown; enabled?: unknown; role?: unknown; user?: unknown; group?: unknown };

export const POST = audited(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const body = await request.json().catch(() => null) as Action | null;
  const text = (value: unknown) => (typeof value === 'string' && NAME.test(value) ? value : null);
  const bad = () => Response.json({ status: 400, code: 'INVALID_ACTION', message: t('요청이 올바르지 않습니다.'), details: [] }, { status: 400 });
  if (!body || typeof body.action !== 'string') return bad();
  const name = text(body.name);
  const role = text(body.role);
  const user = text(body.user);
  const group = text(body.group);
  const password = typeof body.password === 'string' && body.password.length >= 1 && body.password.length <= 4096 ? body.password : null;
  const enabled = typeof body.enabled === 'boolean' ? body.enabled : undefined;
  let call: { method: 'POST' | 'DELETE'; path: string; body?: string } | null = null;
  switch (body.action) {
    case 'addUser': if (name && password) call = { method: 'POST', path: '/rest/security/usergroup/users', body: JSON.stringify({ user: { userName: name, password, enabled: enabled ?? true } }) }; break;
    case 'updateUser': if (name && (password || enabled !== undefined)) call = { method: 'POST', path: `/rest/security/usergroup/user/${enc(name)}`, body: JSON.stringify({ user: { ...(password ? { password } : {}), ...(enabled !== undefined ? { enabled } : {}) } }) }; break;
    case 'removeUser': if (name) call = { method: 'DELETE', path: `/rest/security/usergroup/user/${enc(name)}` }; break;
    case 'issueKey': case 'revokeKey':
      if (name) call = { method: body.action === 'issueKey' ? 'POST' : 'DELETE', path: `/rest/security/usergroup/user/${enc(name)}/authkey` };
      break;
    case 'addGroup': if (name) call = { method: 'POST', path: `/rest/security/usergroup/group/${enc(name)}` }; break;
    case 'removeGroup': if (name) call = { method: 'DELETE', path: `/rest/security/usergroup/group/${enc(name)}` }; break;
    case 'addRole': if (name) call = { method: 'POST', path: `/rest/security/roles/role/${enc(name)}` }; break;
    case 'removeRole': if (name) call = { method: 'DELETE', path: `/rest/security/roles/role/${enc(name)}` }; break;
    case 'assignRole': case 'unassignRole':
      if (role && (user || group)) call = { method: body.action === 'assignRole' ? 'POST' : 'DELETE', path: `/rest/security/roles/role/${enc(role)}/${user ? 'user' : 'group'}/${enc((user ?? group)!)}` };
      break;
    case 'addMember': case 'removeMember':
      if (user && group) call = { method: body.action === 'addMember' ? 'POST' : 'DELETE', path: `/rest/security/usergroup/user/${enc(user)}/group/${enc(group)}` };
      break;
  }
  if (!call) return bad();
  try {
    const response = await tasteGeoRequest(call.path, { method: call.method, ...(call.body ? { body: call.body, headers: { 'content-type': 'application/json' } } : {}) });
    // 새 인증 키는 화면에 한 번만 넘긴다(감사 기록에는 요청만 남고 응답은 남지 않는다).
    if (body.action === 'issueKey') {
      const issued = await response.json().catch(() => null) as { authkey?: unknown } | null;
      if (typeof issued?.authkey !== 'string') return Response.json({ status: 502, code: 'NO_AUTHKEY', message: t('서버가 인증 키를 돌려주지 않았습니다.'), details: [] }, { status: 502 });
      return Response.json({ authkey: issued.authkey }, { headers: { 'cache-control': 'no-store' } });
    }
    return new Response(null, { status: response.status === 201 ? 201 : 200 });
  } catch (error) { return apiErrorResponse(error); }
});
