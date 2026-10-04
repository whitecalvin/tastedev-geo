'use client';

import { useT } from '@/lib/i18n/client';

// 글 속성은 화면 언어로 한 번 더 번역한다 — 화면 밖 모듈이 넘긴 한국어 원문(k · kf)도 여기서 바뀐다(이미 번역한 글은 그대로).
/**
 * 문서 머리. level 1은 한 화면의 제목(굵은 괘선으로 문서를 연다), level 2는 상위 레이아웃이 이미 h1을 가진
 * 하위 화면(예: 라이선스 상세)에서 쓴다. 한 화면에 h1은 하나다.
 *  - meta: 문서번호 줄(환경, 기준 시각 같은 짧은 사실)
 *  - approvals: 오른쪽 결재란(ApprovalBox)
 *  - children: 머리에 붙는 조치(내보내기 등)
 */
export function PageHeader({
  title,
  description,
  children,
  level = 1,
  meta,
  approvals,
  eyebrow,
  status,
}: {
  title: string;
  /** 제목 위의 작은 글씨(상위 모듈 이름). */
  eyebrow?: string;
  /** 제목 바로 옆에 붙는 상태 표지(Badge 들). */
  status?: React.ReactNode;
  description?: React.ReactNode;
  children?: React.ReactNode;
  level?: 1 | 2;
  meta?: { label: string; value: React.ReactNode }[];
  approvals?: React.ReactNode;
}) {
  const t = useT();
  const Heading = level === 1 ? "h1" : "h2";
  return (
    <header className={`flex flex-col gap-4 md:flex-row md:items-end md:justify-between ${level === 1 ? "border-b border-line pb-4" : "border-b border-line pb-3"}`}>
      <div className="min-w-0">
        {eyebrow ? <p className="mb-1 text-xs font-medium text-muted">{t(eyebrow)}</p> : null}
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <Heading className={level === 1 ? "text-[22px] font-bold leading-tight tracking-[-0.01em] text-balance lg:text-[19px]" : "text-lg font-bold leading-snug break-all lg:text-[17px]"}>{t(title)}</Heading>
          {status ? <div className="flex flex-wrap items-center gap-1.5">{status}</div> : null}
        </div>
        {description ? <p className="mt-1.5 max-w-[80ch] text-[13px] leading-relaxed text-muted text-pretty">{typeof description === "string" ? t(description) : description}</p> : null}
        {meta?.length ? (
          <dl className="mt-3 flex flex-wrap gap-x-5 gap-y-1 text-xs text-muted">
            {meta.map((item) => (
              <div key={item.label} className="flex gap-1.5">
                <dt>{item.label}</dt>
                <dd className="num font-semibold text-ink">{item.value}</dd>
              </div>
            ))}
          </dl>
        ) : null}
      </div>
      {children || approvals ? (
        <div className="flex flex-col gap-3 md:items-end">
          {children ? <div className="flex flex-wrap gap-2">{children}</div> : null}
          {approvals}
        </div>
      ) : null}
    </header>
  );
}
