import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute } from 'node:path';
import { k, kf } from '@/lib/i18n/format';

// 관리자 비밀번호 바꾸기 — 바꾼 비밀번호의 해시는 서비스 계정이 쓸 수 있는 파일(TASTEGEO_ADMIN_CREDENTIALS_FILE)에 둔다.
// 설치본의 admin.env 는 관리자 · root 만 고칠 수 있으므로 화면이 고치지 않는다. 이 파일이 있으면 admin.env 의
// TASTEGEO_ADMIN_PASSWORD_HASH 보다 먼저 쓰고, 없거나 읽을 수 없으면 admin.env 의 값(설치 때 만든 첫 비밀번호)을 쓴다.
//   Windows  %ProgramData%\TASTEGEO\state\admin-credentials   (LocalService 가 고칠 수 있음)
//   Linux    /var/lib/tastegeo/admin/credentials               (tastegeo 사용자 0700 폴더)
// 파일 내용은 해시 한 줄(pbkdf2-sha256$…)뿐이다. 평문 비밀번호는 어디에도 남기지 않는다.

export const PASSWORD_MIN = 12;
export const PASSWORD_MAX = 512;
const HASH_MAX = 2_048;

/** 해시를 가리키는 짧은 표 — 세션에 넣어, 비밀번호가 바뀌면 그 전에 받은 세션을 모두 무효로 만든다. */
export function credentialTag(passwordHash: string): string {
  return createHash('sha256').update(passwordHash, 'utf8').digest('base64url').slice(0, 22);
}

function looksLikeHash(value: string): boolean {
  return (value.startsWith('pbkdf2-sha256$') || value.startsWith('pbkdf2-sha256:')) && value.length <= HASH_MAX && !/\s/.test(value);
}

/** 저장된 해시. 경로가 없거나 파일이 없거나 꼴이 틀리면 null(그때는 admin.env 의 해시를 쓴다). */
export function readStoredPasswordHash(path: string | undefined): string | null {
  if (!path) return null;
  try {
    const value = readFileSync(path, 'utf8').trim();
    return looksLikeHash(value) ? value : null;
  } catch {
    return null;
  }
}

/** 지금 쓰는 해시 — 바꾼 것이 있으면 그것, 없으면 설치 때 정한 것. */
export function effectivePasswordHash(environmentHash: string, path: string | undefined): string {
  return readStoredPasswordHash(path) ?? environmentHash;
}

/** 새 해시를 원자적으로 쓴다(같은 폴더의 임시 파일 → 이름 바꾸기, 0600). */
export function writeStoredPasswordHash(path: string, passwordHash: string): void {
  if (!isAbsolute(path)) throw new Error('TASTEGEO_ADMIN_CREDENTIALS_FILE must be an absolute path.');
  if (!looksLikeHash(passwordHash)) throw new Error('Refusing to store an invalid password hash.');
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
  const temporary = `${path}.${process.pid}.${Date.now()}.tmp`;
  try {
    writeFileSync(temporary, `${passwordHash}\n`, { encoding: 'utf8', mode: 0o600, flag: 'wx' });
    renameSync(temporary, path);
  } catch (error) {
    rmSync(temporary, { force: true });
    throw error;
  }
}

/** 새 비밀번호 검사 — 틀리면 화면에 보일 한국어 이유, 맞으면 null. */
export function newPasswordProblem(current: string, next: string, confirm: string): string | null {
  if (next.length < PASSWORD_MIN) return kf('새 비밀번호는 {0}자 이상이어야 합니다.', PASSWORD_MIN);
  if (next.length > PASSWORD_MAX) return kf('새 비밀번호는 {0}자 이하여야 합니다.', PASSWORD_MAX);
  if (next !== confirm) return k('새 비밀번호와 확인이 다릅니다.');
  if (next === current) return k('지금 비밀번호와 다른 비밀번호를 쓰세요.');
  return null;
}
