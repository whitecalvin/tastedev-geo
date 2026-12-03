import { k } from '@/lib/i18n/format';
// 타일 캐시(GeoWebCache REST) 규칙 — 대리 API(app/api/tastegeo/gwc)와 화면(components/tile-cache.tsx)이 함께 쓴다. node 모듈 없음.
//
// 쓰는 GeoWebCache REST(GeoServer 내장 · TASTEGEO 호환 API):
//   GET  /gwc/rest/layers.json                  캐시하는 레이어 이름
//   GET  /gwc/rest/layers/<레이어>.json          레이어 캐시 설정(형식 · 격자 · 메타타일 …)
//   PUT  /gwc/rest/layers/<레이어>.json          (TASTEGEO) 만료 · 용량 한도 — {"GeoServerLayer":{"expireCache":초,"tastegeo":{"quotaBytes":n}}}
//   GET  /gwc/rest/seed.json · seed/<레이어>.json  돌고 있는 작업 [끝낸 수, 전체, 남은 초, 작업 id, 상태]
//   POST /gwc/rest/seed/<레이어>.json             만들기 · 다시 만들기 · 비우기(seedRequest)
//   POST /gwc/rest/seed[/<레이어>]                kill_all=all|running|pending (form) — 작업 멈추기(모든 레이어 · 그 레이어)
//   POST /gwc/rest/masstruncate                   <truncateLayer><layerName>…</layerName></truncateLayer> — 레이어 캐시 통째로 비우기
//   GET  /gwc/rest/diskquota.json · gridsets.json  디스크 한도 · 격자 목록
//   GET · PUT · DELETE /gwc/rest/gridsets/<이름>.json  (TASTEGEO) 격자 하나 — 사용자 격자 만들기 · 고치기 · 지우기

const SEGMENT = /^[\p{L}\p{N}_.:@-]{1,200}(?:\.json|\.xml)?$/u;
const READ_ROOTS = new Set(['layers', 'seed', 'diskquota', 'gridsets', 'layers.json', 'seed.json', 'diskquota.json', 'gridsets.json']);

/** 대리로 열 경로인지 — 읽기는 layers · seed · diskquota · gridsets 아래, 쓰기는 seed/<레이어> · masstruncate,
 * 고치기(PUT)는 layers/<레이어> · gridsets/<이름>, 지우기(DELETE)는 gridsets/<이름> 만. */
export function gwcPathProblem(path: string[], method: 'GET' | 'POST' | 'PUT' | 'DELETE'): string | null {
  if (path.length === 0 || path.length > 2 || path.some((segment) => !SEGMENT.test(segment) || segment.includes('..'))) return k('타일 캐시 경로가 올바르지 않습니다.');
  const root = path[0];
  if (method === 'GET') return READ_ROOTS.has(root) ? null : k('읽을 수 없는 타일 캐시 경로입니다.');
  if (method === 'PUT') return (root === 'layers' || root === 'gridsets') && path.length === 2 ? null : k('바꿀 수 없는 타일 캐시 경로입니다.');
  if (method === 'DELETE') return root === 'gridsets' && path.length === 2 ? null : k('바꿀 수 없는 타일 캐시 경로입니다.');
  if (root === 'masstruncate' && path.length === 1) return null;
  // seed(모든 작업 멈추기 kill_all) · seed/<레이어>(만들기 · 비우기 · 그 레이어 작업 멈추기)
  if (root === 'seed' && path.length <= 2) return null;
  return k('바꿀 수 없는 타일 캐시 경로입니다.');
}

/** 캐시하는 레이어 이름 — GeoWebCache 는 판에 따라 ["a","b"] 또는 {layers:{layer:[{name}]}} 로 준다. */
export function parseCachedLayers(value: unknown): string[] {
  const raw = Array.isArray(value) ? value : (value as { layers?: { layer?: unknown } } | null)?.layers?.layer;
  const items = Array.isArray(raw) ? raw : raw ? [raw] : [];
  const names = items.map((one) => (typeof one === 'string' ? one : (one as { name?: unknown } | null)?.name)).filter((one): one is string => typeof one === 'string' && one.length > 0);
  return [...new Set(names)].sort((a, b) => a.localeCompare(b));
}

/** 매개변수 거르개(WMTS 차원 · GeoServer 의 STYLES 등) — 미리 만들 때 값 하나를 고른다. */
export type ParameterFilter = { key: string; defaultValue: string; values: string[] };

