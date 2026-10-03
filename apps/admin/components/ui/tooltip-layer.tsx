'use client';

import { useEffect, useLayoutEffect, useRef, useState } from 'react';

/**
 * 툴팁 — 브라우저 기본 말풍선(title) 대신 앱 꼴의 말풍선. 루트 레이아웃에 하나만 둔다(app/layout.tsx).
 *
 * 화면 코드는 그대로 `title="…"` 을 쓴다. 마우스가 머물거나(0.45초) 키보드 초점이 오면(0.15초) 그 글을 띄우고,
 * 요소의 title 은 data-tip 으로 옮겨 기본 말풍선이 겹쳐 뜨지 않게 한다. 이름이 없는 아이콘 단추는 그 글의 첫 줄을
 * aria-label 로, 이름이 있는 요소는 aria-description 으로 남겨 화면 읽기 프로그램이 잃지 않게 한다.
 * 여러 줄(\n)은 줄을 나눠 보인다. Esc · 누르기 · 스크롤 · 창 크기 바꾸기로 닫는다.
 */

type Tip = { text: string; rect: DOMRect };

const HOVER_DELAY = 450;
const FOCUS_DELAY = 150;
const GAP = 6;

function adopt(element: HTMLElement): string | null {
  const title = element.getAttribute('title');
  if (title) {
    element.setAttribute('data-tip', title);
    element.removeAttribute('title');
    const firstLine = title.split('\n')[0];
    if (!element.getAttribute('aria-label') && !element.textContent?.trim()) element.setAttribute('aria-label', firstLine);
    else if (!element.getAttribute('aria-description') && element.getAttribute('aria-label') !== firstLine) element.setAttribute('aria-description', title);
  }
  return element.getAttribute('data-tip');
}

function owner(target: EventTarget | null): HTMLElement | null {
  return target instanceof Element ? target.closest<HTMLElement>('[title], [data-tip]') : null;
}

export function TooltipLayer() {
  const [tip, setTip] = useState<Tip | null>(null);
  const boxRef = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null);

  useEffect(() => {
    let timer = 0;
    let current: HTMLElement | null = null;
    const hide = () => { window.clearTimeout(timer); current = null; setTip(null); };
    const show = (element: HTMLElement, delay: number) => {
      const text = adopt(element);
      if (!text) return;
      current = element;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        if (current === element && element.isConnected) setTip({ text, rect: element.getBoundingClientRect() });
      }, delay);
    };
    const over = (event: PointerEvent) => {
      if (event.pointerType === 'touch') return;
      const element = owner(event.target);
      if (!element) { if (current) hide(); return; }
      if (element !== current) show(element, HOVER_DELAY);
    };
    const out = (event: PointerEvent) => {
      if (current && !(event.relatedTarget instanceof Node && current.contains(event.relatedTarget))) hide();
    };
    const focus = (event: FocusEvent) => {
      const element = owner(event.target);
      if (element && element.matches(':focus-visible')) show(element, FOCUS_DELAY);
    };
    const key = (event: KeyboardEvent) => { if (event.key === 'Escape') hide(); };
    document.addEventListener('pointerover', over);
    document.addEventListener('pointerout', out);
    document.addEventListener('focusin', focus);
    document.addEventListener('focusout', hide);
    document.addEventListener('pointerdown', hide, true);
    document.addEventListener('keydown', key);
    window.addEventListener('scroll', hide, true);
    window.addEventListener('resize', hide);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener('pointerover', over);
      document.removeEventListener('pointerout', out);
      document.removeEventListener('focusin', focus);
      document.removeEventListener('focusout', hide);
      document.removeEventListener('pointerdown', hide, true);
      document.removeEventListener('keydown', key);
      window.removeEventListener('scroll', hide, true);
      window.removeEventListener('resize', hide);
    };
  }, []);

  // 요소 아래 가운데에 두고, 아래 자리가 모자라면 위로, 옆은 화면 안으로 맞춘다.
  useLayoutEffect(() => {
    if (!tip || !boxRef.current) { setPlace(null); return; }
    const box = boxRef.current.getBoundingClientRect();
    const below = tip.rect.bottom + GAP;
    const top = below + box.height <= window.innerHeight - 4 ? below : Math.max(4, tip.rect.top - GAP - box.height);
    const left = Math.max(4, Math.min(tip.rect.left + tip.rect.width / 2 - box.width / 2, window.innerWidth - box.width - 4));
    setPlace({ left, top });
  }, [tip]);

  if (!tip) return null;
  return (
    <div
      ref={boxRef}
      role="tooltip"
      className="pointer-events-none fixed z-[90] max-w-[min(22rem,calc(100vw-8px))] whitespace-pre-line rounded border border-line bg-[var(--bg-panel,var(--color-surface))] px-2 py-1 text-[11.5px] leading-snug text-ink shadow-lg"
      style={place ? { left: place.left, top: place.top } : { left: 0, top: 0, visibility: 'hidden' }}
    >
      {tip.text}
    </div>
  );
}
