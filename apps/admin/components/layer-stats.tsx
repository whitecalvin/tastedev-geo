'use client';

import { useCallback, useEffect, useState } from 'react';
import { parseLayerStats, sortLayers, type LayerSort, type LayerStatsReport } from '@/lib/tastegeo/layer-stats';
import { EmptyState, Section } from '@/components/ui/section';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { inputClass } from '@/lib/ui';
import { currentTag, useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';
import { useTabState } from '@/lib/tab-state';

const SHOWN = 50;
const SORTS: Array<{ key: LayerSort; label: string }> = [
  { key: 'requests', label: k('요청 많은 순') },
  { key: 'avg', label: k('평균 응답 느린 순') },
  { key: 'max', label: k('최대 응답 느린 순') },
  { key: 'errors', label: k('오류 많은 순') },
  { key: 'cache', label: k('캐시 적중률 낮은 순') },
];

const millis = (value: number) => (value >= 1000 ? `${(value / 1000).toFixed(1)}s` : `${value.toFixed(value < 10 ? 1 : 0)}ms`);
const percent = (value: number) => `${(value * 100).toFixed(value > 0 && value < 0.1 ? 1 : 0)}%`;

/**
 * 레이어별 통계와 느린 요청 — 모니터링 화면 아래(components/monitor.tsx). TASTEGEO 의 /admin/stats 를 읽는다
 * (lib/tastegeo/layer-stats.ts). 값은 서버가 켜진 뒤의 누적, 느린 요청은 최근 1시간에서 가장 느린 것들이다.
 */
export function LayerStatsPanel({ interval, running, serverId }: { interval: number; running: boolean; serverId?: string }) {
  const t = useT();
  const [report, setReport] = useState<LayerStatsReport | null>(null);
  const [unsupported, setUnsupported] = useState(false);
  // 정렬과 거르기 글은 탭에 남는다.
  const [sort, setSort] = useTabState<LayerSort>('layerStats.sort', 'requests');
  const [filter, setFilter] = useTabState('layerStats.filter', '');

  const load = useCallback(async () => {
    const response = await fetch('/api/tastegeo/stats', { cache: 'no-store' }).catch(() => null);
    if (!response) return;
    if (response.status === 404) { setUnsupported(true); return; }
    if (!response.ok) return;
    const parsed = parseLayerStats(await response.json().catch(() => null));
    if (parsed) { setUnsupported(false); setReport(parsed); }
  }, []);

  useEffect(() => { queueMicrotask(() => { setReport(null); void load(); }); }, [load, serverId]);
  useEffect(() => {
    if (!running || unsupported) return;
    // 표는 그래프보다 느리게 — 10초보다 자주 읽지 않는다.
    const timer = window.setInterval(() => { if (document.visibilityState === 'visible') void load(); }, Math.max(interval, 10) * 1000);
    return () => window.clearInterval(timer);
  }, [interval, running, load, unsupported]);

  if (unsupported) return <p className="text-sm text-muted">{t('레이어별 통계는 TASTEGEO 서버에서만 볼 수 있습니다.')}</p>;

  const needle = filter.trim().toLowerCase();
  const rows = report ? sortLayers(report.layers.filter((row) => row.name.toLowerCase().includes(needle)), sort) : [];
  const number = (value: number) => value.toLocaleString(currentTag());

  return (
    <>
      <Section title={t('레이어별')} aside={report ? t('서버가 켜진 뒤 · {0}개', number(rows.length)) : undefined}>
        <div className="mb-3 flex flex-wrap gap-2">
          <input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder={t('레이어 이름으로 거르기')} aria-label={t('레이어 거르기')} className={`${inputClass} w-full max-w-xs`} />
          <select value={sort} onChange={(event) => setSort(event.target.value as LayerSort)} aria-label={t('정렬')} className={inputClass}>
            {SORTS.map((one) => <option key={one.key} value={one.key}>{t(one.label)}</option>)}
          </select>
        </div>
        {report === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : rows.length === 0 ? <EmptyState>{needle ? t('맞는 레이어가 없습니다.') : t('아직 레이어를 부른 요청이 없습니다.')}</EmptyState> : (
          <TableWrap label={t('레이어별 통계')}>
            <thead><tr><Th>{t('레이어')}</Th><Th className="text-right">{t('요청')}</Th><Th className="text-right">{t('오류')}</Th><Th className="text-right">{t('평균')}</Th><Th className="text-right">{t('최대')}</Th><Th className="text-right">{t('캐시 적중')}</Th><Th className="text-right">{t('빠진 지도')}</Th></tr></thead>
            <tbody>
              {rows.slice(0, SHOWN).map((row) => (
                <tr key={row.name}>
                  <Td label={t('레이어')} className="font-mono text-xs">{row.name}</Td>
                  <Td label={t('요청')} className="text-right tabular-nums">{number(row.requests)}</Td>
                  <Td label={t('오류')} className={`text-right tabular-nums ${row.serverErrors ? 'text-danger' : ''}`}>{row.clientErrors + row.serverErrors ? `${number(row.clientErrors + row.serverErrors)}${row.serverErrors ? ` (5xx ${number(row.serverErrors)})` : ''}` : '—'}</Td>
                  <Td label={t('평균')} className="text-right tabular-nums">{row.avgMs === null ? '—' : millis(row.avgMs)}</Td>
                  <Td label={t('최대')} className="text-right tabular-nums">{row.requests ? millis(row.maxMs) : '—'}</Td>
                  <Td label={t('캐시 적중')} className="text-right tabular-nums">{row.cacheHitRate === null ? '—' : `${percent(row.cacheHitRate)} · ${number(row.cacheHits + row.cacheMisses)}`}</Td>
                  <Td label={t('빠진 지도')} className={`text-right tabular-nums ${row.incompleteMaps ? 'text-warning' : ''}`}>{row.incompleteMaps ? number(row.incompleteMaps) : '—'}</Td>
                </tr>
              ))}
            </tbody>
          </TableWrap>
        )}
        {rows.some((row) => row.incompleteMaps) ? <p className="mt-2 text-xs text-warning">{t('「빠진 지도」는 도형이 너무 많아 일부를 빼고 그린 지도 수입니다. 작은 축척에서 스타일이 레이어를 그리지 않게 하거나 자료를 단순화하세요.')}</p> : null}
        {rows.length > SHOWN ? <p className="mt-2 text-xs text-muted">{t('위 {0}개만 보입니다. 이름으로 걸러 보세요.', SHOWN)}</p> : null}
      </Section>

      <Section title={t('느린 요청')} aside={t('최근 1시간에서 가장 느린 것부터')}>
        {report === null ? null : report.slow.length === 0 ? <EmptyState>{t('느린 요청이 없습니다.')}</EmptyState> : (
          <TableWrap label={t('느린 요청')}>
            <thead><tr><Th>{t('시각')}</Th><Th>{t('요청')}</Th><Th>{t('레이어')}</Th><Th className="text-right">{t('상태')}</Th><Th className="text-right">{t('시간')}</Th></tr></thead>
            <tbody>
              {report.slow.map((row) => (
                <tr key={`${row.requestId}-${row.at}`}>
                  <Td label={t('시각')} className="whitespace-nowrap tabular-nums text-xs">{new Date(row.at).toLocaleTimeString(currentTag())}</Td>
                  <Td label={t('요청')} className="text-xs"><span className="font-semibold">{row.service}</span> {row.operation}<span className="block font-mono text-[10.5px] text-muted">{row.requestId}</span></Td>
                  <Td label={t('레이어')} className="font-mono text-xs">{row.layers.join(', ') || '—'}</Td>
                  <Td label={t('상태')} className={`text-right tabular-nums ${row.status >= 500 ? 'text-danger' : row.status >= 400 ? 'text-warning' : ''}`}>{row.status}</Td>
                  <Td label={t('시간')} className="text-right tabular-nums">{millis(row.ms)}</Td>
                </tr>
              ))}
            </tbody>
          </TableWrap>
        )}
      </Section>
    </>
  );
}
