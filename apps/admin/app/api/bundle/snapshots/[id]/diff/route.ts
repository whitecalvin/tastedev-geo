import { requireApiUser } from '@/lib/tastegeo/auth';
import { connectionById } from '@/lib/servers/compare-server';
import { TasteGeoClientError } from '@/lib/tastegeo/client';
import { readerFor, targetFor } from '@/lib/catalog-bundle/connection-rest';
import { snapshotChanges } from '@/lib/catalog-bundle/snapshot';
import { readSnapshot } from '@/lib/catalog-bundle/snapshot-store';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 스냅샷 뒤로 달라진 것 — 가져오기 전 상태와 지금 대상의 같은 항목을 맞대고, 만든 것이 아직 있는지 본다(읽기만).
export async function GET(request: Request, context: { params: Promise<{ id: string }> }) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const record = await readSnapshot((await context.params).id);
  if (!record) return Response.json({ status: 404, code: 'NO_SNAPSHOT', message: t('스냅샷을 찾지 못했습니다.'), details: [] }, { status: 404 });
  const connection = connectionById(record.server.id);
  if (!connection) return Response.json({ status: 404, code: 'NO_SERVER', message: t('연결을 찾지 못했습니다.'), details: [] }, { status: 404 });
  try {
    return Response.json(await snapshotChanges(record, readerFor(connection), targetFor(connection)), { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    const message = error instanceof TasteGeoClientError ? error.body.message : error instanceof Error ? error.message : String(error);
    return Response.json({ status: 502, code: 'DIFF_FAILED', message, details: [] }, { status: 502 });
  }
}
