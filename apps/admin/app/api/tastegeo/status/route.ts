import { getDashboardSnapshot } from '@/lib/tastegeo/dashboard';
import { requireApiUser } from '@/lib/tastegeo/auth';

export const dynamic = 'force-dynamic';

export async function GET() {
  const denied = await requireApiUser();
  if (denied) return denied;
  // 연결을 고르기 전이면 서버에 묻지 않고 state: 'none'.
  return Response.json(await getDashboardSnapshot() ?? { state: 'none' }, { headers: { 'cache-control': 'no-store' } });
}
