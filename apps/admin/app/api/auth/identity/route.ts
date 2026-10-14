import { getAdminSession } from '@/lib/auth/session';
import { draftOwner } from '@/lib/auth/draft-owner';

export const dynamic = 'force-dynamic';

export async function GET() {
  const user = await getAdminSession();
  return Response.json(user ? { owner: draftOwner(user.userId, process.env.TASTEGEO_OIDC_ISSUER) } : { code: 'UNAUTHENTICATED' },
    { status: user ? 200 : 401, headers: { 'cache-control': 'no-store' } });
}
