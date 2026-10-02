// 앱 안 공지(규격 2-13) — 웹 제품(TASTEMAIL · TASTEETL)이 함께 쓰는 공통 모듈. 의존성 없이 React 19 만 씁니다.
//
// 기준 원본: sources/v1.0/tastedev-common/web-announcements/ — 각 앱에 **한 글자도 다르지 않게** 복사해 씁니다
// (check-shared.ps1 이 비교). 고칠 때는 기준을 고치고 사본을 맞춥니다.
//
// 서버 계약: resources/guides/announcements-app-api/README.md
//   GET https://tastedev.net/api/announcements?product=<제품>&locale=<언어>
//   → {"announcements":[{id, level, title, body, url, locale, startsAt, endsAt, style, imageUrl, imageOnly}]}
//
// 규칙은 데스크톱 공통 크레이트(tastedev-ui-kit announcements · notices)와 같습니다:
// - 요청 주소: 앱 언어 → API 언어(ko · en · de · es · fr · it · pt · ja · zh · zh-hant, 그 밖은 en). 제품 · 언어만 보냅니다.
// - 응답 읽기: 잘못된 JSON · 필드는 버리고, url 은 https:// 만, 같은 id 는 처음 것만, 최대 5건, 서버 순서 유지.
//   보이는 방식 style(banner · toast · popup · bottom, 모르는 값은 banner), 이미지 imageUrl(https:// 또는
//   /api/… 상대 → 요청 기준 주소의 https://호스트), imageOnly(이미지가 있을 때만 참 — 제목은 대체 글).
// - 닫은 공지: 최근 50개(오래된 것부터). 옛 띠(`visibleAnnouncements`)는 긴급을 닫은 목록에 있어도 보입니다.
// - 방식별 고르기(`routeAnnouncements`, 데스크톱 `notices::route` · 홈페이지 `splitSiteAnnouncements`): 위쪽 띠 · 토스트는
//   긴급 → 업데이트 → 안내로 3건, 팝업 · 아래 띠는 가장 최근에 시작한 1건 — 그중 닫았거나 자세히 본 것 · 이번 실행(세션)에서
//   닫은 것 · (팝업) 오늘 하루 보지 않기를 뺍니다. 뺀 자리를 다음 공지로 채우지 않습니다.
// - 누름(`applyNoticeAction`, 데스크톱 `notices::apply_action`): ✕ 는 안내 · 업데이트를 닫은 목록에, **긴급은 이번 실행(세션)에서만**
//   (팝업 "닫기"는 늘 이번 실행만), "자세히 보기"는 읽음 + 다시 띄우지 않음(긴급도, 팝업은 오늘 하루 보지 않기),
//   "오늘 하루 보지 않기"는 그날 지역 날짜까지. "이번 실행" 목록은 앱이 sessionStorage 같은 저장소를 넘겨 둡니다.
// - 이미지: 앱 서버가 받아(`fetchAnnouncementImage`, 2MB · png/jpeg/webp 바이트 확인) 화면에 넘깁니다.
// - 가져오기는 앱 서버(route handler)에서 합니다(브라우저가 tastedev.net 을 직접 부르지 않게, 5분 캐시).
//   실패는 조용히 "공지 없음". 오류 보고를 보내지 않습니다.
// - 띠(AnnouncementBar): 긴급 → 업데이트 → 안내, 한 번에 하나 · "1/3 ‹ ›", 제목 굵게 · 본문 줄바꿈(두 줄 뒤 접고
//   "더 보기"), "자세히 보기" 링크(새 창, 손가락 포인터는 링크만), 닫기 ✕(긴급은 없음), 150ms 로 열림(움직임 줄이기 존중).
//   색은 앱이 CSS 값(보통 var(--…))으로 넘깁니다. 고를 수 있는 것(넘기지 않으면 예전과 똑같이 그립니다):
//   `session`(긴급도 ✕ — 이번 실행에서만 닫힘), `imageSrc`(아이콘 자리 44×44 그림, imageOnly 면 그림만 · 링크는 그림 전체).
//
// 이 파일에는 "use client" 가 없습니다 — 서버 route 도 같은 파일의 함수를 씁니다. 띠를 그리는 앱 쪽 파일이
// "use client" 를 답니다.

import { createElement, useEffect, useLayoutEffect, useMemo, useState, type ReactElement } from "react";

/** 공지 API 기준 주소. */
export const API_URL = "https://tastedev.net/api/announcements";
/** 기준 주소를 바꾸는 환경 변수(시험 · 확인용). 앱 서버가 읽어 `requestUrl` 의 base 로 넘깁니다. */
export const URL_ENV = "TASTEDEV_ANNOUNCEMENTS_URL";
/** 한 번에 받는 최대 건수. */
export const MAX_ITEMS = 5;
/** 닫은 공지 id 를 기억하는 최대 개수. */
export const SEEN_MAX = 50;
/** id 최대 길이. */
export const ID_MAX = 128;
/** 서버 캐시(앱 서버가 한 번 받은 것을 이만큼 씁니다). */
export const CACHE_MS = 5 * 60 * 1000;
/** 요청 제한 시간. */
export const TIMEOUT_MS = 10_000;
/** API 가 받는 언어. */
export const API_LOCALES = ["ko", "en", "de", "es", "fr", "it", "pt", "ja", "zh", "zh-hant"] as const;
/** API 가 받는 제품 이름(데스크톱 다섯 + 웹 둘). */
export const PRODUCTS = ["tastefiles", "tastecad", "tasteftp", "tastessh", "tastezip", "tastemail", "tasteetl"] as const;

