import { k, kf } from '@/lib/i18n/format';
// 이 장비의 TASTEGEO 서버 서비스 시작 · 종료 — 관리 콘솔(Next 서버)이 서비스 관리자에게 시킨다.
// 서버가 꺼져 있으면 서버 자신의 REST 로는 켤 수 없어서, 같은 장비의 systemd · Windows 서비스를 다룬다.
// 켜는 법: TASTEGEO_SERVICE_CONTROL=systemd | windows, TASTEGEO_SERVICE_NAME=<유닛 · 서비스 이름>(패키지가 admin.env 에 적는다).
// 리눅스는 polkit 규칙(packaging/linux/init-tastegeo-config.sh)이 사용자 tastegeo 에게 그 유닛의 start · stop · restart 만 허락하고,
// Windows 는 설치 스크립트가 LocalService 에게 그 서비스의 시작 · 중지 권한만 준다.
// 이 파일은 순수 함수만 둔다(시험: tests/service-control.test.ts). 실제 실행은 service-runner.ts.

export type ServiceManager = 'systemd' | 'windows';
export type ServiceAction = 'start' | 'stop' | 'restart';
export type ServiceState = 'running' | 'stopped' | 'starting' | 'stopping' | 'failed' | 'unknown';

export const SERVICE_ACTIONS: readonly ServiceAction[] = ['start', 'stop', 'restart'];

export interface ServiceConfig { manager: ServiceManager; name: string }

export interface ServiceStatus {
  available: boolean;
  manager: ServiceManager | null;
  name: string | null;
  state: ServiceState;
  /** 사람이 읽을 원래 상태(예: active (running), STOP_PENDING). */
  detail: string;
  pid: number | null;
  /** 지금 상태로 바뀐 때(ISO), 알 수 없으면 null. */
  since: string | null;
  /** 쓸 수 없을 때 까닭. */
  reason?: string;
}

const NAME = /^[A-Za-z0-9][A-Za-z0-9_.@-]{0,99}$/;

/** 환경 변수에서 서비스 제어 설정을 읽는다. 꺼져 있거나 이름이 이상하면 { config: null, reason }. */
export function serviceConfig(env: Record<string, string | undefined>): { config: ServiceConfig | null; reason?: string } {
  const manager = (env.TASTEGEO_SERVICE_CONTROL ?? '').trim().toLowerCase();
  if (!manager || manager === 'off' || manager === 'none') return { config: null, reason: k('서비스 제어가 꺼져 있습니다(TASTEGEO_SERVICE_CONTROL).') };
  if (manager !== 'systemd' && manager !== 'windows') return { config: null, reason: kf('알 수 없는 서비스 관리자입니다: {0}', manager) };
  const fallback = manager === 'systemd' ? 'tastegeo-server.service' : 'tastegeo-server';
  const name = (env.TASTEGEO_SERVICE_NAME ?? '').trim() || fallback;
  if (!NAME.test(name)) return { config: null, reason: k('서비스 이름(TASTEGEO_SERVICE_NAME)이 올바르지 않습니다.') };
  return { config: { manager, name: manager === 'systemd' && !name.includes('.') ? `${name}.service` : name } };
}

export function isServiceAction(value: unknown): value is ServiceAction {
  return typeof value === 'string' && (SERVICE_ACTIONS as readonly string[]).includes(value);
}

/** 상태를 묻는 명령. 셸을 거치지 않고 execFile 로 돌린다. */
export function statusCommand(config: ServiceConfig): { file: string; args: string[] } {
  return config.manager === 'systemd'
    ? { file: 'systemctl', args: ['show', config.name, '--no-pager', '--property=LoadState,ActiveState,SubState,MainPID,StateChangeTimestamp'] }
    : { file: 'sc.exe', args: ['queryex', config.name] };
}

