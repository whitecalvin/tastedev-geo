import { NextRequest, NextResponse } from 'next/server';
import { localAuthRedirect } from '@/lib/auth/redirect';
import { randomBytes } from 'node:crypto';
import { getAdminAuthConfig } from '@/lib/auth/config';
import { safeReturnPath } from '@/lib/auth/navigation';
import { authorizationUrl, discover, oidcConfig, pkcePair, sealTransient } from '@/lib/auth/oidc';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

const OIDC_COOKIE = 'tastegeo_oidc';

// SSO 시작 — state · nonce · PKCE 검증자를 봉한 쿠키(10분)에 두고 IdP 로그인 화면으로 보낸다(lib/auth/oidc.ts).
export async function GET(request: NextRequest) {
  const config = oidcConfig();
  const fail = (code: string) => localAuthRedirect(`/login?error=${code}`);
  if (!config) return fail('sso-off');
  try {
    const discovery = await discover(config.issuer);
    const { verifier, challenge } = pkcePair();
    const state = randomBytes(16).toString('base64url');
    const nonce = randomBytes(16).toString('base64url');
    const returnTo = safeReturnPath(request.nextUrl.searchParams.get('returnTo'));
    const response = NextResponse.redirect(authorizationUrl(config, discovery.authorization_endpoint, state, nonce, challenge), 303);
    response.cookies.set(OIDC_COOKIE, sealTransient({ state, nonce, verifier, returnTo, at: Date.now() }, getAdminAuthConfig().sessionSecret), {
      httpOnly: true, sameSite: 'lax', secure: process.env.NODE_ENV === 'production', path: '/api/auth/oidc', maxAge: 600,
    });
    response.headers.set('cache-control', 'no-store');
    return response;
  } catch (error) {
    console.error(`TASTEGEO SSO start failed: ${error instanceof Error ? error.message : 'unknown'}`);
    return fail('sso-unavailable');
  }
}