/** 띠 · 토스트에 한 번에 보이는 최대 건수(데스크톱 `TOP_MAX` · `TOAST_MAX`). */
export const TOP_MAX = 3;
export const TOAST_MAX = 3;
/** 공지 이미지 최대 크기(데스크톱 `IMAGE_MAX_BYTES`). */
export const IMAGE_MAX_BYTES = 2 * 1024 * 1024;
/** 보이는 방식(관리자 앱 "홈페이지 모양", tastedev-web 043 · 044). */
export const STYLES = ["banner", "toast", "popup", "bottom"] as const;

export type Level = "info" | "update" | "urgent";
export type Style = (typeof STYLES)[number];

export type Announcement = {
  id: string;
  level: Level;
  /** 한 줄(줄바꿈은 빈칸으로). */
  title: string;
  /** 글 그대로(줄바꿈 \n 유지, 비어 있을 수 있음). */
  body: string;
  /** "자세히 보기" 주소(https:// 만). */
  url: string | null;
  /** 서버가 실제로 고른 언어. */
  locale: string;
  startsAt: string | null;
  endsAt: string | null;
  /** 보이는 방식(모르는 값 · 없음은 banner). */
  style: Style;
  /** 공지 이미지(https:// 절대 주소, 없으면 null). */
  imageUrl: string | null;
  /** 제목 · 본문 대신 이미지만(이미지가 있을 때만 참, 제목은 대체 글). */
  imageOnly: boolean;
};

/** 보이는 차례(작을수록 먼저): 긴급 → 업데이트 → 안내. */
export function levelRank(level: Level): number {
  return level === "urgent" ? 0 : level === "update" ? 1 : 2;
}

/** 닫기 단추가 있는지(긴급은 없음). */
export function dismissible(level: Level): boolean {
  return level !== "urgent";
}

// ───────────────────────────── 요청 주소 ─────────────────────────────

/** 앱 언어 코드(ko · en · zh_hant · pt-BR …)를 API 언어로. 목록에 없으면 en. */
export function apiLocale(appLang: string): string {
  const code = appLang.trim().toLowerCase().replace(/_/g, "-");
  if (["zh-hant", "zh-tw", "zh-hk", "zh-mo", "zh-hant-tw", "zh-hant-hk"].includes(code)) return "zh-hant";
  if (["zh-hans", "zh-cn", "zh-sg", "zh-hans-cn"].includes(code)) return "zh";
  const primary = code.split("-")[0] ?? "";
  return (API_LOCALES as readonly string[]).includes(primary) ? primary : "en";
}

/** 요청 주소: `<기준>?product=<제품>&locale=<언어>`. 제품 이름은 소문자 영숫자만 남깁니다. */
export function requestUrl(product: string, appLang: string, base: string = API_URL): string {
  const name = product.replace(/[^0-9A-Za-z]/g, "").toLowerCase();
  const sep = base.includes("?") ? "&" : "?";
  return `${base}${sep}product=${name}&locale=${apiLocale(appLang)}`;
}

// ───────────────────────────── 응답 읽기 ─────────────────────────────

/** 제어 문자(U+0000 ~ U+001F, U+007F)인지. */
function isControl(char: string): boolean {
  const code = char.charCodeAt(0);
  return code < 0x20 || code === 0x7f;
}

function oneLine(text: string): string {
  return Array.from(text, (char) => (isControl(char) ? " " : char))
    .join("")
    .split(/\s+/)
    .filter(Boolean)
    .join(" ");
}

function cleanBody(text: string): string {
  const unified = text.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
  // 줄바꿈 · 탭 말고 제어 문자는 뺀다.
  const kept = Array.from(unified, (char) => (isControl(char) && char !== "\n" && char !== "\t" ? "" : char)).join("");
  return kept.replace(/\s+$/, "").replace(/^\n+/, "");
}

function cleanUrl(text: unknown): string | null {
  if (typeof text !== "string") return null;
  const url = text.trim();
  // 빈칸 · 제어 문자가 든 주소는 버린다.
  const ok = url.length > 8 && url.slice(0, 8).toLowerCase() === "https://" && !Array.from(url).some((char) => /\s/.test(char) || isControl(char));
  return ok ? url : null;
}

/** 보이는 방식: 아는 값만, 그 밖(없음 포함)은 banner. */
export function styleOf(value: unknown): Style {
  const text = typeof value === "string" ? value.trim().toLowerCase() : "";
  return (STYLES as readonly string[]).includes(text) ? (text as Style) : "banner";
}

/**
 * 이미지 주소: `https://…` 는 그대로(빈칸 · 제어 문자 없을 때), `/api/…` 같은 상대 경로는 기준 주소(`base`)의
 * `https://호스트[:포트]` 를 붙입니다(데스크톱 `resolve_image_url`). 기준이 https 가 아니거나 그 밖의 모양은 null.
 */
