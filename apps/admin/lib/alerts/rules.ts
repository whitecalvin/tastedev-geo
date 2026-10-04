import { k, kf } from '@/lib/i18n/format';

// 알림 규칙 — 관리 콘솔이 1분마다 규칙을 켠 연결의 지표를 읽어(lib/alerts/monitor.ts) 임계값을 넘었는지 본다.
// 이 파일은 node 모듈 없이 판단만 한다(시험 · 화면에서도 쓴다).

export const ALERT_KINDS = ['server_errors', 'slow_response', 'cache_disk', 'unreachable'] as const;
export type AlertKind = (typeof ALERT_KINDS)[number];

export const KIND_LABELS: Record<AlertKind, string> = {
  server_errors: k('서버 오류율(5xx)'),
  slow_response: k('평균 응답 시간'),
  cache_disk: k('타일 캐시 디스크 사용률'),
  unreachable: k('응답 없음'),
};

/** 임계값 단위와 범위. */
export const KIND_LIMITS: Record<AlertKind, { unit: string; min: number; max: number; fallback: number }> = {
  server_errors: { unit: '%', min: 0.1, max: 100, fallback: 5 },
  slow_response: { unit: 'ms', min: 1, max: 600_000, fallback: 2_000 },
  cache_disk: { unit: '%', min: 1, max: 100, fallback: 90 },
  unreachable: { unit: k('분'), min: 1, max: 1_440, fallback: 3 },
};

export type AlertRule = { id: string; serverId: string; kind: AlertKind; threshold: number; enabled: boolean };
export type AlertSettings = { rules: AlertRule[]; webhookUrl: string };

export const MAX_RULES = 50;
/** 오류율 · 응답 시간은 1분 사이 요청이 이만큼은 있어야 본다(드문 요청 하나로 울리지 않게). */
export const MIN_REQUESTS = 20;
export const EMPTY_SETTINGS: AlertSettings = { rules: [], webhookUrl: '' };

/** 한 번 읽은 연결의 상태. 누적 카운터는 서버가 켜진 뒤의 값이다. */
export type ServerSample = {
  at: number;
  reachable: boolean;
  /** /metrics 가 있었는지(GeoServer 는 보통 없다). */
  metrics: boolean;
  requests: number;
  serverErrors: number;
  durationSum: number;
  durationCount: number;
  cacheOccupancy: number | null;
  cacheLimit: number | null;
};

/**
 * 규칙의 지금 값 — 오류율(%) · 평균 응답(ms)은 앞선 읽기와의 차이로, 디스크는 지금 사용률(%), 응답 없음은 이어진 분.
 * 값을 낼 수 없으면 null(요청이 적거나 지표가 없음) — null 이면 울리지도 풀리지도 않는다.
 */
export function measure(rule: AlertRule, previous: ServerSample | null, current: ServerSample, downMinutes: number): number | null {
  if (rule.kind === 'unreachable') return downMinutes;
  if (!current.reachable) return null;
  if (rule.kind === 'cache_disk') {
    return current.cacheOccupancy !== null && current.cacheLimit ? (current.cacheOccupancy / current.cacheLimit) * 100 : null;
  }
  if (!previous?.reachable || !previous.metrics || !current.metrics) return null;
  // 서버가 다시 켜져 카운터가 줄었으면 그 구간은 건너뛴다.
  if (current.requests < previous.requests || current.durationCount < previous.durationCount) return null;
  if (rule.kind === 'server_errors') {
    const requests = current.requests - previous.requests;
    return requests >= MIN_REQUESTS ? ((current.serverErrors - previous.serverErrors) / requests) * 100 : null;
  }
  const count = current.durationCount - previous.durationCount;
  return count >= MIN_REQUESTS ? ((current.durationSum - previous.durationSum) / count) * 1000 : null;
}

export function exceeds(rule: AlertRule, value: number | null): boolean {
  return value !== null && value >= rule.threshold;
}

