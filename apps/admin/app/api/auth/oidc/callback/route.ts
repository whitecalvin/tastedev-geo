import { NextRequest, NextResponse } from 'next/server';
import { getAdminAuthConfig } from '@/lib/auth/config';
import { recordAudit } from '@/lib/auth/audit';
import { discover, exchangeCode, identityFromClaims, oidcConfig, openTransient, roleFromClaims } from '@/lib/auth/oidc';
import { ADMIN_SESSION_COOKIE, adminSessionCookieOptions, createSsoSessionToken } from '@/lib/auth/session';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

const OIDC_COOKIE = 'tastegeo_oidc';

// SSO 콜백 — state 확인 → 코드를 토큰으로 → id_token 서명 · nonce 확인 → 클레임으로 역할 → 세션. 역할이 안 맞으면 거부하고 감사에 남긴다.
export async function GET(request: NextRequest) {
  const t = translatorFor(request);
  const config = oidcConfig();
  const params = request.nextUrl.searchParams;
  const fail = (code: string) => {
    const response = NextResponse.redirect(new URL(`/login?error=${code}`, request.url), 303);
    response.cookies.delete({ name: OIDC_COOKIE, path: '/api/auth/oidc' });
    return response;
  };
  if (!config) return fail('sso-off');
  const auth = getAdminAuthConfig();
  const transient = openTransient<{ state: string; nonce: string; verifier: string; returnTo: string; at: number }>(request.cookies.get(OIDC_COOKIE)?.value, auth.sessionSecret);
  if (!transient || Date.now() - transient.at > 600_000 || params.get('state') !== transient.state) return fail('sso-state');
  if (params.get('error')) return fail('sso-denied');
  const code = params.get('code');
  if (!code) return fail('sso-state');
  try {
    const claims = await exchangeCode(config, await discover(config.issuer), code, transient.verifier, transient.nonce);
    const identity = identityFromClaims(claims);
    const role = roleFromClaims(claims, config);
    const audit = (ok: boolean, why: string) => recordAudit({ at: new Date().toISOString(), user: identity.username, role: role ?? '-', action: 'LOGIN', target: `SSO · ${why}`, status: ok ? 200 : 403, ok });
    if (!role) { audit(false, t('역할에 맞는 그룹 · 역할 값이 없음')); return fail('sso-role'); }
    audit(true, `${config.issuer}`);
    const { token, maxAge } = createSsoSessionToken({ subject: claims.sub, username: identity.username, displayName: identity.displayName, role });
    const response = NextResponse.redirect(new URL(transient.returnTo, request.url), 303);
    // The IdP return is a cross-site navigation. Lax permits the following top-level
    // GET to carry the newly issued session; write routes still enforce same origin.
    response.cookies.set(ADMIN_SESSION_COOKIE, token, { ...adminSessionCookieOptions(maxAge), sameSite: 'lax' });
    response.cookies.delete({ name: OIDC_COOKIE, path: '/api/auth/oidc' });
    response.headers.set('cache-control', 'no-store');
    return response;
  } catch (error) {
    console.error(`TASTEGEO SSO callback failed: ${error instanceof Error ? error.message : 'unknown'}`);
    return fail('sso-failed');
  }
}