export function resolveImageUrl(raw: unknown, base: string = API_URL): string | null {
  if (typeof raw !== "string") return null;
  const text = raw.trim();
  if (!text || Array.from(text).some((char) => /\s/.test(char) || isControl(char))) return null;
  if (text.slice(0, 8).toLowerCase() === "https://") return cleanUrl(text);
  if (!text.startsWith("/") || text.startsWith("//")) return null;
  const root = base.trim();
  if (root.slice(0, 8).toLowerCase() !== "https://") return null;
  const host = root.slice(8).split(/[/?#]/)[0] ?? "";
  return host ? `https://${host}${text}` : null;
}

function parseOne(value: unknown, base: string): Announcement | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  const read = value as Record<string, unknown>;
  if (typeof read.id !== "string") return null;
  const id = read.id.trim();
  if (!id || id.length > ID_MAX || Array.from(id).some(isControl)) return null;
  if (typeof read.level !== "string") return null;
  const level = read.level.trim().toLowerCase();
  if (level !== "info" && level !== "update" && level !== "urgent") return null;
  if (typeof read.title !== "string") return null;
  const title = oneLine(read.title);
  if (!title) return null;
  let body = "";
  if (typeof read.body === "string") body = cleanBody(read.body);
  else if (read.body !== undefined && read.body !== null) return null;
  const locale = typeof read.locale === "string" && read.locale.trim() ? read.locale.trim() : "en";
  const imageUrl = resolveImageUrl(read.imageUrl, base);
  return {
    id,
    level,
    title,
    body,
    url: cleanUrl(read.url),
    locale,
    startsAt: typeof read.startsAt === "string" ? read.startsAt : null,
    endsAt: typeof read.endsAt === "string" ? read.endsAt : null,
    style: styleOf(read.style),
    imageUrl,
    imageOnly: imageUrl !== null && read.imageOnly === true,
  };
}

/**
 * 응답(JSON 을 읽은 값)을 공지 목록으로. 모양이 틀리면 빈 목록. `base` 는 요청한 기준 주소(상대 이미지 주소를 풀 때).
 */
export function parseAnnouncements(said: unknown, base: string = API_URL): Announcement[] {
  if (typeof said !== "object" || said === null) return [];
  const list = (said as { announcements?: unknown }).announcements;
  if (!Array.isArray(list)) return [];
  const out: Announcement[] = [];
  for (const value of list) {
    if (out.length >= MAX_ITEMS) break;
    const one = parseOne(value, base);
    if (one && !out.some((x) => x.id === one.id)) out.push(one);
  }
  return out;
}

/** 응답 글(문자열)을 공지 목록으로. JSON 이 아니면 빈 목록. */
export function parseAnnouncementsText(text: string, base: string = API_URL): Announcement[] {
  try {
    return parseAnnouncements(JSON.parse(text), base);
  } catch {
    return [];
  }
}

/** 긴급 → 업데이트 → 안내(같은 등급은 서버 순서). */
function byLevel(items: readonly Announcement[]): Announcement[] {
  return items
    .map((one, order) => ({ one, order }))
    .sort((a, b) => levelRank(a.one.level) - levelRank(b.one.level) || a.order - b.order)
    .map(({ one }) => one);
}

/**
 * 보일 공지(옛 띠 규칙): 닫은 것(긴급 말고)을 빼고 긴급 → 업데이트 → 안내(같은 등급은 서버 순서).
 * `closed`(이번 실행에서 닫은 것)를 넘기면 그것도 뺍니다 — 긴급도.
 */
export function visibleAnnouncements(items: readonly Announcement[], seen: readonly string[], closed: readonly string[] = []): Announcement[] {
  return byLevel(items.filter((one) => (!dismissible(one.level) || !seen.includes(one.id)) && !closed.includes(one.id)));
}

// ───────────────────────────── 방식별 고르기 · 누름 ─────────────────────────────

/** 공지 기억(데스크톱 `announcements::Memory` + 이번 실행에서 닫은 것). 모두 id 목록, 오래된 것부터. */
export type NoticeMemory = {
  /** 닫은 공지(✕, 긴급 말고)와 "자세히 보기"를 누른 공지 — 다시 띄우지 않습니다(브라우저에 오래). */
  dismissed: readonly string[];
  /** 읽은 공지(목록을 열었을 때 · "자세히 보기") — 종 점. */
  read: readonly string[];
  /** 팝업 "오늘 하루 보지 않기" — `"YYYY-MM-DD id"`(지역 날짜). */
  snoozed: readonly string[];
  /** 이번 실행(브라우저 세션)에서 닫은 것 — 긴급 ✕ · 팝업 "닫기" · 시간이 다 된 띠. */
  closed: readonly string[];
};

export const EMPTY_MEMORY: NoticeMemory = { dismissed: [], read: [], snoozed: [], closed: [] };

/** 방식별로 나눈 보일 공지. */
export type Routed = {
  /** 위쪽 띠(최대 3건, 긴급 → 업데이트 → 안내). */
  top: Announcement[];
  /** 토스트(최대 3건). */
  toasts: Announcement[];
  /** 팝업(가장 최근 시작 1건). */
  popup: Announcement | null;
  /** 아래 알림 띠(가장 최근 시작 1건). */
  bottom: Announcement | null;
};

/** 지역 날짜 `YYYY-MM-DD`(오늘 하루 보지 않기). */
export function localDate(at: Date = new Date()): string {
  return `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, "0")}-${String(at.getDate()).padStart(2, "0")}`;
}

/** 오늘 하루 보지 않기에 있는지. */
export function isSnoozed(snoozed: readonly string[], id: string, today: string): boolean {
  return snoozed.includes(`${today} ${id}`);
}

/** 오늘 하루 보지 않기에 더한다. 지난 날짜의 기억은 버린다(쌓이지 않게). */
export function snoozeToday(snoozed: readonly string[], id: string, today: string): string[] {
  const clean = id.trim();
  const kept = snoozed.filter((one) => typeof one === "string" && one.startsWith(`${today} `));
  if (!clean || clean.length > ID_MAX || Array.from(clean).some(isControl)) return kept;
  return [...kept.filter((one) => one !== `${today} ${clean}`), `${today} ${clean}`].slice(-SEEN_MAX);
}

function startsAtOf(item: Announcement): number {
  const at = item.startsAt ? Date.parse(item.startsAt) : Number.NaN;
  return Number.isNaN(at) ? Number.NEGATIVE_INFINITY : at;
}

/**
 * 보일 공지를 방식별로(데스크톱 `notices::route`): 먼저 방식마다 후보를 고르고 — 띠 · 토스트는 긴급 → 업데이트 → 안내로
 * 3건, 팝업 · 아래 띠는 가장 최근에 시작한 1건(같으면 서버 순서 앞) — 그중 닫았거나 자세히 본 것(긴급도)과 이번 실행에서
 * 닫은 것, 팝업은 오늘 하루 보지 않기를 뺍니다. 뺀 자리를 다음 공지로 채우지 않습니다.
 */
export function routeAnnouncements(items: readonly Announcement[], memory: Partial<NoticeMemory> = {}, today: string = localDate()): Routed {
  const dismissed = memory.dismissed ?? [];
  const closed = memory.closed ?? [];
  const snoozed = memory.snoozed ?? [];
  const hidden = (one: Announcement) => dismissed.includes(one.id) || closed.includes(one.id);
  const sorted = byLevel(items);
  const pick = (style: Style, count: number) => sorted.filter((one) => one.style === style).slice(0, count).filter((one) => !hidden(one));
  const latest = (style: Style): Announcement | null => {
    let best: Announcement | null = null;
    for (const one of items) {
      if (one.style !== style) continue;
      if (best === null || startsAtOf(one) > startsAtOf(best)) best = one;
    }
    return best;
  };
  const popup = latest("popup");
  const bottom = latest("bottom");
  return {
    top: pick("banner", TOP_MAX),
    toasts: pick("toast", TOAST_MAX),
    popup: popup && !hidden(popup) && !isSnoozed(snoozed, popup.id, today) ? popup : null,
    bottom: bottom && !hidden(bottom) ? bottom : null,
  };
}

/** 공지가 보이는 자리. */
export type NoticePlace = "top" | "toast" | "popup" | "bottom";
/** 공지에 한 동작: ✕(팝업은 "닫기" · Esc) · 자세히 보기 · 오늘 하루 보지 않기 · 시간 다 됨. */
export type NoticeAction = "close" | "follow" | "hideToday" | "expire";

/**
 * 동작을 기억에 옮긴다(데스크톱 `notices::apply_action`). 새 기억을 돌려주고, 브라우저에 오래 둘 것(dismissed · read ·
 * snoozed)이 바뀌었으면 `changed` 가 참입니다(closed 는 늘 더해짐 — 세션 저장소에 둡니다).
 * - ✕: 긴급은 이번 실행만, 그 밖은 dismissed(팝업 "닫기"는 늘 이번 실행만).
 * - 자세히 보기: read + dismissed(긴급도) — 팝업은 dismissed 대신 오늘 하루 보지 않기.
 * - 오늘 하루 보지 않기: snoozed(오늘). 시간 다 됨: 이번 실행만.
 */
export function applyNoticeAction(
  item: Announcement,
  place: NoticePlace,
  action: NoticeAction,
  memory: NoticeMemory,
  today: string = localDate(),
): { dismissed: string[]; read: string[]; snoozed: string[]; closed: string[]; changed: boolean } {
  const closed = rememberDismissed(memory.closed, item.id);
  let { dismissed, read, snoozed } = memory;
  const popup = place === "popup";
  if (action === "close" && !popup && dismissible(item.level)) dismissed = rememberDismissed(dismissed, item.id);
  if (action === "follow") {
    read = rememberDismissed(read, item.id);
    if (popup) snoozed = snoozeToday(snoozed, item.id, today);
    else dismissed = rememberDismissed(dismissed, item.id);
  }
  if (action === "hideToday") snoozed = snoozeToday(snoozed, item.id, today);
  const same = (a: readonly string[], b: readonly string[]) => a.length === b.length && a.every((one, at) => one === b[at]);
  const changed = !same(dismissed, memory.dismissed) || !same(read, memory.read) || !same(snoozed, memory.snoozed);
  return { dismissed: [...dismissed], read: [...read], snoozed: [...snoozed], closed, changed };
}

// ───────────────────────────── 닫은 공지 기억 ─────────────────────────────

/** 닫은 id 를 더한다(이미 있으면 가장 최근으로). 오래된 것부터, 최근 50개. */
export function rememberDismissed(seen: readonly string[], id: string): string[] {
  const clean = id.trim();
  if (!clean || clean.length > ID_MAX) return [...seen];
  const next = seen.filter((one) => one !== clean);
  next.push(clean);
  return next.slice(Math.max(0, next.length - SEEN_MAX));
}

/** 설정 · 저장소에서 읽은 목록을 다듬는다(빈 값 · 겹친 값 빼고 최근 50개). */
export function normalizeSeen(list: unknown): string[] {
  if (!Array.isArray(list)) return [];
  let out: string[] = [];
  for (const one of list) if (typeof one === "string") out = rememberDismissed(out, one);
  return out;
}

/** 저장소(localStorage 등)에서 닫은 목록을 읽는다. 실패는 빈 목록. */
export function readSeen(storage: Pick<Storage, "getItem"> | null | undefined, key: string): string[] {
  try {
    return normalizeSeen(JSON.parse(storage?.getItem(key) ?? "[]"));
  } catch {
    return [];
  }
}

/** 닫은 목록을 저장소에 적는다. 실패(사생활 모드 · 꽉 참)는 무시. */
export function writeSeen(storage: Pick<Storage, "setItem"> | null | undefined, key: string, seen: readonly string[]): void {
  try {
    storage?.setItem(key, JSON.stringify(normalizeSeen([...seen])));
  } catch {
    // 조용히.
  }
}

/** 오늘 하루 보지 않기 기억을 읽는다 — 오늘 것만 남깁니다. 실패는 빈 목록. */
export function readSnoozed(storage: Pick<Storage, "getItem"> | null | undefined, key: string, today: string = localDate()): string[] {
  try {
    const list: unknown = JSON.parse(storage?.getItem(key) ?? "[]");
    if (!Array.isArray(list)) return [];
    return list.filter((one): one is string => typeof one === "string" && one.startsWith(`${today} `) && one.length > today.length + 1).slice(-SEEN_MAX);
  } catch {
    return [];
  }
}

/** 오늘 하루 보지 않기 기억을 적는다. 실패는 무시. */
export function writeSnoozed(storage: Pick<Storage, "setItem"> | null | undefined, key: string, snoozed: readonly string[]): void {
  try {
    storage?.setItem(key, JSON.stringify(snoozed.slice(-SEEN_MAX)));
  } catch {
    // 조용히.
  }
}

/**
 * "이번 실행에서만 닫기"(긴급 ✕ 등)를 둘 곳 — 앱이 넘깁니다(보통 `window.sessionStorage`, 시험은 Map).
 * 저장소가 null 이면(쓸 수 없음) 화면 안에서만 기억합니다.
 */
export type SessionClose = {
  store: Pick<Storage, "getItem" | "setItem"> | null;
  key: string;
};

// ───────────────────────────── 가져오기(앱 서버) ─────────────────────────────

export type FetchOptions = {
  product: string;
  /** 앱 언어 코드. */
  lang: string;
  /** 앱의 기존 업데이트 · 판 확인과 같은 User-Agent(`<제품>/<판>`). 사용자 정보를 넣지 않습니다. */
  userAgent: string;
  /** 기준 주소(보통 `process.env[URL_ENV] || API_URL`). */
  base?: string;
  /** 시험용 fetch. */
  fetchImpl?: typeof fetch;
  timeoutMs?: number;
};

/** 공지를 받는다. 네트워크 오류 · 4xx · 5xx · 잘못된 JSON · 시간 초과는 모두 빈 목록(던지지 않음). */
export async function fetchAnnouncements(options: FetchOptions): Promise<Announcement[]> {
  const doFetch = options.fetchImpl ?? fetch;
  const url = requestUrl(options.product, options.lang, options.base || API_URL);
  try {
    const answer = await doFetch(url, {
      headers: { Accept: "application/json", "User-Agent": options.userAgent },
      signal: AbortSignal.timeout(options.timeoutMs ?? TIMEOUT_MS),
      cache: "no-store",
    });
    if (!answer.ok) return [];
    return parseAnnouncementsText(await answer.text(), options.base || API_URL);
  } catch {
    return [];
  }
}

export type ImageType = "image/png" | "image/jpeg" | "image/webp";

/** 이미지 형식을 바이트로 확인(데스크톱 `sniff_image`): png · jpeg · webp 만, 그 밖은 null. */
export function sniffImage(bytes: Uint8Array): ImageType | null {
  const at = (index: number) => bytes[index] ?? -1;
  if ([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a].every((value, index) => at(index) === value)) return "image/png";
  if (bytes.length > 3 && at(0) === 0xff && at(1) === 0xd8 && at(2) === 0xff) return "image/jpeg";
  const ascii = (from: number, to: number) => String.fromCharCode(...Array.from(bytes.subarray(from, to)));
  if (bytes.length >= 12 && ascii(0, 4) === "RIFF" && ascii(8, 12) === "WEBP") return "image/webp";
  return null;
}

export type ImageFetchOptions = {
  userAgent: string;
  fetchImpl?: typeof fetch;
  timeoutMs?: number;
};

/**
 * 공지 이미지를 받는다(앱 서버에서 — 브라우저가 tastedev.net 을 직접 부르지 않게). https:// 만, 2MB 까지,
 * png · jpeg · webp 바이트 확인. 실패 · 너무 큼 · 형식 틀림은 모두 null(글만 보입니다).
 */
export async function fetchAnnouncementImage(url: string, options: ImageFetchOptions): Promise<{ type: ImageType; bytes: Uint8Array } | null> {
  if (cleanUrl(url) === null) return null;
  const doFetch = options.fetchImpl ?? fetch;
  try {
    const answer = await doFetch(url, {
      headers: { Accept: "image/png, image/jpeg, image/webp", "User-Agent": options.userAgent },
      signal: AbortSignal.timeout(options.timeoutMs ?? TIMEOUT_MS),
      cache: "no-store",
    });
    if (!answer.ok) return null;
    const declared = Number(answer.headers?.get?.("content-length") ?? "");
    if (Number.isFinite(declared) && declared > IMAGE_MAX_BYTES) return null;
    let bytes: Uint8Array;
    const reader = answer.body?.getReader?.();
    if (reader) {
      const parts: Uint8Array[] = [];
      let size = 0;
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        size += value.byteLength;
        if (size > IMAGE_MAX_BYTES) {
          await reader.cancel().catch(() => undefined);
          return null;
        }
        parts.push(value);
      }
      bytes = new Uint8Array(size);
      let offset = 0;
      for (const part of parts) {
        bytes.set(part, offset);
        offset += part.byteLength;
      }
    } else {
      bytes = new Uint8Array(await answer.arrayBuffer());
      if (bytes.byteLength > IMAGE_MAX_BYTES) return null;
    }
    if (bytes.byteLength === 0) return null;
    const type = sniffImage(bytes);
    return type ? { type, bytes } : null;
  } catch {
    return null;
  }
}

