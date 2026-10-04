'use client';

import { useT } from '@/lib/i18n/client';

/**
 * 괘선 표. 넓은 표는 이 상자 안에서만 가로로 움직인다. 페이지 전체에는 가로 스크롤이 생기지 않는다.
 * 640px 미만에서는 행마다 "항목 | 값" 묶음으로 쌓는다(Td의 label이 항목 이름, globals.css .table-stack).
 * relative는 필수다. 없으면 안의 absolute 요소(sr-only 글자)가 상자 밖으로 빠져 페이지 폭을 늘린다.
 */
export function TableWrap({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div role="region" aria-label={label} tabIndex={0} className="table-stack relative overflow-x-auto">
      <table className="w-full border-collapse text-left text-sm sm:min-w-[40rem] lg:text-[13px]">{children}</table>
    </div>
  );
}

export function Th({ children, className = "" }: { children?: React.ReactNode; className?: string }) {
  const t = useT();
  return <th scope="col" className={`whitespace-nowrap border-b border-line bg-head px-3 py-2 text-xs font-medium text-muted lg:py-1.5 ${className}`}>{typeof children === "string" ? t(children) : children}</th>;
}

export function Td({ children, className = "", label, colSpan }: { children?: React.ReactNode; className?: string; /** 좁은 화면에서 값 앞에 붙는 항목 이름(보통 그 열의 머리칸). */ label?: string; colSpan?: number }) {
  return <td data-label={label} colSpan={colSpan} className={`border-b border-line px-3 py-2.5 align-middle lg:py-1.5 ${className}`}>{children}</td>;
}
