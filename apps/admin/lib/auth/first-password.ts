import { posix, win32 } from 'node:path';
import { readStoredPasswordHash } from './credentials';

// 첫 비밀번호 안내 — 설치본은 설치 때 만든 첫 관리자 비밀번호를 <데이터 폴더>/setup/initial-admin-password 에 남긴다
// (packaging/linux/init-tastegeo-config.sh · packaging/windows/register-packaged-services.ps1 · scripts/start-macos.mjs). 바꾼 비밀번호의 해시는
// <데이터 폴더>/(admin|state)/… 의 TASTEGEO_ADMIN_CREDENTIALS_FILE 이라, 그 두 단계 위가 데이터 폴더다.
// 로그인 화면은 설치본이고 아직 비밀번호를 바꾸지 않았을 때만 이 장비의 운영체제에 맞는 확인 명령을 보인다.

export type FirstPasswordHint = { username: string; command: string; shell: 'powershell' | 'sh'; platform: 'windows' | 'linux' | 'macos' };

export function firstPasswordHint(
  environment: Record<string, string | undefined> = process.env,
  platform: NodeJS.Platform = process.platform,
  storedHash: (path: string) => string | null = readStoredPasswordHash,
): FirstPasswordHint | null {
  const credentials = environment.TASTEGEO_ADMIN_CREDENTIALS_FILE?.trim();
  if (!credentials || storedHash(credentials) !== null) return null;
  const username = environment.TASTEGEO_ADMIN_USERNAME?.trim() || 'admin';
  if (platform === 'win32') {
    const file = win32.join(win32.dirname(win32.dirname(credentials)), 'setup', 'initial-admin-password');
    return { username, platform: 'windows', shell: 'powershell', command: `Get-Content "${file}"` };
  }
  const file = posix.join(posix.dirname(posix.dirname(credentials)), 'setup', 'initial-admin-password');
  // macOS 앱의 데이터 폴더는 사용자 것(~/Library/Application Support/TASTEGEO)이라 sudo 가 필요 없고, 경로에 공백이 있다.
  if (platform === 'darwin') return { username, platform: 'macos', shell: 'sh', command: `cat "${file}"` };
  return { username, platform: 'linux', shell: 'sh', command: `sudo cat ${file}` };
}
