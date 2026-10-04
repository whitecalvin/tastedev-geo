'use client';

import { useEffect, useRef } from 'react';
import { Check, Languages } from 'lucide-react';
import { LANG_COOKIE, LANGUAGES } from '@/lib/i18n/languages';
import { useLang, useT } from '@/lib/i18n/client';

/**
 * 화면 언어 고르기 — tastedev-web 머리줄의 언어 메뉴와 같은 꼴: 단추는 아이콘 · 국기 · 언어 코드, 펼치면 국기와 그 언어의
 * 이름 목록(지금 언어에 표시). 맨 위는 「운영체제 따라」(이 장비의 언어, 모르면 브라우저 언어). 고르면 쿠키(1년)를 적고 다시 그린다(서버 화면 · API 글도 그 언어로).
 * details/summary 라 키보드로 열고 닫히며, 바깥을 누르거나 Esc 로 닫는다.
 */
/** tall — 로그인 화면처럼 36px 단추(테마 단추)와 나란히 둘 때. */
export function LanguagePicker({ tall = false }: { tall?: boolean }) {
  const t = useT();
  const { lang, chosen } = useLang();
  const menu = useRef<HTMLDetailsElement>(null);
  const current = LANGUAGES.find((one) => one.code === lang) ?? LANGUAGES[0];

  useEffect(() => {
    const close = (event: Event) => {
      const element = menu.current;
      if (!element?.open) return;
      if (event instanceof KeyboardEvent ? event.key === 'Escape' : !element.contains(event.target as Node)) element.open = false;
    };
    document.addEventListener('pointerdown', close);
    document.addEventListener('keydown', close);
    return () => { document.removeEventListener('pointerdown', close); document.removeEventListener('keydown', close); };
  }, []);

  const choose = (value: string) => {
    document.cookie = value === 'auto'
      ? `${LANG_COOKIE}=; path=/; max-age=0; samesite=lax`
      : `${LANG_COOKIE}=${encodeURIComponent(value)}; path=/; max-age=31536000; samesite=lax`;
    window.location.reload();
  };
  const option = 'flex min-h-[34px] w-full items-center justify-between gap-2.5 rounded-md px-2.5 py-1.5 text-left text-[13px] text-[var(--ink-soft)] hover:bg-[var(--bg-row)] hover:text-ink';

  return (
    <details ref={menu} className="relative">
      <summary
        aria-label={`${t('화면 언어')}: ${current.name}`}
        title={t('화면 언어')}
        className={`flex ${tall ? 'h-9' : 'h-[30px]'} cursor-pointer list-none items-center gap-1.5 rounded-md px-2 text-[12.5px] font-bold tracking-[0.02em] text-[var(--ink-soft)] hover:bg-[var(--bg-row)] hover:text-ink [&::-webkit-details-marker]:hidden`}
      >
        <Languages size={15} aria-hidden="true" />
        <span className={`language-flag fi fi-${current.flag}`} aria-hidden="true" />
        <span>{current.code === 'zh-hant' ? '繁' : current.code.toUpperCase()}</span>
      </summary>
      <div role="menu" className="absolute right-0 top-[calc(100%+6px)] z-50 grid max-h-[min(70vh,32rem)] w-[13.5rem] gap-0.5 overflow-y-auto rounded-lg border border-line bg-surface p-1.5 shadow-lg">
        <button type="button" role="menuitemradio" aria-checked={!chosen} onClick={() => choose('auto')} className={option}>
          <span className="inline-flex items-center gap-2.5"><Languages size={15} aria-hidden="true" className="text-muted" />{t('운영체제 따라')}</span>
          {!chosen ? <Check size={15} aria-hidden="true" className="text-accent" /> : null}
        </button>
        {LANGUAGES.map((one) => {
          const selected = chosen && one.code === lang;
          return (
            <button key={one.code} type="button" role="menuitemradio" aria-checked={selected} lang={one.tag} onClick={() => choose(one.code)} className={`${option} ${selected ? 'font-semibold text-accent' : ''}`}>
              <span className="inline-flex items-center gap-2.5"><span className={`language-flag fi fi-${one.flag}`} aria-hidden="true" />{one.name}</span>
              {selected ? <Check size={15} aria-hidden="true" className="text-accent" /> : null}
            </button>
          );
        })}
      </div>
    </details>
  );
}
