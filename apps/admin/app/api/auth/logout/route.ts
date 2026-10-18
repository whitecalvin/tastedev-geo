import { NextRequest } from 'next/server';
import { localAuthRedirect } from '@/lib/auth/redirect';
import { hasSameOrigin } from '@/lib/auth/request';
import { ADMIN_SESSION_COOKIE, adminSessionCookieOptions } from '@/lib/auth/session';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';

export async function POST(request: NextRequest) {
  const t = translatorFor(request);
  if (!hasSameOrigin(request)) {
    return Response.json({ status: 403, code: 'INVALID_ORIGIN', message: t('허용되지 않은 요청입니다.'), details: [] }, { status: 403 });
  }
  const response = localAuthRedirect('/login');
  response.cookies.set(ADMIN_SESSION_COOKIE, '', adminSessionCookieOptions(0));
  response.cookies.delete({ name: 'tastegeo_oidc', path: '/api/auth/oidc' });
  response.headers.set('cache-control', 'no-store');
  return response;
}