/** 앱 서버의 5분 캐시(언어마다). `now` 는 시험용. */
export function announcementsCache(ttlMs: number = CACHE_MS) {
  const kept = new Map<string, { at: number; items: Announcement[] }>();
  return {
    async get(key: string, load: () => Promise<Announcement[]>, now: number = Date.now()): Promise<Announcement[]> {
      const hit = kept.get(key);
      if (hit && now - hit.at < ttlMs) return hit.items;
      const items = await load();
      kept.set(key, { at: now, items });
      return items;
    },
    clear(): void {
      kept.clear();
    },
  };
}

// ───────────────────────────── 띠 ─────────────────────────────

/** 띠 문구(앱이 번역해서 넘깁니다 — 원문은 데스크톱 다섯 제품과 같습니다). */
export type BarTexts = {
  moreInfo: string;
  showMore: string;
  showLess: string;
  dismiss: string;
  prev: string;
  next: string;
  urgent: string;
  update: string;
  info: string;
};

/** 한국어 원문(= 데스크톱 `tastedev_ui_kit::announcements::KO_TEXTS`). */
export const KO_TEXTS: BarTexts = {
  moreInfo: "자세히 보기",
  showMore: "더 보기",
  showLess: "간단히 보기",
  dismiss: "공지 닫기",
  prev: "이전 공지",
  next: "다음 공지",
  urgent: "긴급 공지",
  update: "업데이트 공지",
  info: "안내 공지",
};

