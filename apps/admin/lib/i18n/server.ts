import 'server-only';
import { cookies, headers } from 'next/headers';
import { createTranslator, type Catalog, type Translate } from './format';
import { isLang, LANG_COOKIE, resolveLang, type Lang } from './languages';
import { osLanguage } from './os-language';
import en from './messages/en.json';
import ja from './messages/ja.json';
import zh from './messages/zh.json';
import zh_hant from './messages/zh-hant.json';
import de from './messages/de.json';
import es from './messages/es.json';
import fr from './messages/fr.json';
import it from './messages/it.json';
import pt from './messages/pt.json';
import ru from './messages/ru.json';
import nl from './messages/nl.json';
import pl from './messages/pl.json';
import uk from './messages/uk.json';
import tr from './messages/tr.json';
import cs from './messages/cs.json';
import sv from './messages/sv.json';
import da from './messages/da.json';
import nb from './messages/nb.json';
import fi from './messages/fi.json';
import hu from './messages/hu.json';
import ro from './messages/ro.json';
import el from './messages/el.json';
import vi from './messages/vi.json';
import id from './messages/id.json';

// 서버 쪽 번역 — 서버 컴포넌트는 getT(), API 처리기는 translatorFor(request). 언어는 쿠키(tastegeo_admin_lang),
// 없으면 이 장비의 운영체제 언어(lib/i18n/os-language.ts), 그것도 없으면 Accept-Language.

const CATALOGS: Record<Exclude<Lang, 'ko'>, Catalog> = { en, ja, zh, 'zh-hant': zh_hant, de, es, fr, it, pt, ru, nl, pl, uk, tr, cs, sv, da, nb, fi, hu, ro, el, vi, id };

export function catalogFor(lang: Lang): Catalog | null {
  return lang === 'ko' ? null : CATALOGS[lang];
}

export async function getLang(): Promise<Lang> {
  try {
    const [jar, list] = await Promise.all([cookies(), headers()]);
    return resolveLang(jar.get(LANG_COOKIE)?.value, list.get('accept-language'), osLanguage());
  } catch {
    return 'ko';
  }
}

/** 사용자가 쿠키로 언어를 골랐는가. */
export async function langChosen(): Promise<boolean> {
  try { return isLang((await cookies()).get(LANG_COOKIE)?.value); } catch { return false; }
}

export async function getT(): Promise<Translate> {
  const lang = await getLang();
  return createTranslator(lang, catalogFor(lang));
}

function cookieValue(header: string | null, name: string): string | null {
  for (const part of (header ?? '').split(';')) {
    const [key, ...rest] = part.trim().split('=');
    if (key === name) return decodeURIComponent(rest.join('='));
  }
  return null;
}

/** API 처리기 — 요청의 쿠키 · 운영체제 언어 · Accept-Language 로(동기). */
export function langOf(request: Request): Lang {
  return resolveLang(cookieValue(request.headers.get('cookie'), LANG_COOKIE), request.headers.get('accept-language'), osLanguage());
}

export function translatorFor(request: Request): Translate {
  const lang = langOf(request);
  return createTranslator(lang, catalogFor(lang));
}
