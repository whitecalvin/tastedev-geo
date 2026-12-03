'use client';

import { useEffect, useState } from 'react';
import { LoaderCircle, Search } from 'lucide-react';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Td, Th } from '@/components/ui/table';
import { buttonClass, inputClass, primaryButtonClass } from '@/lib/ui';
import { useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { CSW_PAGE, type CswPage } from '@/lib/tastegeo/csw';

// CSW — 고른 서버의 카탈로그 서비스 주소와 레코드(레이어 · 레이어 그룹)를 보이고 검색한다(app/api/tastegeo/csw).

type Loaded = CswPage & { address: string | null };

export function CswPanel() {
  const t = useT();
  const servers = useServers();
  const [asked, setAsked] = useTabState('csw.query', { search: '', start: 1 });
  const [search, setSearch] = useState(asked.search);
  const [answer, setAnswer] = useState<{ key: string; value: Loaded | null } | null>(null);
  const key = `${servers.activeId} ${asked.start} ${asked.search}`;

  useEffect(() => {
    let alive = true;
    void (async () => {
      const query = new URLSearchParams({ q: asked.search, start: String(asked.start) });
      const response = await fetch(`/api/tastegeo/csw?${query}`, { cache: 'no-store' }).catch(() => null);
      const value = response?.ok ? await response.json() as Loaded : null;
      if (alive) setAnswer({ key, value });
    })();
    return () => { alive = false; };
  }, [key, asked]);

  const busy = answer?.key !== key;
  const loaded = answer?.value ?? null;
  const last = loaded ? asked.start + loaded.records.length - 1 : 0;

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('서비스')} title="CSW" description={t('레이어와 레이어 그룹을 메타데이터 레코드로 제공하는 카탈로그 서비스(CSW 2.0.2)입니다. 사용자가 읽을 수 있는 레이어만 검색됩니다.')} />
      {answer && !busy && !loaded ? <Notice tone="warning">{t('이 서버에서 CSW를 사용할 수 없습니다. 서버 버전과 권한을 확인하세요.')}</Notice> : null}
      {!answer ? <p className="flex items-center gap-2 text-sm text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('불러오는 중…')}</p> : null}
      {loaded ? (
        <>
          {loaded.address ? (
            <Section title={t('서비스 주소')} description={t('QGIS의 MetaSearch 같은 카탈로그 클라이언트에 이 주소를 등록합니다. 레코드는 Dublin Core와 ISO 19139로 제공합니다. 워크스페이스 하나만 제공하려면 /csw 앞에 워크스페이스 이름을 넣습니다(예: /topp/csw).')}>
              <p className="break-all font-mono text-xs">{loaded.address}</p>
            </Section>
          ) : null}
          <Section title={t('레코드')} aside={t('{0}개', loaded.matched)}>
            <form className="mb-3 flex flex-wrap gap-2" role="search" onSubmit={(event) => { event.preventDefault(); setAsked({ search: search.trim(), start: 1 }); }}>
              <input type="search" value={search} maxLength={200} onChange={(event) => setSearch(event.target.value)} className={`${inputClass} min-w-0 flex-1`}
                aria-label={t('레코드 검색')} placeholder={t('이름 · 제목 · 요약 · 키워드')} />
              <button type="submit" className={primaryButtonClass}>
                {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Search size={14} aria-hidden="true" />}{t('검색')}
              </button>
            </form>
            {loaded.records.length === 0 ? <p className="text-sm text-muted">{t('검색된 레코드가 없습니다.')}</p> : (
              <TableWrap label={t('CSW 레코드')}>
                <thead><tr><Th>{t('이름')}</Th><Th>{t('제목')}</Th><Th>{t('키워드')}</Th><Th>{t('범위(서 · 남 · 동 · 북)')}</Th><Th>{t('변경일')}</Th><Th>{t('서비스')}</Th></tr></thead>
                <tbody>
                  {loaded.records.map((record) => (
                    <tr key={record.id}>
                      <Td label={t('이름')} className="font-mono text-xs">{record.id}</Td>
                      <Td label={t('제목')}>{record.title}{record.abstract ? <span className="block max-w-[28rem] truncate text-xs text-muted" title={record.abstract}>{record.abstract}</span> : null}</Td>
                      <Td label={t('키워드')} className="text-xs">{record.subjects.join(', ') || '—'}</Td>
                      <Td label={t('범위(서 · 남 · 동 · 북)')} className="font-mono text-xs">{record.bounds?.map((one) => one.toFixed(3)).join(', ') ?? '—'}</Td>
                      <Td label={t('변경일')} className="whitespace-nowrap font-mono text-xs">{record.modified?.slice(0, 10) ?? '—'}</Td>
                      <Td label={t('서비스')} className="text-xs">
                        <span className="flex flex-wrap gap-x-2">
                          {record.references.filter((one) => /^https?:\/\//i.test(one.url)).map((one) => (
                            <a key={`${one.scheme} ${one.url}`} href={one.url} target="_blank" rel="noreferrer" className="text-accent">{one.scheme || one.url}</a>
                          ))}
                        </span>
                      </Td>
                    </tr>
                  ))}
                </tbody>
              </TableWrap>
            )}
            {loaded.matched > CSW_PAGE ? (
              <div className="mt-3 flex items-center justify-end gap-2 text-sm">
                <span className="text-muted">{asked.start}–{last} / {loaded.matched}</span>
                <button type="button" disabled={busy || asked.start <= 1} onClick={() => setAsked({ ...asked, start: Math.max(1, asked.start - CSW_PAGE) })} className={`${buttonClass} !h-8`}>{t('이전')}</button>
                <button type="button" disabled={busy || last >= loaded.matched} onClick={() => setAsked({ ...asked, start: asked.start + CSW_PAGE })} className={`${buttonClass} !h-8`}>{t('다음')}</button>
              </div>
            ) : null}
          </Section>
        </>
      ) : null}
    </div>
  );
}
