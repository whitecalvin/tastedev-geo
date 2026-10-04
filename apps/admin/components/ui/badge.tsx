'use client';

import { useT } from '@/lib/i18n/client';

export type BadgeTone = "neutral" | "accent" | "ok" | "warning" | "danger";

const tones: Record<BadgeTone, string> = {
  neutral: "border-line text-muted",
  accent: "border-accent/50 bg-accent-soft text-accent-ink",
  ok: "border-ok/35 bg-ok-soft text-ok",
  warning: "border-warning/40 bg-warning-soft text-warning",
  danger: "border-danger/45 bg-danger-soft text-danger",
};

/** 상태 표지. 색만으로 상태를 전하지 않도록 글자를 항상 함께 쓴다. */
export function Badge({ tone = "neutral", children }: { tone?: BadgeTone; children: React.ReactNode }) {
  const t = useT();
  return <span className={`inline-flex items-center whitespace-nowrap rounded-sm border px-1.5 text-xs font-semibold leading-5 ${tones[tone]}`}>{typeof children === "string" ? t(children) : children}</span>;
}
