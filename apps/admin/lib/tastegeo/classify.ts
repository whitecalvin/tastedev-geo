// 주제도 자동 분류 — 서버의 sldService(/rest/sldservice/{레이어}/classify.json)로 속성 하나를 계급으로 나눠 SLD 를 만든다.
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

import { k } from '@/lib/i18n/format';

export type ClassMethodId = 'equalInterval' | 'quantile' | 'jenks' | 'standardDeviation' | 'uniqueInterval';
export type RampId = 'red' | 'blue' | 'green' | 'gray' | 'jet' | 'random' | 'custom';

export const CLASS_METHODS: Array<{ id: ClassMethodId; label: string }> = [
  { id: 'equalInterval', label: k('등간격') },
  { id: 'quantile', label: k('분위수(개수 같게)') },
  { id: 'jenks', label: k('자연 구분(Jenks)') },
  { id: 'standardDeviation', label: k('표준편차') },
  { id: 'uniqueInterval', label: k('고유값') },
];

export const RAMPS: Array<{ id: RampId; label: string }> = [
  { id: 'red', label: k('빨강') },
  { id: 'blue', label: k('파랑') },
  { id: 'green', label: k('초록') },
  { id: 'gray', label: k('회색') },
  { id: 'jet', label: k('무지개(파랑→빨강)') },
  { id: 'random', label: k('구분 색(고유값용)') },
  { id: 'custom', label: k('직접 고르기') },
];

export type ClassifyOptions = {
  layer: string;
  attribute: string;
  method: ClassMethodId;
  intervals: number;
  ramp: RampId;
  reverse: boolean;
  startColor?: string;
  endColor?: string;
};

export type ClassRule = { title: string; filter: string; color: string; count: number };
export type ClassifyResult = { attribute: string; method: string; geometry: string; rules: ClassRule[]; sld: string };

const LAYER = /^[A-Za-z_][\w.-]{0,159}:[A-Za-z_][\w.-]{0,159}$/;
const COLOR = /^#[0-9a-fA-F]{6}$/;
const METHODS = new Set(CLASS_METHODS.map((one) => one.id));
const RAMP_IDS = new Set(RAMPS.map((one) => one.id));

/** 서버 REST 의 물음 — 틀리면 null. */
export function classifyQuery(options: ClassifyOptions): URLSearchParams | null {
  if (!LAYER.test(options.layer) || !options.attribute.trim() || options.attribute.length > 256) return null;
  if (!METHODS.has(options.method) || !RAMP_IDS.has(options.ramp)) return null;
  if (!Number.isInteger(options.intervals) || options.intervals < 1 || options.intervals > 64) return null;
  const query = new URLSearchParams({ attribute: options.attribute.trim(), method: options.method, intervals: String(options.intervals), ramp: options.ramp });
  if (options.reverse) query.set('reverse', 'true');
  if (options.ramp === 'custom') {
    if (!COLOR.test(options.startColor ?? '') || !COLOR.test(options.endColor ?? '')) return null;
    query.set('startColor', options.startColor!);
    query.set('endColor', options.endColor!);
  }
  return query;
}

/** 견본 피처(GeoJSON)의 속성 이름 — 숫자 속성을 앞에. */
export function attributeNames(collection: unknown): string[] {
  const features = (collection as { features?: Array<{ properties?: Record<string, unknown> | null }> } | null)?.features ?? [];
  const numeric = new Set<string>();
  const all = new Set<string>();
  for (const feature of features) {
    for (const [name, value] of Object.entries(feature?.properties ?? {})) {
      all.add(name);
      if (typeof value === 'number') numeric.add(name);
    }
  }
  return [...all].sort((left, right) => Number(numeric.has(right)) - Number(numeric.has(left)) || left.localeCompare(right));
}

/** 서버 응답을 화면 값으로 — 꼴이 틀리면 null. */
export function parseClassifyResult(value: unknown): ClassifyResult | null {
  const body = value as Partial<ClassifyResult> | null;
  if (!body || typeof body.sld !== 'string' || !Array.isArray(body.rules)) return null;
  return {
    attribute: String(body.attribute ?? ''),
    method: String(body.method ?? ''),
    geometry: String(body.geometry ?? ''),
    sld: body.sld,
    rules: body.rules.map((rule) => ({ title: String(rule?.title ?? ''), filter: String(rule?.filter ?? ''), color: String(rule?.color ?? '#000000'), count: Number(rule?.count ?? 0) })),
  };
}
