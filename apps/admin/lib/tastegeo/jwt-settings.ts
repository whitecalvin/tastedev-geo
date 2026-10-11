// SSO(JWT · OpenID Connect) 설정 — 서버(TASTEGEO)가 OIDC 제공자(Keycloak · Azure AD 등)가 서명한 Bearer 토큰으로 사용자를
// 들이고, 정해 둔 클레임에서 역할을 읽는다. 서버 REST: /rest/security/jwt.json. 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

import { k } from '@/lib/i18n/format';

export type JwtSettings = {
  enabled: boolean;
  issuer: string;
  audience?: string;
  jwksUri?: string;
  jwks?: string;
  userClaim: string;
  rolesClaim: string;
  roleMap: Record<string, string>;
  leewaySeconds: number;
};

export const EMPTY_JWT_SETTINGS: JwtSettings = { enabled: false, issuer: '', userClaim: 'preferred_username', rolesClaim: 'roles', roleMap: {}, leewaySeconds: 60 };

/** 서버 문서를 화면 값으로(모르는 값은 기본값). */
export function parseJwtSettings(value: unknown): JwtSettings {
  const body = (value ?? {}) as Partial<JwtSettings>;
  const text = (field: unknown) => (typeof field === 'string' ? field : undefined);
  const roleMap = body.roleMap && typeof body.roleMap === 'object' ? Object.fromEntries(Object.entries(body.roleMap).filter(([, to]) => typeof to === 'string')) as Record<string, string> : {};
  return {
    enabled: body.enabled === true,
    issuer: text(body.issuer) ?? '',
    audience: text(body.audience),
    jwksUri: text(body.jwksUri),
    jwks: text(body.jwks),
    userClaim: text(body.userClaim) ?? EMPTY_JWT_SETTINGS.userClaim,
    rolesClaim: text(body.rolesClaim) ?? EMPTY_JWT_SETTINGS.rolesClaim,
    roleMap,
    leewaySeconds: typeof body.leewaySeconds === 'number' ? body.leewaySeconds : EMPTY_JWT_SETTINGS.leewaySeconds,
  };
}

/** 「제공자 역할 = 서버 역할」 줄들 ↔ 역할 연결. */
export function parseRoleMap(text: string): Record<string, string> {
  const map: Record<string, string> = {};
  for (const line of text.split('\n')) {
    const [from, to] = line.split('=').map((part) => part?.trim() ?? '');
    if (from && to) map[from] = to;
  }
  return map;
}
export function formatRoleMap(map: Record<string, string>): string {
  return Object.entries(map).map(([from, to]) => `${from} = ${to}`).join('\n');
}

const URL_PATTERN = /^https?:\/\/\S{1,500}$/;
const CLAIM = /^[A-Za-z0-9_.:/-]{1,128}$/;

/** 저장 전 검사 — 틀리면 까닭(한국어 원문), 맞으면 null. */
export function jwtSettingsProblem(settings: JwtSettings): string | null {
  if (!URL_PATTERN.test(settings.issuer)) return k('발급자(issuer)는 http(s) 주소입니다.');
  if (settings.jwksUri && !URL_PATTERN.test(settings.jwksUri)) return k('공개 키 주소는 http(s) 주소입니다.');
  if (settings.enabled && !settings.jwksUri && !settings.jwks?.trim()) return k('공개 키 주소나 공개 키(JWKS)가 필요합니다.');
  if (settings.jwks?.trim()) {
    try { if (!Array.isArray((JSON.parse(settings.jwks) as { keys?: unknown }).keys)) return k('공개 키(JWKS)는 keys 목록이 있는 JSON 입니다.'); } catch { return k('공개 키(JWKS)는 keys 목록이 있는 JSON 입니다.'); }
  }
  if (!CLAIM.test(settings.userClaim) || !CLAIM.test(settings.rolesClaim)) return k('클레임 이름은 영문 · 숫자 · _ . : / - 만 씁니다.');
  if (!Number.isInteger(settings.leewaySeconds) || settings.leewaySeconds < 0 || settings.leewaySeconds > 3600) return k('시계 오차는 0~3600초입니다.');
  return null;
}

/** 서버에 보낼 문서 — 빈 선택 칸은 뺀다. */
export function jwtSettingsDocument(settings: JwtSettings): Record<string, unknown> {
  return {
    enabled: settings.enabled,
    issuer: settings.issuer.trim(),
    ...(settings.audience?.trim() ? { audience: settings.audience.trim() } : {}),
    ...(settings.jwksUri?.trim() ? { jwksUri: settings.jwksUri.trim() } : {}),
    ...(settings.jwks?.trim() ? { jwks: settings.jwks.trim() } : {}),
    userClaim: settings.userClaim.trim(),
    rolesClaim: settings.rolesClaim.trim(),
    roleMap: settings.roleMap,
    leewaySeconds: settings.leewaySeconds,
  };
}