/** quotaBytes 는 TASTEGEO 만 준다(레이어 용량 한도, 0 = 없음) — null 이면 만료 · 한도를 고칠 수 없는 서버. */
export type CachedLayerConfig = { name: string; enabled: boolean | null; formats: string[]; gridsets: string[]; metatile: [number, number] | null; expireCache: number | null; quotaBytes: number | null; filters: ParameterFilter[] };

/** 레이어 캐시 설정(GeoServerLayer · wmsLayer 등 감싼 이름은 판마다 다르다). */
export function parseLayerConfig(value: unknown): CachedLayerConfig | null {
  const root = value && typeof value === 'object' ? Object.values(value as Record<string, unknown>)[0] : null;
  if (!root || typeof root !== 'object') return null;
  const layer = root as Record<string, unknown>;
  const list = (inner: unknown): unknown[] => {
    if (Array.isArray(inner)) return inner;
    if (inner && typeof inner === 'object') { const first = Object.values(inner as Record<string, unknown>)[0]; return Array.isArray(first) ? first : first ? [first] : []; }
    return inner ? [inner] : [];
  };
  const formats = list(layer.mimeFormats).filter((one): one is string => typeof one === 'string');
  const gridsets = list(layer.gridSubsets).map((one) => (one as { gridSetName?: unknown } | null)?.gridSetName).filter((one): one is string => typeof one === 'string');
  const meta = list(layer.metaWidthHeight).map(Number);
  // parameterFilters: {"stringParameterFilter": [{key, defaultValue, values: {string: [...]}}], "styleParameterFilter": {...}, …}
  const filters: ParameterFilter[] = [];
  const holder = layer.parameterFilters;
  if (holder && typeof holder === 'object') {
    for (const group of Object.values(holder as Record<string, unknown>)) {
      for (const one of Array.isArray(group) ? group : [group]) {
        const filter = one as { key?: unknown; defaultValue?: unknown; values?: unknown } | null;
        if (!filter || typeof filter.key !== 'string' || !filter.key) continue;
        const values = list(filter.values).filter((value): value is string => typeof value === 'string');
        filters.push({ key: filter.key, defaultValue: typeof filter.defaultValue === 'string' ? filter.defaultValue : '', values });
      }
    }
  }
  return {
    filters,
    name: typeof layer.name === 'string' ? layer.name : '',
    enabled: typeof layer.enabled === 'boolean' ? layer.enabled : null,
    formats, gridsets,
    metatile: meta.length === 2 && meta.every(Number.isFinite) ? [meta[0], meta[1]] : null,
    expireCache: typeof layer.expireCache === 'number' ? layer.expireCache : null,
    quotaBytes: typeof (layer.tastegeo as { quotaBytes?: unknown } | undefined)?.quotaBytes === 'number' ? (layer.tastegeo as { quotaBytes: number }).quotaBytes : null,
  };
}

/** 만료는 시간, 한도는 MB 로 받는다(0 = 없음). 서버는 만료를 10년까지 받는다. */
export const MAX_EXPIRE_HOURS = 87_600;

export function layerSettingsProblem(expireHours: number, quotaMegabytes: number): string | null {
  if (!Number.isFinite(expireHours) || expireHours < 0 || expireHours > MAX_EXPIRE_HOURS) return k('만료는 0 이상 87600시간 이하로 넣으세요.');
  if (!Number.isFinite(quotaMegabytes) || quotaMegabytes < 0) return k('용량 한도는 0 이상의 MB 로 넣으세요.');
  return null;
}

/** 레이어 만료 · 용량 한도를 바꾸는 문서(TASTEGEO). 시간 → 초, MB → 바이트. */
export function layerSettingsBody(layer: string, expireHours: number, quotaMegabytes: number): Record<string, unknown> {
  return { GeoServerLayer: { name: layer, expireCache: Math.round(expireHours * 3600), tastegeo: { quotaBytes: Math.round(quotaMegabytes * 1024 * 1024) } } };
}

/** 만료 초를 읽기 좋게 — 시간으로 나뉘면 시간, 아니면 초. */
export function expireHours(seconds: number): number {
  return Math.round((seconds / 3600) * 1000) / 1000;
}

export type SeedTask = { done: number; total: number; remaining: number; id: number; status: 'pending' | 'running' | 'done' | 'aborted' | 'unknown'; layer: string | null };

const STATUS: Record<number, SeedTask['status']> = { [-1]: 'aborted', 0: 'pending', 1: 'running', 2: 'done' };

