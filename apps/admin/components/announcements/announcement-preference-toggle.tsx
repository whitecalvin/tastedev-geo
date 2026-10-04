"use client";

// "앱 안 공지 받기"(규격 2-13 설정, 기본 켬) — TASTEMAIL 은 사용자 설정 화면에 두지만 이 관리자 앱에는 사용자 설정 화면이
// 없어 셸 상태 줄(좁은 화면은 전체 메뉴)에 둔다. 끄면 /api/announcements 를 부르지 않고 띠 · 종 · 겹쳐 뜨는 공지를 모두 숨긴다.

import { useSyncExternalStore } from "react";

import { announcementsWanted, setAnnouncementsWanted, subscribeAnnouncementPreference } from "@/lib/announcement-preference";
import { useT } from '@/lib/i18n/client';

export function useAnnouncementsWanted(): boolean {
  return useSyncExternalStore(subscribeAnnouncementPreference, announcementsWanted, () => true);
}

export function AnnouncementPreferenceToggle({ className = "" }: { className?: string }) {
  const t = useT();
  const wanted = useAnnouncementsWanted();
  const label = wanted ? t('앱 안 공지 받는 중 — 누르면 끕니다') : t('앱 안 공지 꺼짐 — 누르면 켭니다');
  return (
    <button
      type="button"
      className={`tg-announcement-preference${className ? ` ${className}` : ""}`}
      role="switch"
      aria-checked={wanted}
      title={label}
      aria-label={label}
      onClick={() => {
        try {
          setAnnouncementsWanted(!wanted);
        } catch {
          // 이 브라우저가 저장을 막으면 바꾸지 못한다 — 그대로 둔다.
        }
      }}
    >
      {t('공지')} {wanted ? t('켬') : t('끔')}
    </button>
  );
}
