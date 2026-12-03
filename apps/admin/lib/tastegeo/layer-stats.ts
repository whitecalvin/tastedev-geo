// 레이어별 통계 — TASTEGEO 의 GET /admin/stats(서버가 켜진 뒤 레이어마다 요청 · 오류 · 응답 시간, 타일 캐시 적중,
// 최근 1시간의 가장 느린 요청)를 화면(components/layer-stats.tsx)에 맞게 읽는다. node 모듈 없음.

export type LayerRow = {
  name: string;
  requests: number;
  clientErrors: number;
  serverErrors: number;
  /** 평균 응답(ms) — 요청이 없으면 null. */
  avgMs: number | null;
  maxMs: number;
  cacheHits: number;
  cacheMisses: number;
  /** 타일 캐시 적중률(0~1) — 캐시를 거친 요청이 없으면 null. */
  cacheHitRate: number | null;
  /** 도형이 너무 많아 일부를 빼고 그린 지도 수. */
  incompleteMaps: number;
};

export type SlowRow = { at: number; requestId: string; service: string; operation: string; layers: string[]; status: number; ms: number };

export type LayerStatsReport = { layers: LayerRow[]; slow: SlowRow[] };

export type LayerSort = 'requests' | 'avg' | 'max' | 'errors' | 'cache';

const count = (value: unknown): number => (typeof value === 'number' && Number.isFinite(value) && value >= 0 ? value : 0);

/** /admin/stats 문서를 읽는다. 꼴이 다르면 null. */
export function parseLayerStats(value: unknown): LayerStatsReport | null {
  if (!value || typeof value !== 'object') return null;
  const document = value as { layers?: unknown; slow?: unknown };
  if (!Array.isArray(document.layers) || !Array.isArray(document.slow)) return null;
  const layers = document.layers.flatMap((item): LayerRow[] => {
    const one = item as Record<string, unknown> | null;
    if (!one || typeof one.name !== 'string' || !one.name) return [];
    const requests = count(one.requests);
    const hits = count(one.cacheHits);
    const misses = count(one.cacheMisses);
    return [{
      name: one.name,
      requests,
      clientErrors: count(one.clientErrors),
      serverErrors: count(one.serverErrors),
      avgMs: requests ? count(one.durationMicros) / requests / 1000 : null,
      maxMs: count(one.maxMicros) / 1000,
      cacheHits: hits,
      cacheMisses: misses,
      cacheHitRate: hits + misses ? hits / (hits + misses) : null,
      incompleteMaps: count(one.incompleteMaps),
    }];
  });
  const slow = document.slow.flatMap((item): SlowRow[] => {
    const one = item as Record<string, unknown> | null;
    if (!one) return [];
    return [{
      at: count(one.atMs),
      requestId: typeof one.requestId === 'string' ? one.requestId : '',
      service: typeof one.service === 'string' ? one.service : '',
      operation: typeof one.operation === 'string' ? one.operation : '',
      layers: Array.isArray(one.layers) ? one.layers.filter((layer): layer is string => typeof layer === 'string') : [],
      status: count(one.status),
      ms: count(one.micros) / 1000,
    }];
  });
  return { layers, slow };
}

/** 정렬 — 많은 · 느린 · 오류 많은 것이 위로, 캐시 적중률은 낮은 것이 위로(캐시를 안 거친 레이어는 아래). */
export function sortLayers(rows: LayerRow[], key: LayerSort): LayerRow[] {
  const value = (row: LayerRow): number => {
    switch (key) {
      case 'requests': return row.requests;
      case 'avg': return row.avgMs ?? -1;
      case 'max': return row.maxMs;
      case 'errors': return row.clientErrors + row.serverErrors;
      case 'cache': return row.cacheHitRate === null ? -Infinity : -row.cacheHitRate;
    }
  };
  return [...rows].sort((left, right) => value(right) - value(left) || left.name.localeCompare(right.name));
}
