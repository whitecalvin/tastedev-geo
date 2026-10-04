// 모니터링 — 서버의 /metrics(Prometheus 글)를 몇 초마다 읽어 두 번 사이의 차이로 초당 요청 · 오류율 ·
// 평균 응답 시간 · 타일 캐시 적중률을 만든다(components/monitor.tsx). 값은 화면이 열려 있는 동안만 쌓인다.
// TASTEGEO 의 지표 이름(geoserver_*)을 읽는다. GeoServer 는 기본으로 /metrics 를 주지 않는다.

export const MONITOR_SERVICES = ['wms', 'wfs', 'wmts', 'wcs'] as const;
export type MonitorService = typeof MONITOR_SERVICES[number];

export interface MetricSample { name: string; labels: Record<string, string>; value: number }

interface ServiceCounters { requests: number; clientErrors: number; serverErrors: number; durationSum: number; durationCount: number }

export interface MetricsSnapshot {
  at: number;
  services: Record<MonitorService, ServiceCounters>;
  cacheHits: number | null;
  cacheMisses: number | null;
}

export interface MonitorPoint {
  at: number;
  /** 서비스별 초당 요청. */
  rate: Record<MonitorService, number>;
  totalRate: number;
  /** 이 사이 요청 가운데 오류(4xx · 5xx) 비율, 요청이 없으면 null. */
  errorRate: number | null;
  serverErrorRate: number | null;
  /** 이 사이 평균 응답 시간(ms), 요청이 없으면 null. */
  avgMs: Record<MonitorService, number | null>;
  overallAvgMs: number | null;
  /** 이 사이 타일 캐시 적중률, 캐시 요청이 없으면 null. */
  cacheHitRate: number | null;
}

/** 화면에 남기는 점 수 — 5초마다면 10분. */
export const MAX_POINTS = 120;

const SAMPLE = /^([a-zA-Z_:][a-zA-Z0-9_:]*)(?:\{([^}]*)\})?\s+(\S+)(?:\s+\d+)?$/;
const LABEL = /([a-zA-Z_][a-zA-Z0-9_]*)="((?:[^"\\]|\\.)*)"/g;

export function parsePrometheusSamples(text: string): MetricSample[] {
  const samples: MetricSample[] = [];
  for (const line of text.split(/\r?\n/)) {
    if (!line || line.startsWith('#')) continue;
    const match = SAMPLE.exec(line.trim());
    if (!match) continue;
    const value = Number(match[3]);
    if (!Number.isFinite(value)) continue;
    const labels: Record<string, string> = {};
    for (const label of (match[2] ?? '').matchAll(LABEL)) labels[label[1]] = label[2].replace(/\\(.)/g, '$1');
    samples.push({ name: match[1], labels, value });
  }
  return samples;
}

const emptyCounters = (): ServiceCounters => ({ requests: 0, clientErrors: 0, serverErrors: 0, durationSum: 0, durationCount: 0 });

export function snapshotOf(samples: MetricSample[], at: number): MetricsSnapshot {
  const services = Object.fromEntries(MONITOR_SERVICES.map((one) => [one, emptyCounters()])) as Record<MonitorService, ServiceCounters>;
  let cacheHits: number | null = null;
  let cacheMisses: number | null = null;
  for (const sample of samples) {
    const service = sample.labels.service as MonitorService | undefined;
    const counters = service && service in services ? services[service] : null;
    switch (sample.name) {
      case 'geoserver_requests_by_result_total':
        if (!counters) break;
        counters.requests += sample.value;
        if (sample.labels.outcome === 'client_error') counters.clientErrors += sample.value;
        if (sample.labels.outcome === 'server_error') counters.serverErrors += sample.value;
        break;
      case 'geoserver_request_duration_seconds_sum':
        if (counters) counters.durationSum += sample.value;
        break;
      case 'geoserver_request_duration_seconds_count':
        if (counters) counters.durationCount += sample.value;
        break;
      case 'geoserver_tile_cache_hits_total':
        cacheHits = (cacheHits ?? 0) + sample.value;
        break;
      case 'geoserver_tile_cache_misses_total':
        cacheMisses = (cacheMisses ?? 0) + sample.value;
        break;
    }
  }
  return { at, services, cacheHits, cacheMisses };
}