export function levelName(texts: BarTexts, level: Level): string {
  return level === "urgent" ? texts.urgent : level === "update" ? texts.update : texts.info;
}

/** 띠 색(CSS 값 — 보통 앱 토큰 `var(--…)`). 규격 2-13: 긴급 danger 계열 · 업데이트 accent 계열 · 안내 중립. */
export type BarColors = {
  urgentBackground: string;
  urgentLine: string;
  urgentIcon: string;
  updateBackground: string;
  updateLine: string;
  updateIcon: string;
  infoBackground: string;
  infoLine: string;
  infoIcon: string;
  text: string;
  muted: string;
  link: string;
  /** 단추를 가리켰을 때 바탕. */
  hover: string;
};

/** 규격 1 토큰(밝게) 값 — 앱이 제 토큰을 넘기지 않을 때의 기본. */
export const DEFAULT_COLORS: BarColors = {
  urgentBackground: "#fbe9eb",
  urgentLine: "rgba(192, 36, 54, 0.55)",
  urgentIcon: "#c02436",
  updateBackground: "#dcebfb",
  updateLine: "rgba(20, 83, 158, 0.45)",
  updateIcon: "#14539e",
  infoBackground: "#f4f2fa",
  infoLine: "#e2ddee",
  infoIcon: "#5e5673",
  text: "#1e1830",
  muted: "#5e5673",
  link: "#14539e",
  hover: "rgba(0, 0, 0, 0.06)",
};

