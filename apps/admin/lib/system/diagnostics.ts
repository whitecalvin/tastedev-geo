import { k } from '@/lib/i18n/format';
export type DiagnosticIssue = { code: string; message: string; action: string };
export type DiagnosticInput = {
  installedVersion: string | null; runningVersion: string | null; serverState: string;
  legacyRunning: boolean; executableReplaced: boolean | null;
  portOwner?: 'service' | 'other' | 'unknown';
  sampleFilesPresent: boolean; sampleStatus: number; samples: unknown;
};
export type RuntimeDiagnostics = { installedVersion: string | null; runningVersion: string | null; sampleState: 'ready' | 'unregistered' | 'missing' | 'unconfigured' | 'unknown'; issues: DiagnosticIssue[] };
export function versionOf(value: unknown, depth = 0): string | null {
  if (depth > 12) return null;
  if (typeof value === 'string') return /^\d+\.\d+\.\d+(?:[-+][A-Za-z0-9.-]+)?$/.test(value) ? value : null;
  if (!value || typeof value !== 'object') return null;
  for (const [key, entry] of Object.entries(value)) if (/^version$/i.test(key)) { const version = typeof entry === 'string' ? versionOf(entry) : null; if (version) return version; }
  for (const entry of Object.values(value)) if (entry && typeof entry === 'object') { const version = versionOf(entry, depth + 1); if (version) return version; }
  return null;
}
export function diagnose(input: DiagnosticInput): RuntimeDiagnostics {
  const issues: DiagnosticIssue[] = [];
  const add = (code: string, message: string, action: string) => issues.push({ code, message, action });
  const installedVersion = versionOf(input.installedVersion), runningVersion = versionOf(input.runningVersion);
  if (input.legacyRunning) add('LEGACY_RUNNING', k('구 서버 서비스가 계속 실행 중입니다.'), k('운영자가 구 서비스의 소유권을 확인하고 종료한 뒤 새 서비스를 시작하세요.'));
  if (input.portOwner === 'other') add('PORT_OWNER_MISMATCH', k('응답 포트를 다른 프로세스가 점유하고 있습니다.'), k('운영자가 포트 점유 프로세스를 확인하세요. 다른 프로그램은 자동 종료하지 않습니다.'));
  if (input.executableReplaced) add('EXECUTABLE_REPLACED', k('실행 중인 서버가 설치된 실행파일과 다릅니다.'), k('작업을 마친 뒤 서버 서비스를 다시 시작하고 실행 버전을 확인하세요.'));
  if (installedVersion && runningVersion && installedVersion !== runningVersion) add('VERSION_MISMATCH', k('설치 버전과 응답 서버 버전이 다릅니다.'), k('연결 대상과 포트 점유 프로세스를 확인한 뒤 새 서버 서비스를 시작하세요.'));
  if (!installedVersion || !runningVersion) add('VERSION_UNKNOWN', k('설치·실행 버전 대조에 필요한 정보를 확인하지 못했습니다.'), k('설치 정보와 서버 연결·조회 권한을 확인하세요.'));
  if (input.serverState !== 'running') add('SERVICE_NOT_RUNNING', k('이 장비의 서버 서비스가 정상 실행 상태가 아닙니다.'), k('서비스 기록과 포트 충돌을 확인하세요. 응답이 있어도 다른 프로세스일 수 있습니다.'));
  let sampleState: RuntimeDiagnostics['sampleState'] = 'unknown';
  const sample = input.samples && typeof input.samples === 'object' ? input.samples as Record<string, unknown> : {};
  if (input.sampleStatus === 200 && sample.available === false) {
    sampleState = input.sampleFilesPresent ? 'unconfigured' : 'missing';
    add(input.sampleFilesPresent ? 'SAMPLE_UNCONFIGURED' : 'SAMPLE_FILES_MISSING', input.sampleFilesPresent ? k('샘플 파일은 있지만 응답 서버에서 샘플 경로를 사용하지 않습니다.') : k('설치 샘플 파일을 확인하지 못했습니다.'), input.sampleFilesPresent ? k('서버의 샘플 경로 설정과 실행 프로세스를 확인한 뒤 서비스를 다시 시작하세요.') : k('운영자가 설치본의 샘플 포함 여부와 읽기 권한을 확인하세요. 운영 데이터는 덮어쓰지 마세요.'));
  } else if (input.sampleStatus === 200 && sample.available === true && Array.isArray(sample.workspaces) && Array.isArray(sample.installed) && sample.workspaces.length > 0 && sample.workspaces.every((one) => typeof one === 'string') && sample.installed.every((one) => typeof one === 'string')) {
    sampleState = sample.workspaces.every((one) => (sample.installed as string[]).includes(one)) ? 'ready' : 'unregistered';
    if (sampleState === 'unregistered') add('SAMPLE_UNREGISTERED', k('샘플 파일은 준비됐지만 일부 워크스페이스가 등록되지 않았습니다.'), k('시스템의 샘플 데이터에서 목록을 확인하고 필요한 경우 명시적으로 샘플 넣기를 실행하세요.'));
  } else add('SAMPLE_UNKNOWN', k('샘플 준비 상태를 확인하지 못했습니다.'), input.sampleStatus === 404 ? k('응답 서버가 샘플 조회를 지원하는 버전인지 확인하세요.') : k('서버 연결·조회 권한과 샘플 파일의 읽기 권한을 확인하세요.'));
  return { installedVersion, runningVersion, sampleState, issues };
}
