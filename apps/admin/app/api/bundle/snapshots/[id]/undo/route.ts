import { audited, requireApiUser } from '@/lib/tastegeo/auth';
import { connectionById } from '@/lib/servers/compare-server';
import { TasteGeoClientError } from '@/lib/tastegeo/client';
import { targetFor } from '@/lib/catalog-bundle/connection-rest';
import { undoImport } from '@/lib/catalog-bundle/snapshot';
import { markUndone, readSnapshot } from '@/lib/catalog-bundle/snapshot-store';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 가져오기 되돌리기 — 그 가져오기가 만든 것을 지우고, 바꾼 것을 가져오기 전 상태로 덮어쓴다. 한 번만.
export const POST = audited(async (request: Request, context: { params: Promise<{ id: string }> }) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const { id } = await context.params;
  const record = await readSnapshot(id);
  if (!record) return Response.json({ status: 404, code: 'NO_SNAPSHOT', message: t('스냅샷을 찾지 못했습니다.'), details: [] }, { status: 404 });
  if (record.undoneAt) return Response.json({ status: 409, code: 'ALREADY_UNDONE', message: t('이미 되돌린 가져오기입니다.'), details: [] }, { status: 409 });
  const connection = connectionById(record.server.id);
  if (!connection) return Response.json({ status: 404, code: 'NO_SERVER', message: t('연결을 찾지 못했습니다.'), details: [] }, { status: 404 });
  try {
    const results = await undoImport(record, targetFor(connection));
    const undoneAt = new Date().toISOString();
    await markUndone(id, undoneAt);
    return Response.json({ results, undoneAt }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    const message = error instanceof TasteGeoClientError ? error.body.message : error instanceof Error ? error.message : String(error);
    return Response.json({ status: 502, code: 'UNDO_FAILED', message, details: [] }, { status: 502 });
  }
});