function colorsOf(colors: BarColors, level: Level): { background: string; line: string; icon: string } {
  if (level === "urgent") return { background: colors.urgentBackground, line: colors.urgentLine, icon: colors.urgentIcon };
  if (level === "update") return { background: colors.updateBackground, line: colors.updateLine, icon: colors.updateIcon };
  return { background: colors.infoBackground, line: colors.infoLine, icon: colors.infoIcon };
}

/** 본문이 두 줄을 넘길 것 같은지(그리기 전 어림 — 그린 뒤에는 실제 높이로 다시 잽니다). */
export function likelyLong(body: string): boolean {
  return body.split("\n").length > 2 || body.length > 180;
}

const h = createElement;

function levelIcon(level: Level, color: string): ReactElement {
  const common = { width: 16, height: 16, viewBox: "0 0 24 24", fill: "none", stroke: color, strokeWidth: 1.9, strokeLinecap: "round" as const, strokeLinejoin: "round" as const, "aria-hidden": true, focusable: "false" };
  if (level === "urgent") {
    return h("svg", common, h("path", { d: "M12 3 2.5 20h19L12 3Z" }), h("path", { d: "M12 10v4.5" }), h("path", { d: "M12 17.4v.1" }));
  }
  if (level === "update") {
    return h("svg", common, h("path", { d: "M12 4v11" }), h("path", { d: "m7 10.5 5 5 5-5" }), h("path", { d: "M5 20h14" }));
  }
  return h("svg", common, h("circle", { cx: 12, cy: 12, r: 9 }), h("path", { d: "M12 11v5.5" }), h("path", { d: "M12 7.6v.1" }));
}

function reducedMotion(): boolean {
  try {
    return typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  } catch {
    return false;
  }
}

// 서버에서 그릴 때는 useLayoutEffect 대신 useEffect(경고 없이).
const useIsoLayoutEffect = typeof window === "undefined" ? useEffect : useLayoutEffect;

