import { readFileSync } from 'node:fs';
import { isLang, matchTag, type Lang } from './languages';

// 운영체제 언어 — 화면 언어를 고르지 않았을 때 쓰는 기본값(그다음이 브라우저 Accept-Language). 관리 콘솔은 설치한
// 장비에서 서버와 함께 도므로 그 장비의 언어를 본다. 차례:
//   1. TASTEGEO_ADMIN_LANG(admin.env 에서 운영자가 정함)
//   2. LC_ALL · LC_MESSAGES · LANG 환경 변수(C · POSIX 는 건너뜀)
//   3. Linux — /etc/locale.conf · /etc/default/locale 의 LC_MESSAGES · LANG(서비스에는 환경 변수가 없기 쉽다)
//   4. Intl 이 아는 시스템 로캘(Windows · macOS 의 표시 언어)
// 맞는 언어가 없으면 null. 한 번 알아낸 값은 프로세스가 끝날 때까지 쓴다.

function fromLocale(value: string | undefined): Lang | null {
  const trimmed = value?.trim().replace(/^["']|["']$/g, '');
  if (!trimmed || /^(c|posix)([._@].*)?$/i.test(trimmed)) return null;
  return matchTag(trimmed.split(/[.@]/)[0].replace('_', '-'));
}

function fromLocaleFile(text: string): Lang | null {
  const values = new Map<string, string>();
  for (const line of text.split(/\r?\n/)) {
    const match = /^\s*(LC_ALL|LC_MESSAGES|LANG)\s*=\s*(.+?)\s*$/.exec(line);
    if (match) values.set(match[1], match[2]);
  }
  return fromLocale(values.get('LC_ALL')) ?? fromLocale(values.get('LC_MESSAGES')) ?? fromLocale(values.get('LANG'));
}

export function detectOsLanguage(
  environment: Record<string, string | undefined> = process.env,
  platform: NodeJS.Platform = process.platform,
  readText: (path: string) => string = (path) => readFileSync(path, 'utf8'),
  systemLocale: () => string = () => Intl.DateTimeFormat().resolvedOptions().locale,
): Lang | null {
  const explicit = environment.TASTEGEO_ADMIN_LANG?.trim();
  if (isLang(explicit)) return explicit;
  for (const name of ['LC_ALL', 'LC_MESSAGES', 'LANG']) {
    const lang = fromLocale(environment[name]);
    if (lang) return lang;
  }
  if (platform === 'linux') {
    for (const path of ['/etc/locale.conf', '/etc/default/locale']) {
      try {
        const lang = fromLocaleFile(readText(path));
        if (lang) return lang;
      } catch { /* 없는 파일 */ }
    }
    return null;
  }
  try {
    return fromLocale(systemLocale());
  } catch {
    return null;
  }
}

let cached: Lang | null | undefined;

/** 이 장비의 운영체제 언어(처음 한 번 알아내 기억한다). */
export function osLanguage(): Lang | null {
  if (cached === undefined) cached = detectOsLanguage();
  return cached;
}
