import { getDashboardSnapshot } from '@/lib/tastegeo/dashboard';
import { requireApiUser } from '@/lib/tastegeo/auth';

export const dynamic = 'force-dynamic';

export async function GET() {
  const denied = await requireApiUser();
  if (denied) return denied;
  return Response.json(await getDashboardSnapshot(), { headers: { 'cache-control': 'no-store' } });
}