export type AnnouncementBarProps = {
  /** 앱 서버에서 받은 공지(서버 순서). */
  items: readonly Announcement[];
  texts?: BarTexts;
  colors?: BarColors;
  /** 닫은 id 를 적을 localStorage 열쇠. */
  storageKey?: string;
  /** 처음 그릴 때의 닫은 목록(시험 · 서버 그리기). 브라우저에서는 곧 localStorage 값으로 바뀝니다. */
  initialSeen?: readonly string[];
  /**
   * 닫았을 때(앱이 따로 저장하고 싶을 때). `seen` 은 닫은 목록(오래 기억), `closed` 는 이번 실행에서 닫은 목록
   * (`session` 을 넘겼을 때만 늘어남).
   */
  onDismiss?: (id: string, seen: string[], closed: string[]) => void;
  /**
   * 넘기면 데스크톱 규칙: 긴급에도 ✕ 가 있고 이번 실행(세션)에서만 닫힙니다. 안내 · 업데이트 ✕ 는 예전처럼 닫은 목록에.
   * 넘기지 않으면 예전 띠(긴급은 닫을 수 없음).
   */
  session?: SessionClose;
  /**
   * 넘기면 그림을 보입니다(공지에 imageUrl 이 있을 때): 아이콘 자리 44×44, imageOnly 면 글 대신 그림만(제목은 대체 글,
   * 링크가 있으면 그림 전체가 링크). 앱 서버를 거친 주소를 돌려주면 됩니다. null 이면 그 공지는 글만. 못 불러오면 글만.
   */
  imageSrc?: (item: Announcement) => string | null;
  className?: string;
};