/** 값을 단위와 함께. */
export function formatValue(kind: AlertKind, value: number | null): string {
  if (value === null) return '—';
  if (kind === 'slow_response') return value >= 1000 ? `${(value / 1000).toFixed(1)}s` : `${Math.round(value)}ms`;
  if (kind === 'unreachable') return kf('{0}분', Math.round(value));
  return `${value.toFixed(value < 10 ? 1 : 0)}%`;
}

const isHttpUrl = (value: string) => {
  try {
    const url = new URL(value);
    return (url.protocol === 'https:' || url.protocol === 'http:') && !url.username && !url.password;
  } catch {
    return false;
  }
};

/** 저장할 설정을 검사해 고친 꼴로 돌려준다. 잘못이면 problem. id 가 없으면 만든다. */
export function normalizeSettings(input: unknown, makeId: () => string): { settings?: AlertSettings; problem?: string } {
  const value = input as { rules?: unknown; webhookUrl?: unknown } | null;
  if (!value || typeof value !== 'object' || !Array.isArray(value.rules)) return { problem: k('알림 설정 형식이 올바르지 않습니다.') };
  const webhookUrl = typeof value.webhookUrl === 'string' ? value.webhookUrl.trim() : '';
  if (webhookUrl && (webhookUrl.length > 2_000 || !isHttpUrl(webhookUrl))) return { problem: k('웹훅 주소는 http(s):// 로 시작하는 주소여야 합니다(아이디 · 비밀번호 없이).') };
  if (value.rules.length > MAX_RULES) return { problem: kf('알림 규칙은 {0}개까지입니다.', MAX_RULES) };
  const rules: AlertRule[] = [];
  for (const raw of value.rules) {
    const rule = raw as Partial<AlertRule> | null;
    if (!rule || typeof rule.serverId !== 'string' || !rule.serverId) return { problem: k('규칙마다 연결을 고르세요.') };
    if (!ALERT_KINDS.includes(rule.kind as AlertKind)) return { problem: k('알 수 없는 알림 종류입니다.') };
    const kind = rule.kind as AlertKind;
    const limits = KIND_LIMITS[kind];
    const threshold = Number(rule.threshold);
    if (!Number.isFinite(threshold) || threshold < limits.min || threshold > limits.max) {
      return { problem: kf('{0} 임계값은 {1}~{2}{3} 로 넣으세요.', KIND_LABELS[kind], limits.min, limits.max, limits.unit) };
    }
    const id = typeof rule.id === 'string' && /^[A-Za-z0-9_-]{1,40}$/.test(rule.id) ? rule.id : makeId();
    rules.push({ id, serverId: rule.serverId, kind, threshold, enabled: rule.enabled !== false });
  }
  return { settings: { rules, webhookUrl } };
}

export type AlertState = 'fired' | 'resolved' | 'test';

/** 알림 한 건 — 울림 · 풀림(그리고 웹훅 시험). */
export type AlertEvent = {
  at: number;
  state: AlertState;
  ruleId: string;
  serverId: string;
  serverName: string;
  kind: AlertKind;
  threshold: number;
  value: number | null;
  /** 웹훅을 보내지 못했으면 그 까닭. */
  webhookError?: string;
};

/** 웹훅 본문 — 사람이 읽는 text 와 기계가 읽는 필드. Slack · Teams 등은 text 를 그대로 보인다. */
export function webhookBody(event: AlertEvent): Record<string, unknown> {
  const what = KIND_LABELS[event.kind];
  const text = event.state === 'test'
    ? kf('[TASTEGEO 알림 시험] {0} — 웹훅이 닿았습니다.', event.serverName)
    : event.state === 'fired'
      ? kf('[TASTEGEO 알림] {0} — {1} {2} (임계값 {3})', event.serverName, what, formatValue(event.kind, event.value), formatValue(event.kind, event.threshold))
      : kf('[TASTEGEO 알림 풀림] {0} — {1} {2}', event.serverName, what, formatValue(event.kind, event.value));
  return {
    text,
    source: 'tastegeo-admin',
    state: event.state,
    rule: { id: event.ruleId, kind: event.kind, threshold: event.threshold },
    server: { id: event.serverId, name: event.serverName },
    value: event.value,
    at: new Date(event.at).toISOString(),
  };
}