/** 지표가 하나라도 있는가(없으면 이 서버는 이 꼴의 /metrics 를 주지 않는다). */
export function hasRequestMetrics(samples: MetricSample[]): boolean {
  return samples.some((sample) => sample.name === 'geoserver_requests_total' || sample.name === 'geoserver_requests_by_result_total');
}

/** 두 스냅샷 사이의 점. 서버가 다시 시작돼 카운터가 줄었으면 null(그 구간은 건너뛴다). */
export function pointBetween(previous: MetricsSnapshot, next: MetricsSnapshot): MonitorPoint | null {
  const seconds = (next.at - previous.at) / 1000;
  if (!(seconds > 0)) return null;
  const rate = {} as Record<MonitorService, number>;
  const avgMs = {} as Record<MonitorService, number | null>;
  let requests = 0; let errors = 0; let serverErrors = 0; let durationSum = 0; let durationCount = 0;
  for (const service of MONITOR_SERVICES) {
    const before = previous.services[service];
    const after = next.services[service];
    const delta = {
      requests: after.requests - before.requests,
      clientErrors: after.clientErrors - before.clientErrors,
      serverErrors: after.serverErrors - before.serverErrors,
      durationSum: after.durationSum - before.durationSum,
      durationCount: after.durationCount - before.durationCount,
    };
    if (Object.values(delta).some((value) => value < 0)) return null;
    rate[service] = delta.requests / seconds;
    avgMs[service] = delta.durationCount > 0 ? (delta.durationSum / delta.durationCount) * 1000 : null;
    requests += delta.requests; errors += delta.clientErrors + delta.serverErrors; serverErrors += delta.serverErrors;
    durationSum += delta.durationSum; durationCount += delta.durationCount;
  }
  let cacheHitRate: number | null = null;
  if (previous.cacheHits !== null && next.cacheHits !== null && previous.cacheMisses !== null && next.cacheMisses !== null) {
    const hits = next.cacheHits - previous.cacheHits;
    const misses = next.cacheMisses - previous.cacheMisses;
    if (hits < 0 || misses < 0) return null;
    cacheHitRate = hits + misses > 0 ? hits / (hits + misses) : null;
  }
  return {
    at: next.at,
    rate,
    totalRate: requests / seconds,
    errorRate: requests > 0 ? errors / requests : null,
    serverErrorRate: requests > 0 ? serverErrors / requests : null,
    avgMs,
    overallAvgMs: durationCount > 0 ? (durationSum / durationCount) * 1000 : null,
    cacheHitRate,
  };
}

export function pushPoint(points: MonitorPoint[], point: MonitorPoint, max = MAX_POINTS): MonitorPoint[] {
  const next = points.concat(point);
  return next.length > max ? next.slice(next.length - max) : next;
}

/** 누적 합계(서버가 켜진 뒤) — 위쪽 숫자 칸. */
export function totalsOf(snapshot: MetricsSnapshot): { requests: number; errors: number; avgMs: number | null; cacheHitRate: number | null } {
  let requests = 0; let errors = 0; let sum = 0; let count = 0;
  for (const service of MONITOR_SERVICES) {
    const one = snapshot.services[service];
    requests += one.requests; errors += one.clientErrors + one.serverErrors; sum += one.durationSum; count += one.durationCount;
  }
  const cache = snapshot.cacheHits !== null && snapshot.cacheMisses !== null && snapshot.cacheHits + snapshot.cacheMisses > 0
    ? snapshot.cacheHits / (snapshot.cacheHits + snapshot.cacheMisses) : null;
  return { requests, errors, avgMs: count > 0 ? (sum / count) * 1000 : null, cacheHitRate: cache };
}

/** 그래프 세로축 위 끝 — 값보다 조금 큰 보기 좋은 수. */
export function niceMax(value: number): number {
  if (!(value > 0)) return 1;
  const power = 10 ** Math.floor(Math.log10(value));
  const scaled = value / power;
  const step = scaled <= 1 ? 1 : scaled <= 2 ? 2 : scaled <= 5 ? 5 : 10;
  return step * power;
}
