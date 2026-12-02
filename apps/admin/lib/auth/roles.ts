import { k, kf } from '@/lib/i18n/format';
import { stateRestoreMode } from '@/lib/tastegeo/state-restore';
// 운영자 역할 — 읽기 전용 · 편집자 · 관리자. 어느 요청에 어느 역할이 필요한지를 한곳에 둔다(lib/tastegeo/auth.ts · lib/servers/api.ts 가 쓴다).
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

export const ROLES = ['viewer', 'editor', 'admin'] as const;
export type Role = typeof ROLES[number];

export const ROLE_LABEL: Record<Role, string> = { viewer: k('읽기 전용'), editor: k('편집자'), admin: k('관리자') };
export const ROLE_TEXT: Record<Role, string> = {
  viewer: k('허용된 화면의 조회 기능만 사용하며 데이터를 변경하지 못합니다.'),
  editor: k('카탈로그(워크스페이스 · 저장소 · 레이어 · 스타일 · 그룹), 서비스 설정, 타일 캐시를 바꿉니다.'),
  admin: k('편집자 일에 더해 연결 관리, 서버 제어, 백업 · 복원, 보안 설정과 운영자 계정을 다룹니다.'),
};

export function isRole(value: unknown): value is Role {
  return typeof value === 'string' && (ROLES as readonly string[]).includes(value);
}

export function roleAtLeast(role: Role, minimum: Role): boolean {
  return ROLES.indexOf(role) >= ROLES.indexOf(minimum);
}

/** 관리자만 — 연결 · 서비스 제어 · 복원 · 운영 작업 · 계정. */
const ADMIN_ONLY: Array<[RegExp, RegExp]> = [
  [/^.*$/, /^\/api\/tastegeo\/catalog\/file-preparation$/],
  [/^.*$/, /^\/api\/system\/diagnostics$/],
  [/^.*$/, /^\/api\/tastegeo\/features\/recovery$/],
  [/^(POST|PUT|DELETE|PATCH)$/, /^\/api\/servers(?:\/(?!select$)[^/]+(?:\/copy)?)?$/],
  [/^(POST|PUT|DELETE|PATCH)$/, /^\/api\/system\/service$/],
  // A state export contains authentication hashes as well as catalog data.
  [/^.*$/, /^\/api\/tastegeo\/state$/],
  [/^(POST|PUT|DELETE|PATCH)$/, /^\/api\/tastegeo\/system\/[^/]+$/],
  [/^.*$/, /^\/api\/tastegeo\/system\/(?:security|roles)$/],
  [/^.*$/, /^\/api\/tastegeo\/security(?:\/|$)/],
  [/^(POST|PUT|DELETE|PATCH)$/, /^\/api\/tastegeo\/samples$/],
  [/^(POST|PUT|DELETE|PATCH)$/, /^\/api\/tastegeo\/(?:cluster|control-flow)$/],
  [/^(POST|PUT|DELETE|PATCH)$/, /^\/api\/alerts(?:\/test)?$/],
  [/^.*$/, /^\/api\/users(?:\/.*)?$/],
  [/^.*$/, /^\/api\/audit(?:\/.*)?$/],
];

/** 바꾸지 않는 POST — 읽기 전용도 쓴다(연결 고르기 · 마이그레이션 보고 · 복원 검사). */
const READ_POSTS: RegExp[] = [/^\/api\/servers\/select$/, /^\/api\/tastegeo\/migration\/report$/, /^\/api\/bundle\/export$/];

/**
 * 요청에 필요한 최소 역할. GET · HEAD 는 읽기 전용, 바꾸는 요청은 편집자, 위의 목록은 관리자.
 * 복원 검사(POST /api/tastegeo/state?dryRun=true)는 관리자 목록에 걸리지만 바꾸지 않으므로 편집자로 내린다.
 */
export function requiredRole(method: string, path: string, search = ''): Role {
  // Next decodes route parameters; authorization must use the same path identity.
  // An invalid escape must never fall through to an ordinary read/write role.
  try { path = decodeURIComponent(path); } catch { return 'admin'; }
  const upper = method.toUpperCase();
  for (const [methods, paths] of ADMIN_ONLY) {
    if (methods.test(upper) && paths.test(path)) {
      if (upper === 'POST' && path === '/api/tastegeo/state' && stateRestoreMode(search) === 'check') return 'editor';
      return 'admin';
    }
  }
  if (upper === 'GET' || upper === 'HEAD') return 'viewer';
  if (upper === 'POST' && READ_POSTS.some((pattern) => pattern.test(path))) return 'viewer';
  return 'editor';
}

export function forbiddenMessage(role: Role, needed: Role): string {
  return kf('{0} 계정은 이 일을 할 수 없습니다({1} 이상 필요).', ROLE_LABEL[role], ROLE_LABEL[needed]);
}
