// 앱 안 공지(규격 2-13)의 브라우저 쪽 저장소 — 띠 · 종 · 공지사항 목록 · 토스트 · 팝업 · 아래 띠가 같은 상태를 본다.
//
// 가져오기는 로그인한 화면의 루트 레이아웃에 놓인 `AnnouncementFeed` 하나만 한다(켤 때 한 번, 그 뒤 30분마다, 한 번도
// 받지 못하고 실패했으면 5분마다 다시). /api/announcements 는 앱 서버가 tastedev.net 에 대신 묻고 5분 캐시한다.
// 피드가 없으면(로그인 전 · 컴포넌트 시험) 저장소는 꺼진 채라 아무것도 그리지 않는다.
// 서버가 `disabled: true`(TASTEGEO_ANNOUNCEMENTS=0)를 주거나 사용자가 "앱 안 공지 받기" 를 끄면 요청하지 않고 모두 숨긴다.
//
// 기억(공통 모듈 `NoticeMemory`, 데스크톱 규칙): 닫은 · 자세히 본 공지(seen) · 읽은 공지(read) · 팝업 오늘 하루 보지 않기
// (snoozed)는 localStorage, 이번 실행에서 닫은 것(closed — 긴급 ✕ · 팝업 "닫기")은 sessionStorage(탭을 닫으면 잊음).

import { useSyncExternalStore } from "react";

import { CLOSED_KEY, READ_KEY, SEEN_KEY, SNOOZE_KEY, forgetDismissed, markAllRead } from "@/lib/announcement-memory";
import { announcementsWanted, subscribeAnnouncementPreference } from "@/lib/announcement-preference";
import {
  applyNoticeAction,
  localDate,
  normalizeSeen,
  parseAnnouncements,
  readSeen,
  readSnoozed,
  writeSeen,
  writeSnoozed,
  type Announcement,
  type NoticeAction,
  type NoticePlace,
} from "@/lib/tastedev-announcements/announcements";

export const REFRESH_MS = 30 * 60 * 1000;
export const FAIL_RETRY_MS = 5 * 60 * 1000;

export type AnnouncementState = {
  /** 피드가 돌고 서버 · 사용자가 끄지 않았는지 — 거짓이면 띠 · 종 · 목록 · 겹쳐 뜨는 공지 모두 없음. */
  enabled: boolean;
  status: "idle" | "loading" | "ready" | "failed";
  /** 한 번이라도 받았는지(목록의 "받아 오지 못했습니다" 는 한 번도 못 받았을 때만). */
  loaded: boolean;
  items: Announcement[];
  /** 닫았거나 자세히 본 공지(오래 기억). */
  seen: string[];
  read: string[];
  /** 팝업 오늘 하루 보지 않기(`"YYYY-MM-DD id"`). */
  snoozed: string[];
  /** 이번 실행(브라우저 세션)에서 닫은 것. */
  closed: string[];
  /** 띠를 새로 그릴 때마다 늘린다(다시 띠에 보이기 · 자세히 보기로 닫은 목록이 바뀐 때). */
  revision: number;
};

const INITIAL: AnnouncementState = { enabled: false, status: "idle", loaded: false, items: [], seen: [], read: [], snoozed: [], closed: [], revision: 0 };

let state: AnnouncementState = INITIAL;
const listeners = new Set<() => void>();

function set(next: Partial<AnnouncementState>): void {
  state = { ...state, ...next };
  for (const listen of listeners) listen();
}

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

/** 이번 실행 기억을 둘 곳(sessionStorage). 쓸 수 없으면 null — 화면 안에서만 기억한다. */
export function sessionStore(): Storage | null {
  try {
    return window.sessionStorage;
  } catch {
    return null;
  }
}

function subscribe(listen: () => void): () => void {
  listeners.add(listen);
  return () => listeners.delete(listen);
}

export function useAnnouncements(): AnnouncementState {
  return useSyncExternalStore(subscribe, () => state, () => INITIAL);
}

export function announcementState(): AnnouncementState {
  return state;
}

// ───────────────────────────── 가져오기 ─────────────────────────────

let running = 0;
let serverDisabled = false;
let timer: ReturnType<typeof setTimeout> | null = null;
let asking: Promise<void> | null = null;
let stopPreference: (() => void) | null = null;

function active(): boolean {
  return running > 0 && !serverDisabled && announcementsWanted();
}

function schedule(): void {
  if (timer) clearTimeout(timer);
  timer = active() ? setTimeout(() => void refreshAnnouncements(), state.loaded ? REFRESH_MS : FAIL_RETRY_MS) : null;
}

