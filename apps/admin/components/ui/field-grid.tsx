'use client';

import { useT } from '@/lib/i18n/client';

// 글 속성은 화면 언어로 한 번 더 번역한다 — 화면 밖 모듈이 넘긴 한국어 원문(k · kf)도 여기서 바뀐다(이미 번역한 글은 그대로).
/**
 * 항목|값 서식. 결재 문서의 기재란처럼 왼쪽에 항목 이름, 오른쪽에 값을 한 줄씩 괘선으로 나눈다.
 * 좁은 화면에서는 항목 이름이 값 위로 올라간다.
 */
export function FieldGrid({ children, label }: { children: React.ReactNode; label?: string }) {
  return <dl aria-label={label}>{children}</dl>;
}

export function Field({ label, children, wide = false }: { label: string; children: React.ReactNode; /** 긴 글(요약·메모)은 줄바꿈을 지킨다. */ wide?: boolean }) {
  const t = useT();
  return (
    <div className="grid gap-1 border-b border-line py-2 sm:grid-cols-[minmax(7rem,9.5rem)_minmax(0,1fr)] sm:gap-4">
      <dt className="pt-px text-[13px] text-muted">{t(label)}</dt>
      <dd className={`min-w-0 text-sm break-words ${wide ? "whitespace-pre-wrap leading-relaxed" : ""}`}>{children === "—" || children === "" || children === null ? <span className="text-muted">—</span> : children}</dd>
    </div>
  );
}
