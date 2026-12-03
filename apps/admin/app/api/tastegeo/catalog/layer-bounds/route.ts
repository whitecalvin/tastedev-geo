import { audited, requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoRequest, TasteGeoClientError } from '@/lib/tastegeo/client';
import { validateResourceName } from '@/lib/tastegeo/schemas';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const KINDS = [
  { path: 'featuretypes', stores: 'datastores', key: 'featureType' },
  { path: 'coverages', stores: 'coveragestores', key: 'coverage' },
] as const;

// 레이어 범위 다시 계산 — 원본(피처 타입 · 커버리지)의 저장소를 찾아 ?recalculate 로 고친다. GeoServer 도 같은 매개변수를 쓴다.
async function postHandler(request: Request) {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  try {
    const body = await request.json().catch(() => null) as { workspace?: unknown; name?: unknown } | null;
    const workspace = validateResourceName(String(body?.workspace ?? ''));
    const name = validateResourceName(String(body?.name ?? ''));
    const base = `/rest/workspaces/${encodeURIComponent(workspace)}`;
    for (const kind of KINDS) {
      const found = await tasteGeoRequest(`${base}/${kind.path}/${encodeURIComponent(name)}.json`, { headers: { accept: 'application/json' } })
        .catch((error: unknown) => { if (error instanceof TasteGeoClientError && error.body.status === 404) return null; throw error; });
      if (!found) continue;
      const document = await found.json() as Record<string, { store?: { name?: string } } | undefined>;
      const store = document[kind.key]?.store?.name?.split(':').pop();
      if (!store) continue;
      await tasteGeoRequest(
        `${base}/${kind.stores}/${encodeURIComponent(store)}/${kind.path}/${encodeURIComponent(name)}.json`,
        { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ [kind.key]: { name } }) },
        new URLSearchParams({ recalculate: 'nativebbox,latlonbbox' }),
      );
      return Response.json({ ok: true });
    }
    return Response.json({ status: 404, code: 'NOT_FOUND', message: t('원본(피처 타입 · 커버리지)을 찾지 못했습니다.'), details: [] }, { status: 404 });
  } catch (error) { return apiErrorResponse(error); }
}

export const POST = audited(postHandler);
