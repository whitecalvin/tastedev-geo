'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import { Pause, Play, RefreshCw } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import {
  hasRequestMetrics, MONITOR_SERVICES, niceMax, parsePrometheusSamples, pointBetween, pushPoint, snapshotOf, totalsOf,
  type MetricsSnapshot, type MonitorPoint, type MonitorService,
} from '@/lib/tastegeo/monitor';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Ledger, StatTile } from '@/components/ui/stat-tile';
import { Notice } from '@/components/ui/notice';
import { LayerStatsPanel } from '@/components/layer-stats';
import { buttonClass, inputClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

const COLORS: Record<MonitorService, string> = { wms: 'var(--color-accent)', wfs: 'var(--color-ok)', wmts: 'var(--color-warning)', wcs: 'var(--color-danger)' };
const INTERVALS = [2, 5, 10, 30] as const;

type Series = { label: string; color: string; values: Array<number | null> };

/** 선 그래프 하나 — 가로는 시간(왼쪽이 오래된 것), 세로는 0 ~ 보기 좋은 최댓값. 빈 값(null)은 선을 끊는다. */
function LineChart({ series, format, fixedMax }: { series: Series[]; format: (value: number) => string; fixedMax?: number }) {
  const t = useT();
  const width = 640; const height = 160; const left = 44; const bottom = 18; const top = 8;
  const count = Math.max(2, ...series.map((one) => one.values.length));
  const peak = fixedMax ?? niceMax(Math.max(0, ...series.flatMap((one) => one.values.filter((value): value is number => value !== null))));
  const x = (index: number) => left + ((width - left - 4) * index) / (count - 1);
  const y = (value: number) => top + (height - top - bottom) * (1 - Math.min(value, peak) / peak);
  const paths = series.map((one) => {
    let path = ''; let drawing = false;
    one.values.forEach((value, index) => {
      if (value === null) { drawing = false; return; }
      path += `${drawing ? 'L' : 'M'}${x(index).toFixed(1)},${y(value).toFixed(1)}`;
      drawing = true;
    });
    return path;
  });
  return (
    <div className="flex flex-col gap-2">
      <svg viewBox={`0 0 ${width} ${height}`} className="h-40 w-full" role="img" aria-label={series.map((one) => one.label).join(', ')} preserveAspectRatio="none">
        {[0, 0.5, 1].map((fraction) => (
          <g key={fraction}>
            <line x1={left} x2={width - 4} y1={y(peak * fraction)} y2={y(peak * fraction)} stroke="var(--color-line)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
            <text x={left - 6} y={y(peak * fraction) + 4} textAnchor="end" fontSize={10} fill="var(--color-muted)">{format(peak * fraction)}</text>
          </g>
        ))}
        {paths.map((path, index) => path ? <path key={series[index].label} d={path} fill="none" stroke={series[index].color} strokeWidth={1.75} vectorEffect="non-scaling-stroke" strokeLinejoin="round" /> : null)}
      </svg>
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted">
        {series.map((one) => {
          const last = [...one.values].reverse().find((value): value is number => value !== null);
          return <span key={t(one.label)} className="inline-flex items-center gap-1.5"><span className="inline-block h-0.5 w-3" style={{ background: one.color }} />{one.label} <span className="font-mono text-ink">{last === undefined ? '—' : format(last)}</span></span>;
        })}
      </div>
    </div>
  );
}

const perSecond = (value: number) => (value >= 100 ? value.toFixed(0) : value >= 10 ? value.toFixed(1) : value.toFixed(2));
const percent = (value: number) => `${(value * 100).toFixed(value > 0 && value < 0.1 ? 1 : 0)}%`;
const millis = (value: number) => (value >= 1000 ? `${(value / 1000).toFixed(1)}s` : `${value.toFixed(0)}ms`);

/**
 * 모니터링 — 고른 연결의 /metrics 를 정한 간격으로 읽어 서비스별 초당 요청 · 오류율 · 평균 응답 시간 · 타일 캐시 적중률을
 * 선 그래프로 보인다(lib/tastegeo/monitor.ts). 값은 이 화면이 열려 있는 동안만 쌓이고(최근 120점), 위 칸은 서버가 켜진 뒤의 누적이다.
 */
export function Monitor() {
  const t = useT();
  const servers = useServers();
  const server = activeServer(servers);
  const [points, setPoints] = useState<MonitorPoint[]>([]);
  const [latest, setLatest] = useState<MetricsSnapshot | null>(null);
  const [interval, setIntervalSeconds] = useTabState<(typeof INTERVALS)[number]>('monitor.interval', 5);
  const [running, setRunning] = useTabState('monitor.running', true);
  const [unsupported, setUnsupported] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const previous = useRef<MetricsSnapshot | null>(null);

  const sample = useCallback(async () => {
    try {
      const response = await fetch('/api/tastegeo/metrics', { cache: 'no-store' });
      if (!response.ok) {
        const body = await response.json().catch(() => null) as ApiErrorBody | null;
        if (response.status === 404) { setUnsupported(t('이 서버는 /metrics 지표를 주지 않습니다.')); return; }
        setError(body?.message ?? `HTTP ${response.status}`); return;
      }
      const samples = parsePrometheusSamples(await response.text());
      if (!hasRequestMetrics(samples)) { setUnsupported(t('이 서버의 /metrics 에 요청 지표가 없습니다.')); return; }
      setUnsupported(null); setError(null);
      const snapshot = snapshotOf(samples, Date.now());
      const before = previous.current;
      previous.current = snapshot;
      setLatest(snapshot);
      if (before) {
        const point = pointBetween(before, snapshot);
        if (point) setPoints((current) => pushPoint(current, point));
      }
    } catch { setError(t('관리 콘솔에 닿지 못했습니다.')); }
  }, [t]);

  // 연결이 바뀌면 처음부터 다시 쌓는다.
  useEffect(() => {
    previous.current = null;
    queueMicrotask(() => { setPoints([]); setLatest(null); void sample(); });
  }, [sample, server?.id]);

  useEffect(() => {
    if (!running || unsupported) return;
    const timer = window.setInterval(() => { if (document.visibilityState === 'visible') void sample(); }, interval * 1000);
    return () => window.clearInterval(timer);
  }, [interval, running, sample, unsupported]);

  const totals = latest ? totalsOf(latest) : null;
  const geoserver = server?.kind === 'geoserver';
  const minutes = Math.round((points.length * interval) / 60);

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('시스템')} title={t('모니터링')} description={t('{0}의 요청 · 오류 · 응답 시간 · 타일 캐시 — {1}초마다 /metrics 를 읽습니다.', server?.name ?? t('연결'), interval)}>
        <select value={interval} onChange={(event) => setIntervalSeconds(Number(event.target.value) as (typeof INTERVALS)[number])} aria-label={t('읽는 간격')} className={inputClass}>
          {INTERVALS.map((one) => <option key={one} value={one}>{one}{t('초마다')}</option>)}
        </select>
        <button type="button" onClick={() => setRunning((value) => !value)} aria-pressed={!running} className={buttonClass}>
          {running ? <Pause size={14} aria-hidden="true" /> : <Play size={14} aria-hidden="true" />}{running ? t('멈춤') : t('다시 읽기')}
        </button>
        <button type="button" onClick={() => { previous.current = null; setPoints([]); void sample(); }} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />{t('처음부터')}</button>
      </PageHeader>

      {unsupported ? (
        <Notice tone="warning" title={t('지표를 읽을 수 없습니다')}>
          {geoserver ? t('GeoServer 는 기본으로 Prometheus 지표(/metrics)를 주지 않습니다. 모니터링 확장을 쓰거나 TASTEGEO 연결에서 보세요.') : t('{0} 서버를 새 판으로 올리면 쓸 수 있습니다.', unsupported)}
        </Notice>
      ) : null}
      {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}

      {!unsupported ? (
        <>
          <Ledger className="grid-cols-2 xl:grid-cols-4">
            <StatTile label={t('요청(누적)')} value={totals ? totals.requests.toLocaleString(currentTag()) : '—'} secondary={t('서버가 켜진 뒤')} />
            <StatTile label={t('오류(누적)')} value={totals ? totals.errors.toLocaleString(currentTag()) : '—'} secondary={totals && totals.requests ? t('{0} · 4xx와 5xx', percent(totals.errors / totals.requests)) : t('4xx와 5xx')} />
            <StatTile label={t('평균 응답(누적)')} value={totals?.avgMs != null ? millis(totals.avgMs) : '—'} secondary={t('OGC 요청')} />
            <StatTile label={t('타일 캐시 적중(누적)')} value={totals?.cacheHitRate != null ? percent(totals.cacheHitRate) : '—'} secondary={t('WMTS 캐시')} />
          </Ledger>

          <p className="text-xs text-muted">{points.length < 2 ? t('두 번 이상 읽으면 그래프가 그려집니다.') : t('최근 {0} — 이 화면을 연 뒤의 값만 보입니다.', minutes > 0 ? t('{0}분', minutes) : t('{0}초', points.length * interval))}</p>

          <div className="grid gap-8 xl:grid-cols-2">
            <Section title={t('초당 요청')} aside={t('서비스별')}>
              <LineChart format={perSecond} series={MONITOR_SERVICES.map((service) => ({ label: service.toUpperCase(), color: COLORS[service], values: points.map((point) => point.rate[service]) }))} />
            </Section>
            <Section title={t('평균 응답 시간')} aside={t('서비스별, 요청이 없던 구간은 끊김')}>
              <LineChart format={millis} series={MONITOR_SERVICES.map((service) => ({ label: service.toUpperCase(), color: COLORS[service], values: points.map((point) => point.avgMs[service]) }))} />
            </Section>
            <Section title={t('오류율')} aside={t('그 사이 요청 가운데')}>
              <LineChart format={percent} fixedMax={1} series={[
                { label: t('모든 오류'), color: 'var(--color-warning)', values: points.map((point) => point.errorRate) },
                { label: t('서버 오류(5xx)'), color: 'var(--color-danger)', values: points.map((point) => point.serverErrorRate) },
              ]} />
            </Section>
            <Section title={t('타일 캐시 적중률')} aside="WMTS">
              <LineChart format={percent} fixedMax={1} series={[{ label: t('적중'), color: 'var(--color-ok)', values: points.map((point) => point.cacheHitRate) }]} />
            </Section>
          </div>

          <LayerStatsPanel interval={interval} running={running} serverId={server?.id} />
        </>
      ) : null}
    </div>
  );
}
