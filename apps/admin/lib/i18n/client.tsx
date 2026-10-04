'use client';

import { createContext, useContext, useMemo } from 'react';
import { createTranslator, type Catalog, type Translate } from './format';
import { languageTag, type Lang } from './languages';

// 화면 쪽 번역 — 루트 레이아웃이 고른 언어와 그 카탈로그 하나만 실어 보낸다(app/layout.tsx).
//   useT()   그리는 중에 쓰는 번역 함수
//   tr()     그리는 밖(누름 처리 · 비동기 · 화면 밖 도우미)에서 쓰는 번역 — 브라우저에서만 고른 언어, 서버 그리기에서는 원문

type Value = { lang: Lang; tag: string; t: Translate; chosen: boolean };

const korean: Value = { lang: 'ko', tag: 'ko-KR', t: createTranslator('ko', null), chosen: false };
const I18nContext = createContext<Value>(korean);

let browserValue: Value = korean;

/** chosen — 사용자가 언어를 골랐는가(아니면 브라우저 언어를 따른다). */
export function I18nProvider({ lang, catalog, chosen, children }: { lang: Lang; catalog: Catalog | null; chosen: boolean; children: React.ReactNode }) {
  const value = useMemo<Value>(() => ({ lang, tag: languageTag(lang), t: createTranslator(lang, catalog), chosen }), [lang, catalog, chosen]);
  // 브라우저에서는 그리는 밖의 번역(tr)도 같은 언어로. 서버 그리기는 요청마다 따로라 건드리지 않는다.
  // 그리는 중에 적는다 — 아이 컴포넌트의 효과가 부모의 효과보다 먼저 돌아 tr() 을 부를 수 있어서(효과에서 적으면 늦다).
  // eslint-disable-next-line react-hooks/globals -- 브라우저 하나에 언어 하나, 일부러 모듈 값을 바꾼다
  if (typeof window !== 'undefined') browserValue = value;
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useT(): Translate {
  return useContext(I18nContext).t;
}

/** 고른 언어와 Intl 태그(날짜 · 수 꼴). */
export function useLang(): { lang: Lang; tag: string; chosen: boolean } {
  const { lang, tag, chosen } = useContext(I18nContext);
  return { lang, tag, chosen };
}

export const tr: Translate = (source, ...args) => browserValue.t(source, ...args);

/** 그리는 밖에서 쓰는 Intl 태그. */
export function currentTag(): string {
  return browserValue.tag;
}