/** 공지 띠 — 앱 셸의 제목줄(헤더) 바로 아래 전체 폭에 둡니다. 보일 공지가 없으면 아무것도 그리지 않습니다. */
export function AnnouncementBar(props: AnnouncementBarProps): ReactElement | null {
  const texts = props.texts ?? KO_TEXTS;
  const colors = props.colors ?? DEFAULT_COLORS;
  const key = props.storageKey ?? "tastedev.announcements.seen";
  const [seen, setSeen] = useState<string[]>(() => normalizeSeen([...(props.initialSeen ?? [])]));
  const session = props.session;
  const sessionStore = session?.store ?? null;
  const sessionKey = session?.key ?? "";
  const [closed, setClosed] = useState<string[]>([]);
  const [broken, setBroken] = useState<string[]>([]);
  const [currentId, setCurrentId] = useState<string | null>(null);
  const [expanded, setExpanded] = useState(false);
  const [overflow, setOverflow] = useState<boolean | null>(null);
  const [opened, setOpened] = useState(false);
  const [bodyEl, setBodyEl] = useState<HTMLDivElement | null>(null);

  useEffect(() => {
    let local: Storage | null = null;
    try {
      local = window.localStorage;
    } catch {
      local = null;
    }
    const stored = readSeen(local, key);
    if (stored.length > 0) queueMicrotask(() => setSeen((before) => normalizeSeen([...before, ...stored])));
  }, [key]);

  useEffect(() => {
    if (!sessionKey) return;
    const stored = readSeen(sessionStore, sessionKey);
    if (stored.length > 0) queueMicrotask(() => setClosed((before) => normalizeSeen([...before, ...stored])));
  }, [sessionStore, sessionKey]);

  const visible = useMemo(() => visibleAnnouncements(props.items, seen, closed), [props.items, seen, closed]);
  const found = currentId === null ? -1 : visible.findIndex((one) => one.id === currentId);
  const index = found >= 0 ? found : 0;
  const item = visible[index] ?? null;

  useIsoLayoutEffect(() => {
    const el = bodyEl;
    if (!el || expanded) return;
    const measure = () => setOverflow(el.scrollHeight > el.clientHeight + 1);
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, [bodyEl, item?.id, item?.body, expanded]);

  useEffect(() => {
    if (!item) {
      queueMicrotask(() => setOpened(false));
      return;
    }
    if (reducedMotion()) {
      queueMicrotask(() => setOpened(true));
      return;
    }
    const frame = requestAnimationFrame(() => setOpened(true));
    return () => cancelAnimationFrame(frame);
  }, [item]);

  if (!item) return null;
  const count = visible.length;
  const tone = colorsOf(colors, item.level);
  const name = levelName(texts, item.level);
  const long = overflow ?? likelyLong(item.body);
  const showToggle = item.body !== "" && (expanded || long);

  const go = (to: number) => {
    const next = visible[to];
    if (!next) return;
    setCurrentId(next.id);
    setExpanded(false);
    setOverflow(null);
  };
  // 세션 저장소를 넘겼으면 긴급도 닫을 수 있다(이번 실행에서만).
  const canClose = session !== undefined || dismissible(item.level);
  const close = () => {
    if (!canClose) return;
    let nextSeen = seen;
    if (dismissible(item.level)) {
      nextSeen = rememberDismissed(seen, item.id);
      setSeen(nextSeen);
      let local: Storage | null = null;
      try {
        local = window.localStorage;
      } catch {
        local = null;
      }
      writeSeen(local, key, nextSeen);
    }
    let nextClosed = closed;
    if (session !== undefined) {
      nextClosed = rememberDismissed(closed, item.id);
      setClosed(nextClosed);
      writeSeen(sessionStore, sessionKey, nextClosed);
    }
    const after = visible[index + 1] ?? visible[index - 1] ?? null;
    setCurrentId(after ? after.id : null);
    setExpanded(false);
    setOverflow(null);
    props.onDismiss?.(item.id, nextSeen, nextClosed);
  };
  const src = props.imageSrc && item.imageUrl && !broken.includes(item.id) ? props.imageSrc(item) : null;
  const onlyImage = src !== null && item.imageOnly;
  const imageFailed = () => setBroken((before) => (before.includes(item.id) ? before : [...before, item.id]));

  const iconButton = (label: string, glyph: ReactElement, onClick: () => void, enabled: boolean, id: string) =>
    h(
      "button",
      {
        type: "button",
        "aria-label": label,
        title: label,
        disabled: !enabled,
        onClick,
        "data-announcement": id,
        style: {
          width: 28,
          height: 28,
          display: "inline-flex",
          alignItems: "center",
          justifyContent: "center",
          border: 0,
          borderRadius: 5,
          background: "transparent",
          color: enabled ? colors.muted : colors.muted,
          opacity: enabled ? 1 : 0.4,
          cursor: "default",
          padding: 0,
        },
        onMouseEnter: (event: { currentTarget: HTMLButtonElement }) => {
          if (enabled) event.currentTarget.style.background = colors.hover;
        },
        onMouseLeave: (event: { currentTarget: HTMLButtonElement }) => {
          event.currentTarget.style.background = "transparent";
        },
      },
      glyph,
    );
  const stroke = { fill: "none", stroke: "currentColor", strokeWidth: 1.9, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };
  const svg = (d: string) => h("svg", { width: 16, height: 16, viewBox: "0 0 24 24", "aria-hidden": true, focusable: "false", ...stroke }, h("path", { d }));
  const textButton = (label: string, onClick: () => void) =>
    h(
      "button",
      {
        type: "button",
        onClick,
        "aria-expanded": expanded,
        "data-announcement": "toggle",
        style: { border: 0, background: "transparent", padding: 0, color: colors.link, font: "inherit", fontSize: 12.5, cursor: "default", whiteSpace: "nowrap" },
      },
      label,
    );

  return h(
    "section",
    {
      role: "region",
      "aria-label": `${name}: ${item.title}`,
      "aria-live": item.level === "urgent" ? "assertive" : "polite",
      "data-announcement-level": item.level,
      className: props.className,
      style: {
        display: "grid",
        gridTemplateRows: opened ? "1fr" : "0fr",
        transition: reducedMotion() ? "none" : "grid-template-rows 150ms cubic-bezier(0.33, 1, 0.68, 1)",
        background: tone.background,
        borderBottom: `1px solid ${tone.line}`,
        boxShadow: item.level === "urgent" ? `inset 3px 0 0 ${tone.icon}` : undefined,
        color: colors.text,
      },
    },
    h(
      "div",
      { style: { overflow: "hidden", minHeight: 0 } },
      h(
        "div",
        { style: { display: "flex", alignItems: "flex-start", gap: 10, padding: "6px 14px" } },
        onlyImage
          ? null
          : src
            ? h("img", {
                src,
                alt: "",
                width: 44,
                height: 44,
                onError: imageFailed,
                "data-announcement": "image",
                style: { width: 44, height: 44, objectFit: "cover", borderRadius: 6, flexShrink: 0, display: "block" },
              })
            : h("span", { style: { display: "inline-flex", height: 28, alignItems: "center", flexShrink: 0 }, title: name }, levelIcon(item.level, tone.icon)),
        onlyImage
          ? h(
              "div",
              { style: { flex: "1 1 auto", minWidth: 0, paddingTop: 2, paddingBottom: 2 } },
              (() => {
                const picture = h("img", {
                  src,
                  alt: item.title,
                  onError: imageFailed,
                  "data-announcement": "image",
                  style: { display: "block", maxWidth: "100%", maxHeight: 120, objectFit: "contain", borderRadius: 6 },
                });
                return item.url
                  ? h(
                      "a",
                      { href: item.url, target: "_blank", rel: "noopener noreferrer", "data-announcement": "more-info", style: { display: "inline-block", cursor: "pointer" } },
                      picture,
                    )
                  : picture;
              })(),
            )
          : h(
          "div",
          { style: { flex: "1 1 auto", minWidth: 0, paddingTop: 5, paddingBottom: 2 } },
          h("strong", { style: { display: "block", fontWeight: 700, fontSize: 13, lineHeight: "18px", overflowWrap: "anywhere" } }, item.title),
          item.body
            ? h(
                "div",
                {
                  ref: setBodyEl,
                  style: {
                    marginTop: 2,
                    fontSize: 12.5,
                    lineHeight: "17px",
                    color: colors.muted,
                    whiteSpace: "pre-line",
                    overflowWrap: "anywhere",
                    ...(expanded ? {} : { display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical" as const, overflow: "hidden" }),
                  },
                },
                item.body,
              )
            : null,
        ),
        h(
          "div",
          { style: { display: "flex", alignItems: "center", gap: 12, flexShrink: 0, minHeight: 28, fontSize: 12.5 } },
          item.url && !onlyImage
            ? h(
                "a",
                {
                  href: item.url,
                  target: "_blank",
                  rel: "noopener noreferrer",
                  "data-announcement": "more-info",
                  style: { color: colors.link, cursor: "pointer", whiteSpace: "nowrap" },
                },
                texts.moreInfo,
              )
            : null,
          showToggle && !onlyImage ? textButton(expanded ? texts.showLess : texts.showMore, () => setExpanded(!expanded)) : null,
          count > 1
            ? h(
                "span",
                { style: { display: "inline-flex", alignItems: "center", gap: 2 } },
                h("span", { style: { color: colors.muted, fontSize: 12, marginRight: 4 }, "aria-live": "polite" }, `${index + 1}/${count}`),
                iconButton(texts.prev, svg("m14.5 6-6 6 6 6"), () => go(index - 1), index > 0, "prev"),
                iconButton(texts.next, svg("m9.5 6 6 6-6 6"), () => go(index + 1), index + 1 < count, "next"),
              )
            : null,
          canClose ? iconButton(texts.dismiss, svg("M6.5 6.5l11 11M17.5 6.5l-11 11"), close, true, "dismiss") : null,
        ),
      ),
    ),
  );
}
