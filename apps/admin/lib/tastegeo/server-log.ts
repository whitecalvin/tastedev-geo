import { k, kf } from '@/lib/i18n/format';
// 서버 로그 보기 — TASTEGEO 서버의 최근 로그(/admin/logs, 메모리 고리)를 읽고 따라간다(components/server-log.tsx).
// GeoServer 는 REST 로 로그 내용을 주지 않아(로깅 설정만 /rest/logging) TASTEGEO 연결에서만 쓴다.

export type LogLevel = 'info' | 'warn' | 'error';

export interface LogLine {
  seq: number;
  timeMs: number;
  level: LogLevel;
  kind: string;
  message: string;
  requestId: string | null;
}

export interface LogPage { lines: LogLine[]; lastSeq: number; capacity: number; truncated: boolean }

export interface LogFilter { level: LogLevel; text: string }

/** 화면에 쌓아 두는 줄 수의 상한 — 넘으면 오래된 줄부터 버린다. */
export const MAX_VIEW_LINES = 5_000;

const LEVELS: readonly LogLevel[] = ['info', 'warn', 'error'];

export const LEVEL_LABEL: Record<LogLevel, string> = { info: k('정보'), warn: k('경고'), error: k('오류') };
export const KIND_LABEL: Record<string, string> = { request: k('요청'), audit: k('감사'), server: k('서버') };

/** 서버 응답 JSON 을 검사해 꺼낸다. 꼴이 다르면 null. */
export function parseLogPage(value: unknown): LogPage | null {
  if (!value || typeof value !== 'object') return null;
  const body = value as Record<string, unknown>;
  if (!Array.isArray(body.entries) || typeof body.last_seq !== 'number') return null;
  const lines: LogLine[] = [];
  for (const raw of body.entries) {
    if (!raw || typeof raw !== 'object') continue;
    const one = raw as Record<string, unknown>;
    if (typeof one.seq !== 'number' || typeof one.message !== 'string') continue;
    lines.push({
      seq: one.seq,
      timeMs: typeof one.time_ms === 'number' ? one.time_ms : 0,
      level: LEVELS.includes(one.level as LogLevel) ? one.level as LogLevel : 'info',
      kind: typeof one.kind === 'string' ? one.kind : 'server',
      message: one.message,
      requestId: typeof one.request_id === 'string' ? one.request_id : null,
    });
  }
  return { lines, lastSeq: body.last_seq, capacity: typeof body.capacity === 'number' ? body.capacity : 0, truncated: body.truncated === true };
}

/** 대리 API 의 질의 문자열. after 가 없으면 최근 줄부터. */
export function logQuery(filter: LogFilter, after: number | null, limit = 500): string {
  const query = new URLSearchParams();
  if (after !== null) query.set('after', String(after));
  if (filter.level !== 'info') query.set('level', filter.level);
  const text = filter.text.trim();
  if (text) query.set('q', text.slice(0, 200));
  query.set('limit', String(limit));
  return query.toString();
}

/** 대리 API 가 받아 줄 질의만 남긴다. 이상하면 문제 글. */
export function logQueryProblem(params: URLSearchParams): string | null {
  for (const [key, value] of params) {
    if (key === 'after' || key === 'limit') { if (!/^\d{1,12}$/.test(value)) return kf('{0} 는 숫자여야 합니다.', key); }
    else if (key === 'level') { if (!LEVELS.includes(value as LogLevel)) return k('level 은 info · warn · error 중 하나입니다.'); }
    else if (key === 'q') { if (value.length > 200) return k('찾을 글이 너무 깁니다.'); }
    else return kf('알 수 없는 질의입니다: {0}', key);
  }
  return null;
}

/** 이어 받은 줄을 붙인다 — 같은 seq 는 한 번만, 상한을 넘으면 앞에서 자른다. */
export function appendLines(existing: LogLine[], incoming: LogLine[], max = MAX_VIEW_LINES): LogLine[] {
  const last = existing.at(-1)?.seq ?? 0;
  const fresh = incoming.filter((line) => line.seq > last);
  if (fresh.length === 0) return existing;
  const merged = existing.concat(fresh);
  return merged.length > max ? merged.slice(merged.length - max) : merged;
}

export function formatLogTime(ms: number): string {
  if (!ms) return '—';
  const date = new Date(ms);
  const pad = (value: number, size = 2) => String(value).padStart(size, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}.${pad(date.getMilliseconds(), 3)}`;
}

/** 내려받기용 글 — 한 줄에 하나. */
export function linesToText(lines: LogLine[]): string {
  return lines.map((line) => `${formatLogTime(line.timeMs)} ${line.level.toUpperCase().padEnd(5)} ${line.kind.padEnd(7)} ${line.message}${line.requestId ? ` [${line.requestId}]` : ''}`).join('\n') + (lines.length ? '\n' : '');
}
