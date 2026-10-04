import { k } from '@/lib/i18n/format';
// 서버 비교 — 두 연결에서 같은 레이어를 나란히 놓고 설정 · 피처 수 · 그린 지도를 맞대 본다(components/server-compare.tsx).
// 읽기만 한다. 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

export const LAYER_NAME = /^[A-Za-z_][\w.-]{0,159}:[A-Za-z_][\w.-]{0,159}$/;

export type CompareSide = {
  server: { id: string; name: string; kind: string };
  layer: unknown;
  resource: unknown;
  resourceKind: 'featuretype' | 'coverage' | null;
  hits: number | null;
  /** 경위도 범위 [서, 남, 동, 북]. */
  bbox: [number, number, number, number] | null;
  errors: string[];
};

export type DiffRow = { path: string; left: string | null; right: string | null; same: boolean };

/** 비교에서 빼는 열쇠 — 서버마다 다를 수밖에 없는 주소 · 내부 표시. */
const IGNORED = new Set(['href', '@class', 'dateCreated', 'dateModified']);

/** JSON 을 「경로 → 값 글」로 편다. 배열은 [0] 처럼, 비어 있는 객체 · 배열도 한 줄로 남긴다. */
export function flattenJson(value: unknown, prefix = '', into = new Map<string, string>()): Map<string, string> {
  if (value === null || typeof value !== 'object') {
    into.set(prefix || k('(값)'), value === null ? 'null' : String(value));
    return into;
  }
  const entries = Array.isArray(value) ? value.map((one, index) => [`[${index}]`, one] as const) : Object.entries(value);
  if (entries.length === 0) { into.set(prefix || k('(값)'), Array.isArray(value) ? '[]' : '{}'); return into; }
  for (const [key, inner] of entries) {
    if (IGNORED.has(key)) continue;
    const path = key.startsWith('[') ? `${prefix}${key}` : prefix ? `${prefix}.${key}` : key;
    flattenJson(inner, path, into);
  }
  return into;
}

/** 두 문서의 차이 — 경로 이름 순, 다른 줄이 먼저 오게 하려면 화면이 거른다. */
export function diffDocuments(left: unknown, right: unknown): DiffRow[] {
  const a = left === undefined ? new Map<string, string>() : flattenJson(left);
  const b = right === undefined ? new Map<string, string>() : flattenJson(right);
  const paths = [...new Set([...a.keys(), ...b.keys()])].sort((x, y) => x.localeCompare(y));
  return paths.map((path) => {
    const l = a.get(path) ?? null;
    const r = b.get(path) ?? null;
    return { path, left: l, right: r, same: l === r };
  });
}

/** WFS GetFeature resultType=hits 응답(XML)의 numberMatched(2.0) 또는 numberOfFeatures(1.1). */
export function parseHits(xml: string): number | null {
  const match = /\bnumber(?:Matched|OfFeatures)="(\d+)"/.exec(xml);
  return match ? Number(match[1]) : null;
}

/** 피처 타입 · 커버리지 문서의 경위도 범위. */
export function parseLatLonBox(resource: unknown): [number, number, number, number] | null {
  const root = resource && typeof resource === 'object' ? Object.values(resource as Record<string, unknown>)[0] : null;
  const box = (root as { latLonBoundingBox?: Record<string, unknown> } | null)?.latLonBoundingBox;
  if (!box) return null;
  const values = ['minx', 'miny', 'maxx', 'maxy'].map((key) => Number(box[key]));
  if (values.some((one) => !Number.isFinite(one)) || values[0] >= values[2] || values[1] >= values[3]) return null;
  return values as [number, number, number, number];
}

/** /rest/layers.json(TASTEGEO · GeoServer)의 레이어 이름들. */
export function parseLayerNames(value: unknown): string[] {
  const layers = (value as { layers?: { layer?: unknown } | string } | null)?.layers;
  const list = layers && typeof layers === 'object' ? (layers as { layer?: unknown }).layer : null;
  const items = Array.isArray(list) ? list : list ? [list] : [];
  return items.map((one) => (typeof one === 'string' ? one : (one as { name?: unknown })?.name)).filter((one): one is string => typeof one === 'string').sort();
}

/** 두 범위를 덮는 범위(지도를 같은 자리에 그리려고). */
export function unionBox(a: CompareSide['bbox'], b: CompareSide['bbox']): CompareSide['bbox'] {
  if (!a) return b;
  if (!b) return a;
  return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[2], b[2]), Math.max(a[3], b[3])];
}

/** 그림 크기를 범위 가로세로 비에 맞춘다(가로 width 고정, 세로 64~width). */
export function imageSize(box: [number, number, number, number], width = 360): { width: number; height: number } {
  const ratio = (box[3] - box[1]) / (box[2] - box[0]);
  return { width, height: Math.round(Math.min(width, Math.max(64, width * ratio))) };
}

/**
 * 두 RGBA 그림의 다른 화소 비율(0~1). 채널 차이 합이 tolerance 를 넘으면 다른 화소.
 * 다른 화소 자리를 빨갛게 칠한 차이 그림(RGBA)도 돌려준다.
 */
export function pixelDifference(a: Uint8ClampedArray, b: Uint8ClampedArray, tolerance = 24): { ratio: number; mask: Uint8ClampedArray<ArrayBuffer> } {
  const length = Math.min(a.length, b.length);
  const mask = new Uint8ClampedArray(length);
  let differing = 0;
  for (let index = 0; index < length; index += 4) {
    const delta = Math.abs(a[index] - b[index]) + Math.abs(a[index + 1] - b[index + 1]) + Math.abs(a[index + 2] - b[index + 2]) + Math.abs(a[index + 3] - b[index + 3]);
    if (delta > tolerance) {
      differing += 1;
      mask[index] = 220; mask[index + 1] = 38; mask[index + 2] = 38; mask[index + 3] = 255;
    } else {
      mask[index + 3] = 0;
    }
  }
  const pixels = length / 4;
  return { ratio: pixels > 0 ? differing / pixels : 0, mask };
}

/** 같은 범위 · 크기로 그릴 GetMap 주소(비교 지도 대리). */
export function compareMapHref(serverId: string, layer: string, box: [number, number, number, number], size: { width: number; height: number }): string {
  const query = new URLSearchParams({
    server: serverId, LAYERS: layer, STYLES: '', VERSION: '1.1.1', SRS: 'EPSG:4326', BBOX: box.join(','),
    WIDTH: String(size.width), HEIGHT: String(size.height), FORMAT: 'image/png', TRANSPARENT: 'true',
  });
  return `/api/compare/map?${query.toString()}`;
}