/** 돌고 있는 작업 — {"long-array-array":[[끝낸, 전체, 남은 초, id, 상태], …]}. 모든 레이어 목록이면 레이어 이름이 6번째에 붙기도 한다. */
export function parseSeedTasks(value: unknown, layer: string | null = null): SeedTask[] {
  const rows = (value as { 'long-array-array'?: unknown } | null)?.['long-array-array'];
  if (!Array.isArray(rows)) return [];
  return rows.filter(Array.isArray).map((row) => {
    const numbers = (row as unknown[]).map(Number);
    return {
      done: numbers[0] ?? 0, total: numbers[1] ?? 0, remaining: numbers[2] ?? 0, id: numbers[3] ?? 0,
      status: STATUS[numbers[4]] ?? 'unknown',
      layer: typeof (row as unknown[])[5] === 'string' ? (row as string[])[5] : layer,
    };
  });
}

export type SeedType = 'seed' | 'reseed' | 'truncate';
export type SeedInput = { layer: string; type: SeedType; gridSet: string; format: string; zoomStart: number; zoomStop: number; threads: number; parameters?: Record<string, string> };

/** 만들기 · 다시 만들기 · 비우기 요청 문서. 범위(bounds)는 레이어 전체. */
export function seedRequestBody(input: SeedInput): Record<string, unknown> {
  return {
    seedRequest: {
      name: input.layer, gridSetId: input.gridSet, zoomStart: input.zoomStart, zoomStop: input.zoomStop,
      format: input.format, type: input.type, threadCount: input.threads,
      ...(input.parameters && Object.keys(input.parameters).length
        ? { parameters: { entry: Object.entries(input.parameters).map(([key, value]) => ({ string: [key, value] })) } }
        : {}),
    },
  };
}

export function seedProblem(input: SeedInput): string | null {
  if (!input.layer) return k('레이어를 고르세요.');
  if (!input.gridSet) return k('격자(gridset)를 고르세요.');
  if (!input.format) return k('형식을 고르세요.');
  if (!Number.isInteger(input.zoomStart) || !Number.isInteger(input.zoomStop) || input.zoomStart < 0 || input.zoomStop > 30 || input.zoomStart > input.zoomStop) return k('줌 범위는 0~30, 시작 ≤ 끝으로.');
  if (!Number.isInteger(input.threads) || input.threads < 1 || input.threads > 16) return k('스레드는 1~16 으로.');
  return null;
}

/** 미리 만들기 한 번에 보낼 작업 수의 상한(서버 대기열 32 안에서). */
export const MAX_SEED_COMBINATIONS = 24;

/**
 * 차원마다 고른 값들의 모든 조합 — 조합마다 미리 만들기 작업 하나. 고른 값이 없는 차원은 넣지 않는다(서버가 기본값).
 * 예) { TIME: ['2020', '2021'], ELEVATION: ['0'] } → [{TIME:2020, ELEVATION:0}, {TIME:2021, ELEVATION:0}]
 */
export function parameterCombinations(choices: Record<string, string[]>): Array<Record<string, string>> {
  let combos: Array<Record<string, string>> = [{}];
  for (const [key, values] of Object.entries(choices)) {
    const picked = [...new Set(values)].filter(Boolean);
    if (!picked.length) continue;
    combos = combos.flatMap((combo) => picked.map((value) => ({ ...combo, [key]: value })));
  }
  return combos;
}

/** 레이어 캐시를 통째로 비우는 문서(masstruncate). */
export function massTruncateBody(layer: string): string {
  const escaped = layer.replace(/[<>&"']/g, (character) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;', "'": '&apos;' })[character]!);
  return `<truncateLayer><layerName>${escaped}</layerName></truncateLayer>`;
}

export type DiskQuota = { enabled: boolean; limitBytes: number | null; policy: string | null };

/** 디스크 한도 설정 — {"org.geowebcache.diskquota.DiskQuotaConfig":{enabled, globalQuota:{bytes}, globalExpirationPolicyName}}. */
export function parseDiskQuota(value: unknown): DiskQuota | null {
  const root = value && typeof value === 'object' ? Object.values(value as Record<string, unknown>)[0] as Record<string, unknown> | undefined : undefined;
  if (!root || typeof root !== 'object' || typeof root.enabled !== 'boolean') return null;
  const bytes = Number((root.globalQuota as { bytes?: unknown } | undefined)?.bytes);
  return { enabled: root.enabled, limitBytes: Number.isFinite(bytes) ? bytes : null, policy: typeof root.globalExpirationPolicyName === 'string' ? root.globalExpirationPolicyName : null };
}

/** 바이트를 사람이 읽는 크기로. */
export function formatBytes(bytes: number): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let value = bytes; let unit = 0;
  while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit += 1; }
  return `${value >= 10 || unit === 0 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
}
