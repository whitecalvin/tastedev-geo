'use client';

import { useLang, useT } from '@/lib/i18n/client';

/**
 * 장부 칸: 이름, 값, 비교 기간 값. Ledger 안에 나란히 놓여 괘선으로 이어진다(카드가 아니다).
 */
export function StatTile({ label, value, secondary, href, tone }: { label: string; value: number | string; secondary?: string; href?: string; /** 0이 아닐 때만 색을 든다. */ tone?: "danger" | "warning" }) {
  const t = useT();
  const { tag } = useLang();
  const shown = typeof value === "number" ? new Intl.NumberFormat(tag, { notation: value >= 10000 ? "compact" : "standard" }).format(value) : value;
  const alert = tone && typeof value === "number" && value > 0;
  const body = (
    <>
      <p className="text-xs font-medium text-muted">{t(label)}</p>
      <p className={`num mt-1.5 text-[22px] font-bold leading-none ${alert ? (tone === "danger" ? "text-danger" : "text-warning") : ""}`}>{shown}</p>
      {secondary ? <p className="mt-1.5 text-xs text-muted">{t(secondary)}</p> : null}
    </>
  );
  const className = "block h-full bg-surface px-4 py-3";
  return href ? <a href={href} className={`${className} transition-colors hover:bg-head`}>{body}</a> : <div className={className}>{body}</div>;
}

/** StatTile을 괘선 하나로 잇는 장부 줄. */
export function Ledger({ children, className = "grid-cols-2 md:grid-cols-3 xl:grid-cols-6" }: { children: React.ReactNode; className?: string }) {
  return <div className={`grid gap-px border border-line bg-line ${className}`}>{children}</div>;
}
