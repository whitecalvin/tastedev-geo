/**
 * 문서의 한 항(項). 상자 대신 제목 아래 먹색 괘선 한 줄로 나눈다.
 * min-w-0: 그리드·플렉스 안에서 넓은 표 때문에 항이 화면보다 넓어지지 않게 한다(표는 TableWrap 안에서만 움직인다).
 */
export function Section({ title, description, children, id, aside }: { title: string; description?: React.ReactNode; children: React.ReactNode; id?: string; aside?: React.ReactNode }) {
  const headingId = id ?? `section-${title.replace(/\s+/g, "-")}`;
  return (
    <section aria-labelledby={headingId} className="min-w-0">
      <div className="flex items-end justify-between gap-3 border-b border-line pb-1.5">
        <h2 id={headingId} className="text-[14px] font-semibold text-ink">{title}</h2>
        {aside ? <div className="text-xs text-muted">{aside}</div> : null}
      </div>
      {description ? <p className="mt-2 max-w-[80ch] text-xs leading-relaxed text-muted text-pretty">{description}</p> : null}
      <div className="pt-2">{children}</div>
    </section>
  );
}

export function EmptyState({ children }: { children: React.ReactNode }) {
  return <p className="py-3 text-sm text-muted">{children}</p>;
}
