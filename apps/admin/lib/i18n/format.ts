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

export function createTranslator(lang: Lang, catalog: Catalog | null): Translate {
  return (source, ...args) => formatMessage((lang === 'ko' ? undefined : catalog?.[source]) ?? source, args, lang);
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
export function k<T extends string>(source: T): T {
  return source;
}
