'use client';

import { Moon, Sun } from 'lucide-react';
import { useTheme } from '@/lib/shell/rail';
import { useT } from '@/lib/i18n/client';

/**
 * 밝은 · 어두운 테마 단추 — 로그인 화면처럼 셸(레일 맨 아래 단추)이 없는 곳에 둔다.
 * 레일과 같은 열쇠(tastegeo-admin-theme)에 남기므로 로그인 뒤에도 같은 테마다.
 */
export function ThemeToggle({ className = '' }: { className?: string }) {
  const t = useT();
  const [theme, toggleTheme] = useTheme('tastegeo-admin-theme');
  const label = theme === 'light' ? t('어두운 테마로') : t('밝은 테마로');
  return (
    <button
      type="button"
      onClick={toggleTheme}
      aria-label={label}
      title={label}
      className={`grid size-9 shrink-0 place-items-center rounded-md border border-line text-muted transition-colors hover:border-muted hover:text-ink ${className}`}
    >
      {theme === 'light' ? <Moon size={16} aria-hidden="true" /> : <Sun size={16} aria-hidden="true" />}
    </button>
  );
}
