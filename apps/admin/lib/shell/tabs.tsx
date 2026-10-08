"use client";

// tastedev-etl packages/shell/src/tabs.tsx 를 옮겨 와 늘린 것(관리 화면 탭 — 미리보기 탭 · 고침 표시 · 두 번 눌러 고정 · 가운데 단추로 닫기).
// 탭 줄 — 열어 둔 것들과, 오른쪽에 지금 탭에서 할 수 있는 일(자식).
// 탭이 많아 띠가 가로로 밀리게(스크롤) 되면 띠 오른쪽 끝에 「▾」가 나타나 열린 탭 전체를 드롭다운으로 보인다.
// 탭을 끌어 다른 탭 위에 놓으면 그 자리로 옮겨진다(`onReorder`) — 차례는 부르는 쪽이 남긴다.

import { useEffect, useRef, useState, type ReactNode } from "react";
import { useT } from '@/lib/i18n/client';

export type TabShown = {
  key: string;
  title: string;
  /** 앞에 붙는 자국. ⇄ · ⋔ · ▦ … */
  icon?: ReactNode;
  /** 자국의 빛깔 — CSS 변수 이름(`--violet`)이나 빛깔. */
  tone?: string;
  /** 미리보기 탭(기울임) — 다른 화면을 열면 이 자리가 바뀐다. 두 번 누르거나 고치면 고정된다. */
  preview?: boolean;
  /** 저장하지 않은 고침이 있다(• 표시). */
  dirty?: boolean;
  /** 마우스를 올리면 보이는 설명(연결 · 주소). */
  hint?: string;
};

export function TabBar({ tabs, active, onActive, onClose, onReorder, onPin, children }: { tabs: TabShown[]; active: string; onActive: (key: string) => void; onClose: (key: string) => void; onReorder?: (from: string, to: string) => void; onPin?: (key: string) => void; children?: ReactNode }) {
  const t = useT();
  const [listing, setListing] = useState(false);
  const [dragging, setDragging] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const strip = useRef<HTMLDivElement>(null);
  const more = useRef<HTMLDivElement>(null);
  // 띠가 넘치는지 — 넘칠 때만 「▾」 목록 단추를 둔다. 탭 수 · 창 크기가 바뀌면 다시 잰다.
  const [overflowing, setOverflowing] = useState(false);
  useEffect(() => {
    const element = strip.current;
    if (!element) return;
    const measure = () => setOverflowing(element.scrollWidth > element.clientWidth + 1);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    for (const child of Array.from(element.children)) observer.observe(child);
    return () => observer.disconnect();
  }, [tabs]);

  // 바깥을 누르거나 Esc 면 닫힌다.
  useEffect(() => {
    if (!listing) return;
    const away = (event: MouseEvent) => {
      if (more.current && !more.current.contains(event.target as Node)) setListing(false);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setListing(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", escape);
    };
  }, [listing]);

  // 고른 탭이 띠 밖에 있으면 보이는 곳으로 민다.
  const pick = (key: string) => {
    onActive(key);
    setListing(false);
    const found = strip.current?.querySelector<HTMLElement>(`[data-tab="${CSS.escape(key)}"]`);
    found?.scrollIntoView({ block: "nearest", inline: "nearest" });
  };

  return (
    <div className="tabs" role="tablist">
      <div className="strip" ref={strip}>
      {tabs.map((tab) => (
        <button
          key={tab.key}
          type="button"
          role="tab"
          data-tab={tab.key}
          aria-selected={tab.key === active}
          className={[tab.key === active ? "tab on" : "tab", dragging === tab.key ? "dragging" : "", over === tab.key && dragging && dragging !== tab.key ? "over" : ""].filter(Boolean).join(" ")}
          onClick={() => onActive(tab.key)}
          onDoubleClick={() => onPin?.(tab.key)}
          onAuxClick={(event) => { if (event.button === 1) { event.preventDefault(); onClose(tab.key); } }}
          draggable={onReorder !== undefined}
          onDragStart={(event) => {
            event.dataTransfer.setData("text/plain", tab.key);
            event.dataTransfer.effectAllowed = "move";
            setDragging(tab.key);
          }}
          onDragEnd={() => {
            setDragging(null);
            setOver(null);
          }}
          onDragOver={(event) => {
            if (!dragging || dragging === tab.key) return;
            event.preventDefault();
            event.dataTransfer.dropEffect = "move";
            if (over !== tab.key) setOver(tab.key);
          }}
          onDragLeave={() => {
            if (over === tab.key) setOver(null);
          }}
          onDrop={(event) => {
            event.preventDefault();
            const from = event.dataTransfer.getData("text/plain") || dragging;
            setDragging(null);
            setOver(null);
            if (from && from !== tab.key) onReorder?.(from, tab.key);
          }}
          title={[tab.hint, tab.preview ? t('미리보기 탭 — 두 번 누르면 고정') : null, onReorder ? t('끌어서 차례를 바꿉니다') : null].filter(Boolean).join("\n") || undefined}
        >
          {tab.icon ? <span style={{ color: tab.tone ?? "var(--accent)" }}>{tab.icon}</span> : null}
          <span className={tab.preview ? "title preview" : "title"}>{tab.title}</span>
          {tab.dirty ? <span className="dirty" aria-label={t('저장하지 않음')}>●</span> : null}
          <span
            className="close"
            onClick={(event) => {
              event.stopPropagation();
              onClose(tab.key);
            }}
            aria-label={t('{0} 닫기', tab.title)}
          >
            ×
          </span>
        </button>
      ))}
      </div>
      {overflowing || listing ? (
        <div className="tabs-more" ref={more}>
          <button type="button" className={listing ? "on" : undefined} aria-label={t('열린 탭 {0}개 목록', tabs.length)} title={t('열린 탭 {0}개 — 목록에서 고릅니다', tabs.length)} aria-haspopup="menu" aria-expanded={listing} onClick={() => setListing((was) => !was)}>
            ▾<span className="count">{tabs.length}</span>
          </button>
          {listing ? (
            <div className="menu-list tabs-list" role="menu">
              {tabs.map((tab) => (
                <button key={tab.key} type="button" role="menuitem" className={tab.key === active ? "on" : undefined} onClick={() => pick(tab.key)}>
                  <span className="tabs-list-name">
                    {tab.icon ? <span style={{ color: tab.tone ?? "var(--accent)" }}>{tab.icon}</span> : null}
                    {tab.title}
                  </span>
                  <span
                    className="close"
                    role="button"
                    aria-label={t('{0} 닫기', tab.title)}
                    onClick={(event) => {
                      event.stopPropagation();
                      onClose(tab.key);
                    }}
                  >
                    ×
                  </span>
                </button>
              ))}
            </div>
          ) : null}
        </div>
      ) : null}
      <span className="grow" />
      {children}
    </div>
  );
}
