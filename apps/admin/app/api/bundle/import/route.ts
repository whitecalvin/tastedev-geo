import { CATALOG_NAME } from '@/lib/tastegeo/names';
import { audited, requireApiUser } from '@/lib/tastegeo/auth';
import { connectionById } from '@/lib/servers/compare-server';
import { TasteGeoClientError } from '@/lib/tastegeo/client';
import { getAdminSession } from '@/lib/auth/session';
import { readerFor, targetFor } from '@/lib/catalog-bundle/connection-rest';
import { captureBefore, createdItems, type SnapshotRecord } from '@/lib/catalog-bundle/snapshot';
import { newSnapshotId, saveSnapshot } from '@/lib/catalog-bundle/snapshot-store';
import { bundleRootLabel } from '@/lib/catalog-bundle/tree-root';
import { applyImport, planImport, type ImportOptions, type StoreSettings } from '@/lib/catalog-bundle/import';
import { bundleWorkspaces, parseBundle, retargetWorkspace } from '@/lib/catalog-bundle/model';
import { translatorFor } from '@/lib/i18n/server';

export const dynamic = 'force-dynamic';

const SETTING_KEYS = ['secretReference', 'url', 'host', 'port', 'database', 'schema', 'user', 'password'] as const;

function optionsOf(value: unknown): ImportOptions {
  const options = value as { conflict?: unknown; stores?: unknown } | null;
  const stores: Record<string, StoreSettings> = {};
  if (options?.stores && typeof options.stores === 'object') {
    for (const [key, settings] of Object.entries(options.stores as Record<string, unknown>).slice(0, 1_000)) {
      if (!settings || typeof settings !== 'object') continue;
      const clean: StoreSettings = {};
      for (const name of SETTING_KEYS) {
        const one = (settings as Record<string, unknown>)[name];
        if (typeof one === 'string' && one.length <= 2_000) clean[name] = one;
      }
      stores[key] = clean;
    }
  }
  return { conflict: options?.conflict === 'overwrite' ? 'overwrite' : 'skip', stores };
}

// 설정 가져오기 — 중립 묶음을 고른 연결(GeoServer · TASTEGEO)에 쓴다. ?dryRun=true 는 미리 보기(대상에 있는지 읽기만).
// 본문 {server, bundle, options:{conflict, stores}, targetWorkspace?} — targetWorkspace 는 워크스페이스 하나짜리 묶음을
// 다른 워크스페이스로 붙여넣을 때. 저장소 비밀번호는 감사 기록에서 가려진다(lib/auth/audit.ts).
// 적용하면 스냅샷(lib/catalog-bundle/snapshot.ts)을 남기고 그 id 를 돌려준다 — /api/bundle/snapshots 로 되돌린다.
export const POST = audited(async (request: Request) => {
  const t = translatorFor(request);
  const denied = await requireApiUser(request); if (denied) return denied;
  const dryRun = new URL(request.url).searchParams.get('dryRun') === 'true';
  const body = await request.json().catch(() => null) as { server?: unknown; bundle?: unknown; options?: unknown; targetWorkspace?: unknown } | null;
  const connection = connectionById(typeof body?.server === 'string' ? body.server : null);
  if (!connection) return Response.json({ status: 404, code: 'NO_SERVER', message: t('연결을 찾지 못했습니다.'), details: [] }, { status: 404 });
  let bundle = parseBundle(body?.bundle);
  if (!bundle) return Response.json({ status: 400, code: 'INVALID_BUNDLE', message: t('설정 묶음 파일이 아닙니다.'), details: [] }, { status: 400 });
  if (typeof body?.targetWorkspace === 'string' && body.targetWorkspace) {
    const workspaces = bundleWorkspaces(bundle);
    if (!CATALOG_NAME.test(body.targetWorkspace) || workspaces.length !== 1) {
      return Response.json({ status: 400, code: 'INVALID_TARGET', message: t('워크스페이스 하나짜리 묶음만 다른 워크스페이스로 붙여넣습니다.'), details: [] }, { status: 400 });
    }
    bundle = retargetWorkspace(bundle, workspaces[0], body.targetWorkspace);
  }
  const target = connection.kind === 'geoserver' ? 'geoserver' as const : 'tastegeo' as const;
  const options = optionsOf(body?.options);
  const rest = targetFor(connection);
  try {
    const plan = await planImport(bundle, target, options, rest);
    if (dryRun) return Response.json({ target, bundle: { source: bundle.source, root: bundle.root, workspaces: bundleWorkspaces(bundle) }, plan }, { headers: { 'cache-control': 'no-store' } });
    // 적용 직전 스냅샷 — 바꿀 것의 지금 상태를 읽어 두고, 적용 뒤 만든 것과 함께 남긴다(되돌리기 · 기록).
    const before = await captureBefore(bundle, plan, readerFor(connection), { name: connection.name, kind: target });
    const results = await applyImport(bundle, target, options, plan, rest);
    const record: SnapshotRecord = {
      id: newSnapshotId(), createdAt: new Date().toISOString(), user: (await getAdminSession())?.username ?? null,
      server: { id: connection.id, name: connection.name, kind: target },
      label: `${bundle.source.name} › ${bundleRootLabel(bundle.root)}`,
      created: createdItems(bundle, results, target), before,
      summary: { ok: results.filter((one) => one.ok).length, failed: results.filter((one) => !one.ok).length },
      undoneAt: null,
    };
    const saved = results.some((one) => one.ok) ? await saveSnapshot(record).catch(() => false) : false;
    return Response.json({ target, plan, results, snapshotId: saved ? record.id : null }, { headers: { 'cache-control': 'no-store' } });
  } catch (error) {
    const message = error instanceof TasteGeoClientError ? error.body.message : error instanceof Error ? error.message : String(error);
    return Response.json({ status: 502, code: 'IMPORT_FAILED', message, details: [] }, { status: 502 });
  }
});