/** 시작 · 종료 · 다시 시작 명령. Windows 의 다시 시작은 종료 → 멈춤 확인 → 시작으로 나눠 돌린다(service-runner.ts). */
export function actionCommand(config: ServiceConfig, action: 'start' | 'stop' | 'restart'): { file: string; args: string[] } {
  if (config.manager === 'systemd') return { file: 'systemctl', args: ['--no-ask-password', '--no-block', action, config.name] };
  if (action === 'restart') throw new Error('Windows restart runs as stop then start');
  return { file: 'sc.exe', args: [action, config.name] };
}

/** `systemctl show` 출력(KEY=VALUE 줄)을 상태로. */
export function parseSystemdShow(output: string): Pick<ServiceStatus, 'state' | 'detail' | 'pid' | 'since'> & { missing: boolean } {
  const values = new Map<string, string>();
  for (const line of output.split(/\r?\n/)) {
    const at = line.indexOf('=');
    if (at > 0) values.set(line.slice(0, at), line.slice(at + 1).trim());
  }
  const active = values.get('ActiveState') ?? '';
  const sub = values.get('SubState') ?? '';
  const state: ServiceState = active === 'active' ? 'running'
    : active === 'inactive' ? 'stopped'
      : active === 'activating' || active === 'reloading' ? 'starting'
        : active === 'deactivating' ? 'stopping'
          : active === 'failed' ? 'failed' : 'unknown';
  const pid = Number(values.get('MainPID') ?? '0');
  const changed = values.get('StateChangeTimestamp') ?? '';
  const parsed = changed ? Date.parse(changed.replace(/^\w{3} /, '').replace(/ [A-Z]{2,5}$/, '')) : Number.NaN;
  return {
    state,
    detail: active ? `${active}${sub ? ` (${sub})` : ''}` : k('알 수 없음'),
    pid: Number.isInteger(pid) && pid > 0 ? pid : null,
    since: Number.isFinite(parsed) ? new Date(parsed).toISOString() : null,
    missing: values.get('LoadState') === 'not-found' && active !== 'active' && active !== 'activating' && pid <= 0,
  };
}

/** `sc.exe queryex` 출력을 상태로. 서비스가 없으면 missing. */
export function parseScQuery(output: string): Pick<ServiceStatus, 'state' | 'detail' | 'pid' | 'since'> & { missing: boolean } {
  if (/\b1060\b/.test(output)) return { state: 'unknown', detail: k('서비스 없음'), pid: null, since: null, missing: true };
  const match = /STATE\s*:\s*\d+\s+([A-Z_]+)/.exec(output);
  const raw = match?.[1] ?? '';
  const state: ServiceState = raw === 'RUNNING' ? 'running'
    : raw === 'STOPPED' ? 'stopped'
      : raw === 'START_PENDING' || raw === 'CONTINUE_PENDING' ? 'starting'
        : raw === 'STOP_PENDING' || raw === 'PAUSE_PENDING' ? 'stopping'
          : raw === 'PAUSED' ? 'stopped' : 'unknown';
  const pid = Number(/PID\s*:\s*(\d+)/.exec(output)?.[1] ?? '0');
  return { state, detail: raw || k('알 수 없음'), pid: pid > 0 ? pid : null, since: null, missing: false };
}

/** 지금 상태에서 그 동작을 할 수 있는가(단추를 켜고 끌 때). */
export function actionAllowed(state: ServiceState, action: ServiceAction): boolean {
  if (state === 'starting' || state === 'stopping') return false;
  if (action === 'start') return state === 'stopped' || state === 'failed' || state === 'unknown';
  if (action === 'stop') return state === 'running';
  return state === 'running' || state === 'failed';
}

/** 동작 뒤 기다리는 상태 — 여기에 닿거나 failed 가 되면 다시 묻기를 그친다. */
export function settledState(action: ServiceAction): ServiceState {
  return action === 'stop' ? 'stopped' : 'running';
}

export const SERVICE_ACTION_LABEL: Record<ServiceAction, string> = { start: k('시작'), stop: k('종료'), restart: k('다시 시작') };
export const SERVICE_STATE_LABEL: Record<ServiceState, string> = {
  running: k('도는 중'), stopped: k('멈춤'), starting: k('시작하는 중'), stopping: k('멈추는 중'), failed: k('실패'), unknown: k('알 수 없음'),
};
