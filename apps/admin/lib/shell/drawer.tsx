"use client";

// tastedev-etl packages/shell/src/drawer.tsx 를 옮겨 온 것(높이 열쇠만 이 앱 것으로).
// 서랍 틀 — 아래에 붙은 자리들의 줄과 몸. 몸(자식)은 부르는 쪽이 `which` 를 보고 그립니다.
// 줄의 위 테두리가 손잡이 — 끌면 서랍의 높이가 바뀌고 브라우저에 남습니다(두 번 누르면 처음 높이로).

import type { ReactNode } from "react";

import { useKeptSize } from "./sizing";
import { useT } from '@/lib/i18n/client';

/** 서랍의 처음 높이와 끌 수 있는 범위(px). */
export const DRAWER_HEIGHT = { start: 236, least: 120, most: 720 } as const;

export type DrawerTab = {
  key: string;
  label: string;
  /** 오른쪽에 작게 붙는 셈. 숫자든 「…」든. */
  badge?: ReactNode;
};

export function DrawerFrame({
  tabs,
  which,
  onWhich,
  shut,
  onToggle,
  aside,
  children,
}: {
  tabs: DrawerTab[];
  which: string;
  onWhich: (next: string) => void;
  shut: boolean;
  onToggle: () => void;
  /** 줄의 오른쪽에 — 고른 것의 이름 같은 것. */
  aside?: ReactNode;
  children?: ReactNode;
}) {
  const t = useT();
  const { size: height, handle } = useKeptSize("tastegeo-admin.drawer-height", DRAWER_HEIGHT, "y");
  return (
    <section className={shut ? "drawer shut" : "drawer"} style={shut ? undefined : { height }}>
      {shut ? null : (
        <div
          className="drawer-grip"
          role="separator"
          aria-orientation="horizontal"
          aria-label={t('서랍 높이')}
          aria-valuenow={height}
          aria-valuemin={DRAWER_HEIGHT.least}
          aria-valuemax={DRAWER_HEIGHT.most}
          title={t('끌어서 서랍의 높이를 바꿉니다 · 두 번 누르면 처음 높이')}
          {...handle}
        />
      )}
      <div className="bar">
        {tabs.map((tab) => (
          <button key={tab.key} type="button" className={which === tab.key ? "on" : ""} onClick={() => onWhich(tab.key)}>
            {tab.label}
            {tab.badge !== undefined && tab.badge !== null ? <span className="badge">{tab.badge}</span> : null}
          </button>
        ))}
        <span className="grow" />
        {aside}
        <button type="button" onClick={onToggle} aria-label={shut ? t('서랍 펴기') : t('서랍 접기')} style={{ marginLeft: 8 }}>
          {shut ? "▴" : "▾"}
        </button>
      </div>
      {shut ? null : children}
    </section>
  );
}