/** 지금 한 번 받는다(목록의 "다시 받기"도 이것). 실패는 조용히 — 앞에 받은 목록은 그대로. 꺼져 있으면 부르지 않는다. */
export function refreshAnnouncements(): Promise<void> {
  if (!announcementsWanted()) return Promise.resolve();
  if (asking) return asking;
  set({ status: "loading" });
  asking = (async () => {
    try {
      const answer = await fetch("/api/announcements", { cache: "no-store" });
      if (!answer.ok) throw new Error(String(answer.status));
      const said: unknown = await answer.json();
      if (typeof said === "object" && said !== null && (said as { disabled?: unknown }).disabled === true) {
        serverDisabled = true;
        set({ enabled: false, status: "ready", loaded: true, items: [] });
      } else {
        serverDisabled = false;
        set({ enabled: active(), status: "ready", loaded: true, items: parseAnnouncements(said) });
      }
    } catch {
      set({ status: "failed" });
    } finally {
      asking = null;
      schedule();
    }
  })();
  return asking;
}

/** 설정("앱 안 공지 받기")에 맞춘다 — 켜면 기억을 읽고 곧바로 한 번 받고, 끄면 요청 · 일정을 멈추고 숨긴다. */
function applyPreference(): void {
  if (running === 0) return;
  if (!announcementsWanted()) {
    if (timer) clearTimeout(timer);
    timer = null;
    set({ enabled: false });
    return;
  }
  if (state.enabled) return;
  const local = storage();
  set({
    enabled: !serverDisabled,
    seen: readSeen(local, SEEN_KEY),
    read: readSeen(local, READ_KEY),
    snoozed: readSnoozed(local, SNOOZE_KEY, localDate()),
    closed: readSeen(sessionStore(), CLOSED_KEY),
  });
  void refreshAnnouncements();
}

/** 피드를 켠다(루트 레이아웃의 `AnnouncementFeed`). 돌려준 함수로 끈다. */
export function startAnnouncementFeed(): () => void {
  running += 1;
  if (running === 1) {
    serverDisabled = false;
    stopPreference = subscribeAnnouncementPreference(applyPreference);
    applyPreference();
  }
  return () => {
    running = Math.max(0, running - 1);
    if (running === 0) {
      if (timer) clearTimeout(timer);
      timer = null;
      stopPreference?.();
      stopPreference = null;
      set({ enabled: false });
    }
  };
}

// ───────────────────────────── 누름 ─────────────────────────────

/** 띠의 ✕ — 공통 띠가 이미 localStorage · sessionStorage 에 적었으므로 상태만 맞춘다. */
export function noteDismissed(seen: readonly string[], closed: readonly string[] = state.closed): void {
  set({ seen: normalizeSeen([...seen]), closed: normalizeSeen([...closed]) });
}

/** 공지에 한 동작(데스크톱 `apply_action` — 공통 모듈 `applyNoticeAction`)을 기억에 옮기고 저장한다. */
export function noticeAction(item: Announcement, place: NoticePlace, action: NoticeAction): void {
  const next = applyNoticeAction(item, place, action, { dismissed: state.seen, read: state.read, snoozed: state.snoozed, closed: state.closed }, localDate());
  const local = storage();
  if (next.changed) {
    writeSeen(local, SEEN_KEY, next.dismissed);
    writeSeen(local, READ_KEY, next.read);
    writeSnoozed(local, SNOOZE_KEY, next.snoozed);
  }
  writeSeen(sessionStore(), CLOSED_KEY, next.closed);
  set({ seen: next.dismissed, read: next.read, snoozed: next.snoozed, closed: next.closed, revision: state.revision + 1 });
}

/** "자세히 보기"(띠 · 목록) — 읽음, 그리고 다시 띄우지 않는다(긴급도 — 데스크톱 규칙). */
export function openedMoreInfo(item: Announcement, place: NoticePlace = "top"): void {
  noticeAction(item, place, "follow");
}

/** 공지사항 목록을 열었거나 열려 있는 동안 받은 것 — 모두 읽음. */
export function markAnnouncementsRead(): void {
  const read = markAllRead(state.read, state.items);
  if (read.length === state.read.length && read.every((one, at) => one === state.read[at])) return;
  writeSeen(storage(), READ_KEY, read);
  set({ read });
}

/** "다시 띠에 보이기" — 닫은 목록에서 빼고 이번 실행에서도 다시 띄운다. */
export function reshowAnnouncement(id: string): void {
  const seen = forgetDismissed(state.seen, id);
  const closed = forgetDismissed(state.closed, id);
  writeSeen(storage(), SEEN_KEY, seen);
  writeSeen(sessionStore(), CLOSED_KEY, closed);
  set({ seen, closed, revision: state.revision + 1 });
}

/** 시험용 — 처음 상태로. */
export function resetAnnouncementsForTest(): void {
  if (timer) clearTimeout(timer);
  timer = null;
  running = 0;
  serverDisabled = false;
  asking = null;
  stopPreference?.();
  stopPreference = null;
  state = INITIAL;
  for (const listen of listeners) listen();
}
