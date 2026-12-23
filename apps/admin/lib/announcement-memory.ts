// 앱 안 공지(규격 2-13)의 TASTEGEO 쪽 셈 — 종 · 공지사항 목록 · 다시 띠에 보이기. 띠 자체와 닫은 공지 규칙은
// 공통 모듈(lib/tastedev-announcements, 한 글자도 고치지 않는 사본)이 정하고, 여기는 그 위에 얹는 것만 둔다.
//
// - 닫은 공지(seen): ✕ 한 안내 · 업데이트와 "자세히 보기" 를 누른 공지(긴급도, 최근 50). 긴급 ✕ 는 이번 실행에서만(closed).
// - 읽은 공지(read): 공지사항 목록을 열었거나 "자세히 보기" 를 누른 것(최근 50, 닫은 것과 따로).
// - 이번 실행에서 닫은 것(closed, sessionStorage) · 팝업 오늘 하루 보지 않기(snoozed, "YYYY-MM-DD id").
// - 안 읽음(종 점): 읽지 않았고 닫지도 않은 것. 긴급이 하나라도 있으면 점은 danger 색.

import { rememberDismissed, visibleAnnouncements, type Announcement } from "@/lib/tastedev-announcements/announcements";
import { k, kf } from '@/lib/i18n/format';

export const SEEN_KEY = "tastegeo.announcements.seen";
export const READ_KEY = "tastegeo.announcements.read";
export const SNOOZE_KEY = "tastegeo.announcements.snoozed";
/** sessionStorage 열쇠 — 이번 실행(탭)에서 닫은 것. */
export const CLOSED_KEY = "tastegeo.announcements.closed";

/** 닫았거나 자세히 본 공지인지(목록의 "닫음" 알약). */
export function isDismissed(item: Announcement, seen: readonly string[]): boolean {
  return seen.includes(item.id);
}

/**
 * 화면이 쓸 이미지 주소 — 앱 서버가 대신 받는다(/api/announcements/image). 이미지가 바뀌면 주소도 바뀌게
 * 원래 주소의 짧은 해시를 붙인다. 이미지가 없으면 null.
 */
export function announcementImageSrc(item: Pick<Announcement, "id" | "imageUrl">): string | null {
  if (!item.imageUrl) return null;
  let hash = 5381;
  for (const char of item.imageUrl) hash = ((hash * 33) ^ char.charCodeAt(0)) >>> 0;
  return `/api/announcements/image?id=${encodeURIComponent(item.id)}&v=${hash.toString(36)}`;
}

/** 공지사항 목록 차례: 받은 것 전부(닫은 것 포함), 긴급 → 업데이트 → 안내, 같은 등급은 서버 순서. */
export function listOrder(items: readonly Announcement[]): Announcement[] {
  return visibleAnnouncements(items, []);
}

/** 종 점에 셀 공지: 읽지 않았고 띠에서 닫지도 않은 것. */
export function unreadAnnouncements(items: readonly Announcement[], seen: readonly string[], read: readonly string[]): Announcement[] {
  return items.filter((one) => !read.includes(one.id) && !isDismissed(one, seen));
}

/** 받은 공지를 모두 읽음으로(최근 50). */
export function markAllRead(read: readonly string[], items: readonly Announcement[]): string[] {
  let next = [...read];
  for (const one of items) if (!next.includes(one.id)) next = rememberDismissed(next, one.id);
  return next;
}

/** "다시 띠에 보이기" — 닫은 목록에서 뺀다. */
export function forgetDismissed(seen: readonly string[], id: string): string[] {
  return seen.filter((one) => one !== id);
}

/** 종 이름(풍선 · 접근성). */
export function bellLabel(unread: number): string {
  return unread > 0 ? kf('공지사항 (안 읽음 {0}건)', unread) : k('공지사항');
}

function dateText(value: string | null): string | null {
  if (!value) return null;
  const at = new Date(value);
  if (Number.isNaN(at.getTime())) return null;
  const day = `${at.getFullYear()}. ${at.getMonth() + 1}. ${at.getDate()}.`;
  if (at.getHours() === 0 && at.getMinutes() === 0) return day;
  return `${day} ${String(at.getHours()).padStart(2, "0")}:${String(at.getMinutes()).padStart(2, "0")}`;
}

/** 기간 글(한국어, 지역 시각): "시작 ~ 끝", 한쪽만 있으면 "시작 ~" · "~ 끝", 둘 다 없으면 null. */
export function periodText(startsAt: string | null, endsAt: string | null): string | null {
  const start = dateText(startsAt);
  const end = dateText(endsAt);
  if (start && end) return `${start} ~ ${end}`;
  if (start) return `${start} ~`;
  if (end) return `~ ${end}`;
  return null;
}
