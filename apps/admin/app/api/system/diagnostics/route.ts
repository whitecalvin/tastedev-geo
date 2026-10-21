import { requireApiUser } from '@/lib/tastegeo/auth';
import { readRuntimeDiagnostics } from '@/lib/system/diagnostics-runner';
export const dynamic = 'force-dynamic';
export async function GET(request: Request) {
  const denied = await requireApiUser(request); if (denied) return denied;
  const result = await readRuntimeDiagnostics();
  return Response.json(result ?? { code: 'LOCAL_CONNECTION_REQUIRED' }, { status: result ? 200 : 409, headers: { 'cache-control': 'no-store' } });
}
