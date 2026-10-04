import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join } from 'node:path';
import { randomUUID } from 'node:crypto';
import { EMPTY_SETTINGS, normalizeSettings, type AlertEvent, type AlertSettings, type ServerSample } from './rules';

// 알림 설정과 상태. 설정(규칙 · 웹훅)은 파일에: TASTEGEO_ADMIN_ALERTS_FILE, 없으면 비밀번호 파일과 같은 폴더의 alerts.json,
// 둘 다 없으면(개발) 메모리에만. 지금 울리는 알림 · 최근 기록 · 마지막 읽기는 메모리에만 둔다(관리 콘솔을 다시 켜면 비어 시작).

export const MAX_HISTORY = 100;

export function alertsFilePath(environment: Record<string, string | undefined> = process.env): string | null {
  const explicit = environment.TASTEGEO_ADMIN_ALERTS_FILE?.trim();
  if (explicit) return explicit;
  const credentials = environment.TASTEGEO_ADMIN_CREDENTIALS_FILE?.trim();
  return credentials ? join(dirname(credentials), 'alerts.json') : null;
}

export const newRuleId = () => randomUUID().replaceAll('-', '').slice(0, 16);

type Runtime = {
  memorySettings: AlertSettings;
  /** 규칙 id → 울리기 시작한 때와 마지막 값. */
  active: Map<string, { since: number; value: number | null }>;
  history: AlertEvent[];
  samples: Map<string, ServerSample>;
  /** 연결 id → 응답이 끊긴 때. */
  downSince: Map<string, number>;
  lastCheck: number | null;
  started: boolean;
  checking: boolean;
};

// 개발 서버가 모듈을 다시 읽어도 상태가 하나이도록 전역에 둔다.
const holder = globalThis as typeof globalThis & { __tastegeoAlerts?: Runtime };
export const runtime: Runtime = holder.__tastegeoAlerts ??= {
  memorySettings: EMPTY_SETTINGS,
  active: new Map(),
  history: [],
  samples: new Map(),
  downSince: new Map(),
  lastCheck: null,
  started: false,
  checking: false,
};

export function readAlertSettings(path: string | null = alertsFilePath()): AlertSettings {
  if (!path || !isAbsolute(path)) return runtime.memorySettings;
  try {
    return normalizeSettings(JSON.parse(readFileSync(path, 'utf8')), newRuleId).settings ?? EMPTY_SETTINGS;
  } catch {
    return EMPTY_SETTINGS;
  }
}

export function writeAlertSettings(settings: AlertSettings, path: string | null = alertsFilePath()): void {
  runtime.memorySettings = settings;
  if (!path || !isAbsolute(path)) return;
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
  const temporary = `${path}.${process.pid}.tmp`;
  try {
    writeFileSync(temporary, `${JSON.stringify(settings, null, 2)}\n`, { encoding: 'utf8', mode: 0o600 });
    renameSync(temporary, path);
  } catch (error) {
    rmSync(temporary, { force: true });
    throw error;
  }
}

export function pushHistory(event: AlertEvent): void {
  runtime.history.unshift(event);
  if (runtime.history.length > MAX_HISTORY) runtime.history.length = MAX_HISTORY;
}
