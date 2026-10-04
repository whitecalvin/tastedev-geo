"use client";

// 왼쪽 레일 — 자리 단추들과 맨 아래의 테마 단추. 자리의 이름과 자국은 부르는 쪽이 줍니다.

import { Fragment, useEffect, useState, type ReactNode } from "react";
import { useT } from '@/lib/i18n/client';

export type RailItem<Key extends string = string> = { key: Key; label: string; icon: ReactNode };

/** 24×24 선 아이콘. `d` 는 SVG path 입니다. */
export function Icon({ d }: { d: string }) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
      <path d={d} />
    </svg>
  );
}

const SUN = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4";
const MOON = "M12 3a9 9 0 1 0 9 9c-5 0-9-4-9-9z";

/**
 * 밝은/어두운 테마. 브라우저에 남겨 다음에 켤 때도 같습니다. 기본은 어두운 쪽.
 * `<html data-theme="light|dark">` 로 적히고, 스타일은 그 이름의 빛깔만 바꿉니다.
 */
export function useTheme(key = "tastedev-shell-theme"): [string, () => void] {
  const [theme, setTheme] = useState("dark");
  useEffect(() => {
    let kept = "";
    try {
      kept = localStorage.getItem(key) ?? "";
    } catch {
      // 남긴 것이 없거나 읽지 못하면 어두운 쪽입니다.
    }
    if (kept === "light") queueMicrotask(() => setTheme("light"));
  }, [key]);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem(key, theme);
    } catch {
      // 남기지 못해도 이번 화면은 그대로 씁니다.
    }
  }, [key, theme]);
  return [theme, () => setTheme((before) => (before === "light" ? "dark" : "light"))];
}

export function Rail<Key extends string>({
  items,
  side,
  onSide,
  theme,
  onTheme,
  before,
  footer,
}: {
  items: RailItem<Key>[];
  side: Key;
  onSide: (next: Key) => void;
  theme?: string;
  onTheme?: () => void;
  /** 자리 단추 앞에 끼울 것(구분선 · 표지). 열쇠는 그 뒤에 올 자리. */
  before?: Partial<Record<Key, ReactNode>>;
  /** 맨 아래 테마 단추 위에 둘 것. */
  footer?: ReactNode;
}) {
  const t = useT();
  return (
    <nav className="rail" aria-label={t('자리')}>
      {items.map((item) => (
        <Fragment key={item.key}>
          {before?.[item.key] ?? null}
          <button type="button" className={side === item.key ? "on" : undefined} aria-label={item.label} title={item.label} onClick={() => onSide(item.key)}>
            {item.icon}
          </button>
        </Fragment>
      ))}
      <span className="grow" />
      {footer ?? null}
      {onTheme ? (
        <button type="button" aria-label={theme === "light" ? t('어두운 테마로') : t('밝은 테마로')} title={theme === "light" ? t('어두운 테마로') : t('밝은 테마로')} style={{ marginBottom: 8 }} onClick={onTheme}>
          <Icon d={theme === "light" ? MOON : SUN} />
        </button>
      ) : null}
    </nav>
  );
}
