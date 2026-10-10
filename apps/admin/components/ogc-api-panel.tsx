'use client';

import { useEffect, useState } from 'react';
import { ExternalLink, LoaderCircle, Play } from 'lucide-react';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass } from '@/lib/ui';
import { useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { linkOf, ogcUrl, parseCollections, parseStyles, tileTemplate, type OgcCollection } from '@/lib/tastegeo/ogc-api';
import { JsonViewer } from './json-viewer';

// OGC API — 고른 서버의 OGC API – Features · Tiles · Styles 주소와 컬렉션을 보이고, 컬렉션마다 피처를 시험으로 받아 본다.
// 서버가 OGC API 를 제공하지 않으면(GeoServer 에 모듈이 없음 등) 알림만 보인다.

type Loaded = { features: string | null; tiles: string | null; styles: string | null; collections: OgcCollection[]; styleNames: string[] };

async function read(path: string, query?: Record<string, string>): Promise<unknown> {
  const response = await fetch(ogcUrl(path, query), { cache: 'no-store' });
  if (!response.ok) throw new Error(String(response.status));
  return response.json();
}

export function OgcApiPanel() {
  const t = useT();
  const servers = useServers();
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [failed, setFailed] = useState(false);
  // 마지막으로 받아 본 피처는 탭에 남는다.
  const [sample, setSample] = useTabState<{ id: string; value: unknown } | null>('ogcApi.sample', null);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    void (async () => {
      const settled = await Promise.allSettled([read('/features/v1'), read('/tiles/v1'), read('/styles/v1'), read('/features/v1/collections'), read('/styles/v1/styles')]);
      if (!alive) return;
      const value = (index: number) => (settled[index].status === 'fulfilled' ? (settled[index] as PromiseFulfilledResult<unknown>).value : null);
      if (!value(0)) { setFailed(true); setLoaded(null); return; }
      setFailed(false);
      setLoaded({ features: linkOf(value(0), 'self'), tiles: linkOf(value(1), 'self'), styles: linkOf(value(2), 'self'), collections: parseCollections(value(3)), styleNames: parseStyles(value(4)) });
    })();
    return () => { alive = false; };
  }, [servers.activeId]);

  const tryItems = async (id: string) => {
    setBusy(id); setSample(null);
    try { setSample({ id, value: await read(`/features/v1/collections/${id}/items`, { limit: '5' }) }); }
    catch (error) { setSample({ id, value: { error: error instanceof Error ? error.message : String(error) } }); }
    finally { setBusy(null); }
  };

  const apis = loaded ? [
    { name: 'OGC API – Features', href: loaded.features },
    { name: 'OGC API – Tiles', href: loaded.tiles },
    { name: 'OGC API – Styles', href: loaded.styles },
  ] : [];

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('서비스')} title="OGC API" description={t('OGC API – Features · Tiles · Styles 의 주소와 컬렉션입니다. 권한은 WFS · WMTS · WMS 와 같게 걸립니다.')} />
      {failed ? <Notice tone="warning">{t('이 서버는 OGC API 를 제공하지 않습니다(TASTEGEO 서버가 아니거나 권한이 없음).')}</Notice> : null}
      {!loaded && !failed ? <p className="flex items-center gap-2 text-sm text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('불러오는 중…')}</p> : null}
      {loaded ? (
        <>
          <Section title={t('API 주소')}>
            <dl className="grid grid-cols-[12rem_minmax(0,1fr)] gap-x-3 gap-y-2 text-sm">
              {apis.map((api) => (
                <div key={api.name} className="contents">
                  <dt className="text-muted">{api.name}</dt>
                  <dd className="break-all font-mono text-xs">{api.href ? <a href={api.href} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 text-accent">{api.href}<ExternalLink size={12} aria-hidden="true" /></a> : '—'}</dd>
                </div>
              ))}
            </dl>
          </Section>
          <Section title={t('컬렉션')} aside={t('{0}개', loaded.collections.length)}>
            {loaded.collections.length === 0 ? <p className="text-sm text-muted">{t('볼 수 있는 컬렉션이 없습니다.')}</p> : (
              <TableWrap label={t('OGC API 컬렉션')}>
                <thead><tr><Th>{t('이름')}</Th><Th>{t('제목')}</Th><Th>{t('벡터 타일 주소')}</Th><Th>{t('피처')}</Th></tr></thead>
                <tbody>
                  {loaded.collections.map((collection) => (
                    <tr key={collection.id}>
                      <Td label={t('이름')} className="font-mono text-xs">{collection.id}</Td>
                      <Td label={t('제목')}>{collection.title}</Td>
                      <Td label={t('벡터 타일 주소')} className="max-w-[22rem] truncate font-mono text-xs">{loaded.tiles ? tileTemplate(loaded.tiles, collection.id) : '—'}</Td>
                      <Td label={t('피처')}>
                        <button type="button" onClick={() => void tryItems(collection.id)} disabled={busy !== null} className={`${buttonClass} !h-8`} aria-label={t('{0} 피처 5개 받기', collection.id)}>
                          {busy === collection.id ? <LoaderCircle size={13} className="animate-spin" aria-hidden="true" /> : <Play size={13} aria-hidden="true" />}{t('5개 받기')}
                        </button>
                      </Td>
                    </tr>
                  ))}
                </tbody>
              </TableWrap>
            )}
          </Section>
          {sample ? <Section title={t('{0} 피처', sample.id)}><JsonViewer value={sample.value} className="h-72" /></Section> : null}
          <Section title={t('스타일')} aside={t('{0}개', loaded.styleNames.length)}>
            <p className="flex flex-wrap gap-x-3 gap-y-1 font-mono text-xs">
              {loaded.styleNames.map((name) => <a key={name} href={loaded.styles ? `${loaded.styles}/styles/${name}?f=sld10` : undefined} target="_blank" rel="noreferrer" className="text-accent">{name}</a>)}
            </p>
          </Section>
        </>
      ) : null}
    </div>
  );
}
