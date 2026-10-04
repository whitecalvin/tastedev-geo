// 화면 언어 — 원문은 한국어, 번역은 TASTEFILES 와 같은 25개 언어(lib/i18n/messages/<코드>.json, 열쇠 = 한국어 원문).
// 브라우저 · 서버 모두에서 쓴다(node 모듈 없음).

export const LANGUAGES = [
  { code: 'ko', name: '한국어', tag: 'ko-KR' },
  { code: 'en', name: 'English', tag: 'en-US' },
  { code: 'ja', name: '日本語', tag: 'ja-JP' },
  { code: 'zh', name: '中文', tag: 'zh-CN' },
  { code: 'zh-hant', name: '繁體中文', tag: 'zh-TW' },
  { code: 'de', name: 'Deutsch', tag: 'de-DE' },
  { code: 'es', name: 'Español', tag: 'es-ES' },
  { code: 'fr', name: 'Français', tag: 'fr-FR' },
  { code: 'it', name: 'Italiano', tag: 'it-IT' },
  { code: 'pt', name: 'Português (Brasil)', tag: 'pt-BR' },
  { code: 'ru', name: 'Русский', tag: 'ru-RU' },
  { code: 'nl', name: 'Nederlands', tag: 'nl-NL' },
  { code: 'pl', name: 'Polski', tag: 'pl-PL' },
  { code: 'uk', name: 'Українська', tag: 'uk-UA' },
  { code: 'tr', name: 'Türkçe', tag: 'tr-TR' },
  { code: 'cs', name: 'Čeština', tag: 'cs-CZ' },
  { code: 'sv', name: 'Svenska', tag: 'sv-SE' },
  { code: 'da', name: 'Dansk', tag: 'da-DK' },
  { code: 'nb', name: 'Norsk bokmål', tag: 'nb-NO' },
  { code: 'fi', name: 'Suomi', tag: 'fi-FI' },
  { code: 'hu', name: 'Magyar', tag: 'hu-HU' },
  { code: 'ro', name: 'Română', tag: 'ro-RO' },
  { code: 'el', name: 'Ελληνικά', tag: 'el-GR' },
  { code: 'vi', name: 'Tiếng Việt', tag: 'vi-VN' },
  { code: 'id', name: 'Bahasa Indonesia', tag: 'id-ID' },
] as const;

export type Lang = typeof LANGUAGES[number]['code'];
export const LANG_CODES = LANGUAGES.map((one) => one.code) as readonly Lang[];
/** 고른 언어(코드 또는 auto)를 담는 쿠키 — HttpOnly 가 아니다(화면이 바꾼다). */
export const LANG_COOKIE = 'tastegeo_admin_lang';

export function isLang(value: unknown): value is Lang {
  return typeof value === 'string' && (LANG_CODES as readonly string[]).includes(value);
}

export function languageTag(lang: Lang): string {
  return LANGUAGES.find((one) => one.code === lang)?.tag ?? 'ko-KR';
}

/** 브라우저 언어 하나를 우리 코드로 — zh-TW · zh-HK · zh-Hant 는 번체, no · nn 은 nb. 없으면 null. */
export function matchTag(tag: string): Lang | null {
  const lower = tag.trim().toLowerCase();
  if (!lower) return null;
  if (lower.startsWith('zh')) return /hant|-tw|-hk|-mo/.test(lower) ? 'zh-hant' : 'zh';
  const base = lower.split('-')[0];
  if (base === 'no' || base === 'nn') return 'nb';
  return isLang(base) ? base : null;
}

/** Accept-Language 에서 가장 앞선 맞는 언어. 아무것도 안 맞으면 영어(TASTEFILES 와 같다). */
export function matchAcceptLanguage(header: string | null | undefined): Lang {
  const ranked = (header ?? '').split(',').map((part, index) => {
    const [tag, ...params] = part.split(';');
    const q = Number(params.find((one) => one.trim().startsWith('q='))?.trim().slice(2) ?? '1');
    return { tag: tag.trim(), q: Number.isFinite(q) ? q : 0, index };
  }).filter((one) => one.tag && one.q > 0).sort((a, b) => b.q - a.q || a.index - b.index);
  for (const one of ranked) {
    const lang = matchTag(one.tag);
    if (lang) return lang;
  }
  return ranked.length ? 'en' : 'ko';
}

/** 쿠키 값(코드 · auto · 없음)과 Accept-Language 로 언어를 정한다. */
export function resolveLang(cookie: string | null | undefined, acceptLanguage: string | null | undefined): Lang {
  return isLang(cookie) ? cookie : matchAcceptLanguage(acceptLanguage);
}
