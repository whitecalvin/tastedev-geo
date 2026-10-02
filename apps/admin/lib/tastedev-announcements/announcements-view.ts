"use client";

// 앱 안 공지(규격 2-13) — 띠(AnnouncementBar) 화면 부분. React 19 훅을 쓰므로 "use client" 입니다.
//
// 기준 원본: sources/v1.0/tastedev-common/web-announcements/ — 각 앱에 **한 글자도 다르지 않게** 복사해 씁니다
// (check-shared.ps1 이 비교). 규칙 · 상수 · 가져오기(서버에서도 쓰는 것)는 짝 파일 announcements.ts 에 있고,
// 이 파일은 그 위에 그리기만 얹습니다. 서버 모듈(route handler · *-server.ts)은 이 파일을 끌어오지 않습니다.
//
// - 띠(AnnouncementBar): 긴급 → 업데이트 → 안내, 한 번에 하나 · "1/3 ‹ ›", 제목 굵게 · 본문 줄바꿈(두 줄 뒤 접고
//   "더 보기"), "자세히 보기" 링크(새 창, 손가락 포인터는 링크만), 닫기 ✕(긴급은 없음), 150ms 로 열림(움직임 줄이기 존중).
//   색은 앱이 CSS 값(보통 var(--…))으로 넘깁니다. 고를 수 있는 것(넘기지 않으면 예전과 똑같이 그립니다):
//   `session`(긴급도 ✕ — 이번 실행에서만 닫힘), `imageSrc`(아이콘 자리 44×44 그림, imageOnly 면 그림만 · 링크는 그림 전체).

import { createElement, useEffect, useLayoutEffect, useMemo, useState, type ReactElement } from "react";

import {
  DEFAULT_COLORS,
  KO_TEXTS,
  dismissible,
  levelName,
  likelyLong,
  normalizeSeen,
  readSeen,
  rememberDismissed,
  visibleAnnouncements,
  writeSeen,
  type Announcement,
  type BarColors,
  type BarTexts,
  type Level,
  type SessionClose,
} from "./announcements.ts";

function colorsOf(colors: BarColors, level: Level): { background: string; line: string; icon: string } {
  if (level === "urgent") return { background: colors.urgentBackground, line: colors.urgentLine, icon: colors.urgentIcon };
  if (level === "update") return { background: colors.updateBackground, line: colors.updateLine, icon: colors.updateIcon };
  return { background: colors.infoBackground, line: colors.infoLine, icon: colors.infoIcon };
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
