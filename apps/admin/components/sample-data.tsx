'use client';

import { useCallback, useEffect, useState } from 'react';
import { LoaderCircle, PackagePlus } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { refreshServerTree } from '@/components/servers/server-explorer';
import { useT } from '@/lib/i18n/client';

// GeoServer 샘플 데이터 — 설치본에 든 GeoServer 의 샘플(topp · sf · tiger · nurc · ne 워크스페이스, 레이어 · 스타일 · 그룹)을
// 쓰는 중인 서버에도 등록한다(app/api/tastegeo/samples → 서버 /admin/samples). 이미 있는 워크스페이스는 건드리지 않는다.

type Listing = { available: boolean; workspaces: string[]; installed: string[]; layers?: number; layerGroups?: number; styles?: number };

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 200) || `HTTP ${response.status}`; }
}

export function SampleData() {
  const t = useT();
  const servers = useServers();
  const server = activeServer(servers);
  const tastegeo = server?.kind !== 'geoserver';
  const [listing, setListing] = useState<Listing | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setError(null);
    try {
      const response = await fetch('/api/tastegeo/samples', { cache: 'no-store' });
      if (response.status === 404) { setListing({ available: false, workspaces: [], installed: [] }); return; }
      if (!response.ok) { setError(await errorOf(response)); return; }
      setListing(await response.json() as Listing);
    } catch (failure) { setError(failure instanceof Error ? failure.message : String(failure)); }
  }, []);
  useEffect(() => {
    if (!tastegeo) return;
    let alive = true;
    void (async () => { if (alive) await load(); })();
    return () => { alive = false; };
  }, [load, tastegeo, servers.activeId]);

  if (!tastegeo) return null;
  const missing = listing ? listing.workspaces.filter((one) => !listing.installed.includes(one)) : [];
  const install = async () => {
    setBusy(true); setError(null); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/samples', { method: 'POST' });
      if (!response.ok) { setError(await errorOf(response)); return; }
      const result = await response.json() as { added: string[] };
      setNotice(result.added.length ? t('샘플 워크스페이스 {0} 을(를) 넣었습니다.', result.added.join(', ')) : t('넣을 샘플이 없습니다 — 모두 이미 있습니다.'));
      if (server) refreshServerTree(server.id);
      await load();
    } finally { setBusy(false); }
  };

  return (
    <Section
      id="sample-data"
      title={t('GeoServer 샘플 데이터')}
      description={t('GeoServer 와 같은 샘플 워크스페이스 topp · sf · tiger · nurc · ne(레이어 · 스타일 · 레이어 그룹)를 이 서버에 넣습니다. 파일은 설치본의 샘플 폴더(읽기 전용)에 그대로 두고 카탈로그에만 등록하며, 이미 있는 워크스페이스는 건드리지 않습니다.')}
    >
      <div className="flex flex-col gap-3">
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
        {notice ? <Notice tone="ok" onClose={() => setNotice(null)}>{notice}</Notice> : null}
        {listing === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : !listing.available ? (
          <Notice tone="warning">{t('이 서버에는 샘플 폴더가 없습니다(TASTEGEO_SAMPLE_DATA_DIR). 새 판 설치본으로 올리면 생깁니다.')}</Notice>
        ) : (
          <>
            <p className="text-sm text-[var(--ink-soft)]">
              {t('샘플: 워크스페이스 {0}개 · 레이어 {1}개 · 레이어 그룹 {2}개 · 스타일 {3}개', listing.workspaces.length, listing.layers ?? 0, listing.layerGroups ?? 0, listing.styles ?? 0)}
              <span className="block text-xs text-muted">{listing.installed.length ? t('이미 있는 워크스페이스: {0}', listing.installed.join(', ')) : t('아직 넣지 않았습니다.')}</span>
            </p>
            <div>
              <button type="button" onClick={() => void install()} disabled={busy || missing.length === 0} className={primaryButtonClass}>
                {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <PackagePlus size={14} aria-hidden="true" />}
                {missing.length ? t('샘플 넣기({0})', missing.join(', ')) : t('샘플이 모두 들어 있습니다')}
              </button>
            </div>
          </>
        )}
      </div>
    </Section>
  );
}
