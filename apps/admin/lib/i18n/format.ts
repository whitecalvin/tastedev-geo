import { languageTag, type Lang } from './languages';

// 번역 문자열 채우기 — 한국어 원문이 열쇠, 번역이 없으면 원문(그래서 한국어 화면은 카탈로그 없이 그대로).
//   {0} {1} …          자리 채우기(숫자는 그 언어의 자리 구분으로)
//   {n0:하나|여럿}      {0} 의 수에 따른 복수형 — 형태는 그 언어의 Intl.PluralRules 범주 순서(예: 영어 one|other,
//                      러시아어 one|few|many|other). 형태 안에서도 {0} 을 쓴다.
// 예) 원문 '레이어 {0}개' → 영어 '{n0:{0} layer|{0} layers}'.

export type Catalog = Readonly<Record<string, string>>;
export type Translate = (source: string, ...args: Array<string | number>) => string;

const categories = new Map<string, string[]>();

function pluralCategories(tag: string): string[] {
  let value = categories.get(tag);
  if (!value) {
    value = new Intl.PluralRules(tag).resolvedOptions().pluralCategories as string[];
    // CLDR 순서(zero one two few many other)로 맞춘다.
    const order = ['zero', 'one', 'two', 'few', 'many', 'other'];
    value = [...value].sort((a, b) => order.indexOf(a) - order.indexOf(b));
    categories.set(tag, value);
  }
  return value;
}

function fill(template: string, args: ReadonlyArray<string | number>, tag: string): string {
  return template.replace(/\{(\d+)\}/g, (whole, index: string) => {
    const value = args[Number(index)];
    if (value === undefined) return whole;
    return typeof value === 'number' ? value.toLocaleString(tag) : value;
  });
}

/** 한 문자열을 채운다 — 복수형을 먼저 고르고 자리를 채운다. */
export function formatMessage(template: string, args: ReadonlyArray<string | number>, lang: Lang): string {
  const tag = languageTag(lang);
  const chosen = template.replace(/\{n(\d+):((?:[^{}]|\{\d+\})*)\}/g, (_whole, index: string, forms: string) => {
    const value = Number(args[Number(index)]);
    const options = forms.split('|');
    if (!Number.isFinite(value)) return options[options.length - 1];
    const category = new Intl.PluralRules(tag).select(value);
    const position = pluralCategories(tag).indexOf(category);
    return options[position] ?? options[options.length - 1];
  });
  return fill(chosen, args, tag);
}

type Pattern = { template: string; regex: RegExp; order: number[] };
const patternCache = new WeakMap<object, Pattern[]>();

/** 카탈로그의 자리 있는 열쇠('연결은 {0}개까지…')를 이미 채운 한국어 문장에 맞춰 볼 정규식들. */
function patternsOf(catalog: Catalog): Pattern[] {
  let patterns = patternCache.get(catalog);
  if (!patterns) {
    patterns = Object.keys(catalog).filter((key) => /\{\d+\}/.test(key) && /[가-힣]{2}/.test(key.replace(/\{\d+\}/g, ''))).map((template) => {
      const order: number[] = [];
      const body = template.split(/(\{\d+\})/).map((part) => {
        const slot = /^\{(\d+)\}$/.exec(part);
        if (slot) { order.push(Number(slot[1])); return '([\\s\\S]+?)'; }
        return part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      }).join('');
      return { template, regex: new RegExp(`^${body}$`), order };
    }).sort((a, b) => b.template.length - a.template.length);
    patternCache.set(catalog, patterns);
  }
  return patterns;
}

export function createTranslator(lang: Lang, catalog: Catalog | null): Translate {
  const translate: Translate = (source, ...args) => {
    if (lang === 'ko' || !catalog) return formatMessage(source, args, lang);
    const direct = catalog[source];
    if (direct !== undefined) return formatMessage(direct, args, lang);
    // 화면 밖 모듈이 kf() 로 이미 채워 보낸 한국어 문장 — 열쇠 틀에 맞으면 틀을 번역하고 자리 값도 번역해 채운다.
    if (!args.length && /[가-힣]/.test(source)) {
      for (const pattern of patternsOf(catalog)) {
        const match = pattern.regex.exec(source);
        if (!match) continue;
        const values: string[] = [];
        pattern.order.forEach((slot, index) => { values[slot] = translate(match[index + 1]); });
        return formatMessage(catalog[pattern.template], values, lang);
      }
    }
    return formatMessage(source, args, lang);
  };
  return translate;
}

/**
 * 화면 밖 모듈의 자리 있는 문장 — 한국어로 곧바로 채워 돌려준다(그대로 보여도 맞다). 검사 스크립트가 틀을 열쇠로 모으고,
 * 그리는 곳 · API 응답의 t(문장) 이 틀에 맞춰 번역한다.
 */
export function kf(template: string, ...args: Array<string | number>): string {
  return formatMessage(template, args, 'ko');
}

/** 원문 · 번역의 자리 표시({0}, {n0:…})가 같은지 — 검사 스크립트와 시험이 쓴다. */
export function placeholders(text: string): string[] {
  const found = new Set<string>();
  for (const match of text.matchAll(/\{n?(\d+)(?::|\})/g)) found.add(match[1]);
  return [...found].sort();
}

/**
 * 번역 표시 — 화면 밖 표(라벨 · 까닭 글)에 둔 한국어 원문을 그대로 돌려준다. 검사 스크립트가 열쇠로 모으고,
 * 그리는 곳에서 t(값) 으로 바꾼다(gettext 의 N_ 와 같다).
 */
export function k(source: string): string {
  return source;
}
