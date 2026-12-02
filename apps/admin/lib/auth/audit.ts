import { appendFileSync, existsSync, mkdirSync, readFileSync, renameSync, statSync } from 'node:fs';
import { dirname, isAbsolute, join } from 'node:path';

// 감사 기록 — 누가 언제 무엇을 바꿨는지(로그인 · 바꾸는 API 요청과 그 결과). 한 줄에 JSON 하나(JSONL).
// 파일: TASTEGEO_ADMIN_AUDIT_FILE, 없으면 비밀번호 파일과 같은 폴더의 audit.jsonl. 둘 다 없으면(개발) 메모리에만 최근 500줄.
// 5MB 를 넘으면 .1 로 돌려 두고 새로 쓴다(둘까지). 요청 본문 · 비밀 값은 남기지 않는다 — 경로 · 질의 이름 · 상태만.

export type AuditEntry = {
  at: string;
  user: string;
  role: string;
  action: string;
  target: string;
  status: number;
  ok: boolean;
  ip?: string;
  /** 바꾼 내용 — before 는 바꾸기 전 서버의 문서(카탈로그 고치기 · 지우기), after 는 보낸 본문. 비밀은 가리고 8KB 까지. */
  detail?: { before?: string; after?: string };
};

export const DETAIL_MAX = 8 * 1024;
export const AUDIT_BODY_OMITTED = '[body omitted: audit byte limit]';
// 웹훅 주소에는 토큰이 들어 있기도 하다.
const SECRET_KEY = /pass|secret|token|key|credential|authorization|webhook/i;

/** 본문을 기록용으로 — JSON 이면 비밀스러운 열쇠의 값을 「***」로 가리고 들여 쓴다. 너무 길면 자른다. */
export function redactBody(text: string): string {
  // Never parse or retain an oversized/partial JSON prefix for audit purposes.
  if (text === AUDIT_BODY_OMITTED || Buffer.byteLength(text, 'utf8') > DETAIL_MAX) return AUDIT_BODY_OMITTED;
  let out = text;
  try {
    const hide = (value: unknown): unknown => {
      if (Array.isArray(value)) return value.map(hide);
      if (value && typeof value === 'object') {
        return Object.fromEntries(Object.entries(value as Record<string, unknown>).map(([key, inner]) => [key, SECRET_KEY.test(key) && inner !== '' && inner !== null ? '***' : hide(inner)]));
      }
      return value;
    };
    out = JSON.stringify(hide(JSON.parse(text)), null, 2);
  } catch { /* JSON 이 아니면(SLD · 폼) 그대로 */
    if (/^\s*[\[{]/.test(text)) return '[body omitted: invalid JSON]';
    out = text.replace(/((?:pass|secret|token|key)[^=&\s]*=)[^&\s]*/gi, '$1***');
  }
  return Buffer.byteLength(out, 'utf8') > DETAIL_MAX ? AUDIT_BODY_OMITTED : out;
}

const MAX_FILE_BYTES = 5 * 1024 * 1024;
const MEMORY_LINES = 500;
const memory: AuditEntry[] = [];

export function auditFilePath(environment: Record<string, string | undefined> = process.env): string | null {
  const explicit = environment.TASTEGEO_ADMIN_AUDIT_FILE?.trim();
  if (explicit) return explicit;
  const credentials = environment.TASTEGEO_ADMIN_CREDENTIALS_FILE?.trim();
  // The path is runtime state supplied by the installer, never a build input.
  return credentials ? join(/* turbopackIgnore: true */ dirname(credentials), 'audit.jsonl') : null;
}

export function recordAudit(entry: AuditEntry, path: string | null = auditFilePath()): void {
  memory.push(entry);
  if (memory.length > MEMORY_LINES) memory.splice(0, memory.length - MEMORY_LINES);
  if (!path || !isAbsolute(path)) return;
  try {
    mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
    if (existsSync(path) && statSync(path).size > MAX_FILE_BYTES) renameSync(path, `${path}.1`);
    appendFileSync(path, `${JSON.stringify(entry)}\n`, { encoding: 'utf8', mode: 0o600 });
  } catch (error) {
    console.error(`TASTEGEO admin audit write failed: ${error instanceof Error ? error.message : 'unknown'}`);
  }
}

/** 최근 기록, 새것이 먼저. 파일이면 현재 파일과 .1 을 함께 읽는다. */
export function readAudit(limit = 500, path: string | null = auditFilePath()): AuditEntry[] {
  if (!path || !isAbsolute(path)) return [...memory].reverse().slice(0, limit);
  const lines: string[] = [];
  for (const file of [`${path}.1`, path]) {
    try { lines.push(...readFileSync(/* turbopackIgnore: true */ file, 'utf8').split('\n')); } catch { /* 아직 없음 */ }
  }
  const entries: AuditEntry[] = [];
  for (let index = lines.length - 1; index >= 0 && entries.length < limit; index -= 1) {
    if (!lines[index].trim()) continue;
    try { entries.push(JSON.parse(lines[index]) as AuditEntry); } catch { /* 깨진 줄은 건너뜀 */ }
  }
  return entries;
}

/** 요청을 기록용 동작 이름 · 대상으로 — 질의는 이름=값 가운데 비밀스러울 수 있는 값은 뺀다. */
export function describeRequest(method: string, url: string): { action: string; target: string } {
  const parsed = new URL(url, 'http://local');
  const query = [...parsed.searchParams.entries()]
    .filter(([key]) => !/pass|secret|token|key/i.test(key))
    .map(([key, value]) => `${key}=${value.slice(0, 80)}`)
    .join('&');
  return { action: method.toUpperCase(), target: `${parsed.pathname}${query ? `?${query}` : ''}`.slice(0, 400) };
}

export function clearAuditMemoryForTests(): void {
  memory.length = 0;
}
