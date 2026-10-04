import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join } from 'node:path';
import { isRole, type Role } from './roles';
import { k, kf } from '@/lib/i18n/format';

// 운영자 계정 — admin.env 의 주 관리자 말고 더 둘 사람들. 파일(TASTEGEO_ADMIN_USERS_FILE, 없으면 비밀번호 파일과 같은 폴더의 users.json)에
// 이름 · 표시 이름 · 역할 · 비밀번호 해시를 둔다. 평문 비밀번호는 어디에도 남기지 않는다. 쓰기는 임시 파일 → 이름 바꾸기(0600).

export type StoredUser = {
  id: string;
  username: string;
  displayName: string;
  role: Role;
  passwordHash: string;
  disabled: boolean;
  createdAt: string;
  updatedAt: string;
};

export type UserView = Omit<StoredUser, 'passwordHash'> & { builtin: boolean };

export const USERNAME = /^[A-Za-z0-9][A-Za-z0-9._@-]{1,63}$/;
const MAX_USERS = 200;

/** 계정 파일 경로 — 정해 두지 않았으면 비밀번호 파일 옆. 둘 다 없으면 null(계정을 더할 수 없다). */
export function usersFilePath(environment: Record<string, string | undefined> = process.env): string | null {
  const explicit = environment.TASTEGEO_ADMIN_USERS_FILE?.trim();
  if (explicit) return explicit;
  const credentials = environment.TASTEGEO_ADMIN_CREDENTIALS_FILE?.trim();
  return credentials ? join(dirname(credentials), 'users.json') : null;
}

function isStoredUser(value: unknown): value is StoredUser {
  const one = value as Partial<StoredUser> | null;
  return Boolean(one) && typeof one!.id === 'string' && typeof one!.username === 'string' && USERNAME.test(one!.username)
    && typeof one!.displayName === 'string' && isRole(one!.role) && typeof one!.passwordHash === 'string'
    && one!.passwordHash.startsWith('pbkdf2-sha256') && typeof one!.disabled === 'boolean';
}

export function readUsers(path: string | null): StoredUser[] {
  if (!path) return [];
  try {
    const parsed = JSON.parse(readFileSync(path, 'utf8')) as { users?: unknown };
    return Array.isArray(parsed.users) ? parsed.users.filter(isStoredUser) : [];
  } catch {
    return [];
  }
}

export function writeUsers(path: string, users: StoredUser[]): void {
  if (!isAbsolute(path)) throw new Error('TASTEGEO_ADMIN_USERS_FILE must be an absolute path.');
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
  const temporary = `${path}.${process.pid}.${Date.now()}.tmp`;
  try {
    writeFileSync(temporary, `${JSON.stringify({ version: 1, users }, null, 2)}\n`, { encoding: 'utf8', mode: 0o600, flag: 'wx' });
    renameSync(temporary, path);
  } catch (error) {
    rmSync(temporary, { force: true });
    throw error;
  }
}

export function toView(user: StoredUser): UserView {
  const { passwordHash: _hash, ...rest } = user;
  void _hash;
  return { ...rest, builtin: false };
}

export class UserStoreError extends Error {
  constructor(public readonly status: number, message: string) { super(message); }
}

/** 이름 검사 — 주 관리자 이름 · 이미 있는 이름(대소문자 무시)은 못 쓴다. */
export function usernameProblem(username: string, users: StoredUser[], builtinUsername: string, except?: string): string | null {
  if (!USERNAME.test(username)) return k('이름은 영문 · 숫자로 시작하는 2~64자(영문 · 숫자 · . _ @ -)여야 합니다.');
  const wanted = username.toLowerCase();
  if (wanted === builtinUsername.toLowerCase()) return k('주 관리자와 같은 이름은 쓸 수 없습니다.');
  if (users.some((one) => one.id !== except && one.username.toLowerCase() === wanted)) return k('같은 이름의 계정이 있습니다.');
  return null;
}

export function addUser(users: StoredUser[], input: { username: string; displayName: string; role: Role; passwordHash: string }, builtinUsername: string, now = new Date()): StoredUser[] {
  if (users.length >= MAX_USERS) throw new UserStoreError(409, kf('계정은 {0}개까지입니다.', MAX_USERS));
  const problem = usernameProblem(input.username, users, builtinUsername);
  if (problem) throw new UserStoreError(400, problem);
  const stamp = now.toISOString();
  return [...users, {
    id: randomUUID(), username: input.username, displayName: input.displayName.trim().slice(0, 160) || input.username,
    role: input.role, passwordHash: input.passwordHash, disabled: false, createdAt: stamp, updatedAt: stamp,
  }];
}

export function updateUser(users: StoredUser[], id: string, change: Partial<Pick<StoredUser, 'displayName' | 'role' | 'disabled' | 'passwordHash'>>, now = new Date()): StoredUser[] {
  const index = users.findIndex((one) => one.id === id);
  if (index < 0) throw new UserStoreError(404, k('계정을 찾지 못했습니다.'));
  const next = [...users];
  next[index] = {
    ...users[index],
    ...(change.displayName !== undefined ? { displayName: change.displayName.trim().slice(0, 160) || users[index].username } : {}),
    ...(change.role !== undefined ? { role: change.role } : {}),
    ...(change.disabled !== undefined ? { disabled: change.disabled } : {}),
    ...(change.passwordHash !== undefined ? { passwordHash: change.passwordHash } : {}),
    updatedAt: now.toISOString(),
  };
  return next;
}

export function removeUser(users: StoredUser[], id: string): StoredUser[] {
  if (!users.some((one) => one.id === id)) throw new UserStoreError(404, k('계정을 찾지 못했습니다.'));
  return users.filter((one) => one.id !== id);
}
