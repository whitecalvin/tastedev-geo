'use client';

import { Languages } from 'lucide-react';
import { LANG_COOKIE, LANGUAGES } from '@/lib/i18n/languages';
import { useLang, useT } from '@/lib/i18n/client';

/**
 * 화면 언어 고르기 — 25개 언어와 「브라우저 따라」. 고르면 쿠키(1년)를 적고 다시 그린다(서버 화면 · API 글도 그 언어로).
 */
export function LanguagePicker({ compact = false }: { compact?: boolean }) {
  const t = useT();
  const { lang, chosen } = useLang();
  const choose = (value: string) => {
    document.cookie = value === 'auto'
      ? `${LANG_COOKIE}=; path=/; max-age=0; samesite=lax`
      : `${LANG_COOKIE}=${encodeURIComponent(value)}; path=/; max-age=31536000; samesite=lax`;
    window.location.reload();
  };
  return (
    <label className={`inline-flex items-center gap-1 text-muted ${compact ? '' : 'text-[12.5px]'}`} title={t('화면 언어')}>
      <Languages size={15} aria-hidden="true" />
      <select
        value={chosen ? lang : 'auto'}
        onChange={(event) => choose(event.target.value)}
        aria-label={t('화면 언어')}
        className="h-[30px] max-w-[9.5rem] rounded-md border border-transparent bg-transparent pl-1 text-[12.5px] text-[var(--ink-soft)] hover:border-line focus:border-accent"
      >
        <option value="auto">{t('브라우저 따라')}</option>
        {LANGUAGES.map((one) => <option key={one.code} value={one.code}>{one.name}</option>)}
      </select>
    </label>
  );
}
