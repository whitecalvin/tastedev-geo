"use client";

// 앱 안 공지 피드(규격 2-13) — 로그인한 화면의 루트 레이아웃에 하나만 둔다. 그리는 것은 없고, 저장소의 가져오기를 켠다.

import { useEffect } from "react";

import { startAnnouncementFeed } from "@/components/announcements/announcement-store";

export function AnnouncementFeed() {
  useEffect(() => startAnnouncementFeed(), []);
  return null;
}
