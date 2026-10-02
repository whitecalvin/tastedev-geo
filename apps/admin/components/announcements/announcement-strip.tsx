"use client";

// 앱 안 공지 띠(규격 2-13, 홈페이지 style=banner) — 화면 머리글(topbar) 바로 아래 전체 폭, 홈페이지 머리글 아래 띠처럼
// 150ms 로 내려온다. TASTEGEO 관리자 앱은 무대(본문) 맨 위에 둔다(components/admin-shell.tsx).
// 고르기는 공통 모듈의 `routeAnnouncements`(띠는 긴급 → 업데이트 → 안내로 3건, 닫은 것 · 이번 실행에서 닫은 것은 빼고
// 빈자리를 채우지 않음), 그리기 · 차례("1/3 ‹ ›")는 공통 띠가 한다. 긴급도 ✕ 가 있고 이번 실행(탭)에서만 닫힌다.
// 이미지가 있으면 아이콘 자리에 작은 그림, "이미지만" 이면 그림만(앱 서버가 대신 받은 주소).
// 보일 공지가 없으면 아무것도 그리지 않아 화면 배치가 그대로다.

import { useMemo, type MouseEvent } from "react";

import { noteDismissed, openedMoreInfo, sessionStore, useAnnouncements } from "@/components/announcements/announcement-store";
import { CLOSED_KEY, SEEN_KEY, announcementImageSrc } from "@/lib/announcement-memory";
import { routeAnnouncements, type BarColors } from "@/lib/tastedev-announcements/announcements";
import { AnnouncementBar } from "@/lib/tastedev-announcements/announcements-view";

// 홈페이지 공지 색 대응(규격 2-13): 안내 accent · 업데이트 success · 긴급 danger, 옅은 바탕은 면에 10%, 테두리는 26%.
const soft = (ink: string) => `color-mix(in srgb, ${ink} 10%, var(--bg))`;
const line = (ink: string) => `color-mix(in srgb, ${ink} 26%, var(--line))`;

export const ANNOUNCEMENT_COLORS: BarColors = {
  urgentBackground: soft("var(--bad)"),
  urgentLine: line("var(--bad)"),
  urgentIcon: "var(--bad)",
  updateBackground: soft("var(--good)"),
  updateLine: line("var(--good)"),
  updateIcon: "var(--good)",
  infoBackground: soft("var(--accent)"),
  infoLine: line("var(--accent)"),
  infoIcon: "var(--accent)",
  text: "var(--ink)",
  muted: "var(--muted)",
  link: "var(--accent)",
  hover: "color-mix(in srgb, var(--ink) 8%, transparent)",
};

export function AnnouncementStrip({ className = "" }: { className?: string }) {
  const { enabled, items, seen, closed, snoozed, revision } = useAnnouncements();
  const top = useMemo(() => routeAnnouncements(items, { dismissed: seen, closed, snoozed }).top, [items, seen, closed, snoozed]);
  if (!enabled || top.length === 0) return null;

  // "자세히 보기"(그림 링크 포함)는 공통 띠 안의 링크라 여기서 받아 읽음 · 다시 띄우지 않음으로 적는다(링크는 그대로 새 창으로 열린다).
  const onClick = (event: MouseEvent<HTMLDivElement>) => {
    const link = event.target instanceof Element ? event.target.closest<HTMLAnchorElement>('a[data-announcement="more-info"]') : null;
    if (!link) return;
    const level = link.closest("[data-announcement-level]")?.getAttribute("data-announcement-level");
    const href = link.getAttribute("href");
    const item = top.find((one) => one.url === href && one.level === level);
    if (item) setTimeout(() => openedMoreInfo(item, "top"), 0);
  };

  return (
    <div className={`tg-announcement-strip${className ? ` ${className}` : ""}`} onClick={onClick}>
      <AnnouncementBar
        key={revision}
        items={top}
        colors={ANNOUNCEMENT_COLORS}
        storageKey={SEEN_KEY}
        initialSeen={seen}
        session={{ store: sessionStore(), key: CLOSED_KEY }}
        imageSrc={announcementImageSrc}
        onDismiss={(_id, nextSeen, nextClosed) => noteDismissed(nextSeen, nextClosed)}
      />
    </div>
  );
}
