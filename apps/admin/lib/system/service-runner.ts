import 'server-only';
import { execFile } from 'node:child_process';
import {
  actionCommand, parseScQuery, parseSystemdShow, serviceConfig, statusCommand,
  type ServiceAction, type ServiceConfig, type ServiceStatus,
} from './service';
import { k, kf } from '@/lib/i18n/format';

// 서비스 관리자 명령을 실제로 돌린다(셸 없이 execFile, 정해 둔 인자만). 설명은 service.ts.

function run(file: string, args: string[], timeout = 30_000): Promise<{ code: number; stdout: string; stderr: string }> {
  return new Promise((resolve) => {
    execFile(file, args, { timeout, windowsHide: true, maxBuffer: 256 * 1024, encoding: 'utf8' }, (error, stdout, stderr) => {
      // 끝난 프로세스면 code 가 종료 코드(숫자), 못 띄웠으면 'ENOENT' 같은 글자다.
      const exit = (error as { code?: unknown } | null)?.code;
      const code = !error ? 0 : typeof exit === 'number' ? exit : 1;
      resolve({ code, stdout: String(stdout ?? ''), stderr: String(stderr ?? '') || (error && !stdout ? error.message : '') });
    });
  });
}

function unavailable(reason: string, config: ServiceConfig | null = null): ServiceStatus {
  return { available: false, manager: config?.manager ?? null, name: config?.name ?? null, state: 'unknown', detail: '—', pid: null, since: null, reason };
}

export async function readServiceStatus(env: Record<string, string | undefined> = process.env): Promise<ServiceStatus> {
  const { config, reason } = serviceConfig(env);
  if (!config) return unavailable(reason ?? k('서비스 제어를 쓸 수 없습니다.'));
  const command = statusCommand(config);
  const result = await run(command.file, command.args, 10_000);
  if (config.manager === 'systemd' && result.code !== 0) return unavailable(kf('systemctl 을 부르지 못했습니다: {0}', result.stderr.trim() || result.code), config);
  const parsed = config.manager === 'systemd' ? parseSystemdShow(result.stdout) : parseScQuery(`${result.stdout}\n${result.stderr}`);
  if (parsed.missing) return unavailable(kf('이 장비에 「{0}」 서비스가 없습니다.', config.name), config);
  if (config.manager === 'windows' && result.code !== 0) return unavailable(kf('sc.exe 가 실패했습니다: {0}', (result.stdout || result.stderr).trim().slice(0, 300)), config);
  return { available: true, manager: config.manager, name: config.name, state: parsed.state, detail: parsed.detail, pid: parsed.pid, since: parsed.since };
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** 동작을 시킨다. 성공이면 null, 아니면 사람이 읽을 까닭. 끝까지 기다리지 않는다(화면이 상태를 다시 묻는다). */
export async function runServiceAction(action: ServiceAction, env: Record<string, string | undefined> = process.env): Promise<string | null> {
  const { config, reason } = serviceConfig(env);
  if (!config) return reason ?? k('서비스 제어를 쓸 수 없습니다.');
  const failure = (result: { code: number; stdout: string; stderr: string }) => {
    const text = `${result.stderr}\n${result.stdout}`.trim();
    if (/access.*denied|interactive authentication required|권한|\b5\b:/i.test(text)) {
      return kf('권한이 없어 {0} 을(를) 다루지 못했습니다. 패키지의 권한 규칙(리눅스 polkit · Windows 서비스 권한)을 확인하세요.', config.name);
    }
    return text.slice(0, 400) || kf('명령이 실패했습니다({0}).', result.code);
  };
  if (config.manager === 'windows' && action === 'restart') {
    const stop = await run('sc.exe', ['stop', config.name]);
    // 1062 = 이미 멈춰 있음.
    if (stop.code !== 0 && !/\b1062\b/.test(stop.stdout + stop.stderr)) return failure(stop);
    for (let waited = 0; waited < 30_000; waited += 500) {
      const status = await readServiceStatus(env);
      if (status.state === 'stopped') break;
      await sleep(500);
    }
    const start = await run('sc.exe', ['start', config.name]);
    return start.code === 0 ? null : failure(start);
  }
  const command = actionCommand(config, action);
  const result = await run(command.file, command.args);
  if (result.code === 0) return null;
  // 1056 = 이미 도는 중, 1062 = 이미 멈춤 — 바라던 상태이므로 성공으로 본다.
  if (config.manager === 'windows' && /\b(1056|1062)\b/.test(result.stdout + result.stderr)) return null;
  return failure(result);
}
