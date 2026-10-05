import { requireApiUser } from '@/lib/tastegeo/auth';
import { readSnapshot } from '@/lib/catalog-bundle/snapshot-store';
import { translatorFor } from '@/lib/i18n/server';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 스냅샷 하나 — 가져오기 전 상태(before 묶음)와 만든 것 목록. 내려받아 설정 가져오기에 다시 쓸 수 있다.
export async function GET(request: Request, context: { params: Promise<{ id: string }> }) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const record = await readSnapshot((await context.params).id);
  if (!record) return Response.json({ status: 404, code: 'NO_SNAPSHOT', message: t('스냅샷을 찾지 못했습니다.'), details: [] }, { status: 404 });
  return Response.json(record, { headers: { 'cache-control': 'no-store' } });
}
