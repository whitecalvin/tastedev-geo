import { requireApiUser } from '@/lib/tastegeo/auth';
import { listSnapshots, snapshotsDir } from '@/lib/catalog-bundle/snapshot-store';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 가져오기 기록 — 새것부터, ?server=<연결 id> 면 그 연결에 가져온 것만. 묶음 본문은 빼고 요약만.
export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const server = new URL(request.url).searchParams.get('server');
  return Response.json({ enabled: snapshotsDir() !== null, snapshots: await listSnapshots(server && server.length <= 80 ? server : null) }, { headers: { 'cache-control': 'no-store' } });
}
