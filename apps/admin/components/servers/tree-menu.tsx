'use client';

import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type ComponentType } from 'react';
import { useT } from '@/lib/i18n/client';

/**
 * 객체 나무의 맥락 메뉴 — 마디에서 오른쪽 단추(또는 메뉴 키 · Shift+F10)로 연다. 한 번에 하나만 뜬다.
 * 화살표 위 · 아래로 고르고 Enter 로 실행, Esc · 바깥 누르기 · 스크롤 · 창 크기 바꾸기로 닫는다. 닫으면 연 단추로 초점을 돌려준다.
 */

export type MenuEntry =
  | { label: string; icon?: ComponentType<{ size?: number; 'aria-hidden'?: boolean | 'true' }>; onSelect: () => void; disabled?: boolean; danger?: boolean; shortcut?: string }
  | 'separator';

type Open = { x: number; y: number; title: string; entries: MenuEntry[]; opener: HTMLElement | null };

let current: Open | null = null;
const listeners = new Set<() => void>();
function emit() { for (const listen of listeners) listen(); }
function subscribe(listen: () => void) { listeners.add(listen); return () => listeners.delete(listen); }

export function openTreeMenu(at: { x: number; y: number }, title: string, entries: MenuEntry[], opener: HTMLElement | null) {
  current = { ...at, title, entries, opener };
  emit();
}

function closeTreeMenu(returnFocus: boolean) {
  const opener = current?.opener;
  current = null;
  emit();
  if (returnFocus) opener?.focus();
}

/** 마우스 오른쪽 단추 · 메뉴 키 · Shift+F10 을 한데 받는 도우미 — 마디 단추에 펼쳐 붙인다. */
export function menuTriggers(title: string, entries: () => MenuEntry[]) {
  return {
    onContextMenu: (event: React.MouseEvent<HTMLElement>) => {
      event.preventDefault();
      openTreeMenu({ x: event.clientX, y: event.clientY }, title, entries(), event.currentTarget);
    },
    onKeyDown: (event: React.KeyboardEvent<HTMLElement>) => {
      if (event.key !== 'ContextMenu' && !(event.shiftKey && event.key === 'F10')) return;
      event.preventDefault();
      const box = event.currentTarget.getBoundingClientRect();
      openTreeMenu({ x: box.left + 16, y: box.bottom }, title, entries(), event.currentTarget);
    },
  };
}

export function TreeMenu() {
  const t = useT();
  const menu = useSyncExternalStore(subscribe, () => current, () => null);
  const boxRef = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null);

  // 화면 밖으로 넘치지 않게 자리를 맞춘다.
  useLayoutEffect(() => {
    if (!menu || !boxRef.current) { setPlace(null); return; }
    const box = boxRef.current.getBoundingClientRect();
    setPlace({
      left: Math.max(4, Math.min(menu.x, window.innerWidth - box.width - 4)),
      top: Math.max(4, Math.min(menu.y, window.innerHeight - box.height - 4)),
    });
  }, [menu]);
  // 자리가 정해져 보이게 된 뒤에 첫 항목으로 초점(숨긴 동안에는 초점이 가지 않는다).
  useEffect(() => {
    if (place) boxRef.current?.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
  }, [place]);

  useEffect(() => {
    if (!menu) return;
    const away = (event: PointerEvent) => { if (!boxRef.current?.contains(event.target as Node)) closeTreeMenu(false); };
    const quit = () => closeTreeMenu(false);
    window.addEventListener('pointerdown', away, true);
    window.addEventListener('resize', quit);
    window.addEventListener('blur', quit);
    window.addEventListener('scroll', quit, true);
    return () => {
      window.removeEventListener('pointerdown', away, true);
      window.removeEventListener('resize', quit);
      window.removeEventListener('blur', quit);
      window.removeEventListener('scroll', quit, true);
    };
  }, [menu]);

  if (!menu) return null;

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    const items = [...(boxRef.current?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === 'Escape' || event.key === 'Tab') { event.preventDefault(); closeTreeMenu(true); }
    else if (event.key === 'ArrowDown') { event.preventDefault(); items[(at + 1) % items.length]?.focus(); }
    else if (event.key === 'ArrowUp') { event.preventDefault(); items[(at - 1 + items.length) % items.length]?.focus(); }
    else if (event.key === 'Home') { event.preventDefault(); items[0]?.focus(); }
    else if (event.key === 'End') { event.preventDefault(); items.at(-1)?.focus(); }
  };

  return (
    <div
      ref={boxRef}
      role="menu"
      aria-label={t('{0} 메뉴', menu.title)}
      onKeyDown={onKeyDown}
      onContextMenu={(event) => event.preventDefault()}
      className="fixed z-[70] min-w-48 rounded-md border border-line bg-surface py-1 text-[12.5px] shadow-lg"
      style={place ? { left: place.left, top: place.top } : { left: menu.x, top: menu.y, visibility: 'hidden' }}
    >
      <p className="truncate px-3 pb-1 pt-0.5 text-[11px] text-muted" title={menu.title}>{menu.title}</p>
      {menu.entries.map((entry, index) => entry === 'separator'
        ? <div key={`sep-${index}`} role="separator" className="my-1 h-px bg-[var(--line-soft)]" />
        : (
          <button
            key={entry.label}
            type="button"
            role="menuitem"
            disabled={entry.disabled}
            onClick={() => { closeTreeMenu(false); entry.onSelect(); }}
            className={`flex w-full items-center gap-2 px-3 py-1.5 text-left outline-none enabled:hover:bg-[var(--bg-row)] enabled:focus:bg-[var(--bg-row)] disabled:cursor-not-allowed disabled:opacity-45 ${entry.danger ? 'text-danger' : 'text-[var(--ink-soft)] enabled:hover:text-ink enabled:focus:text-ink'}`}
          >
            {entry.icon ? <entry.icon size={13} aria-hidden="true" /> : <span className="w-[13px]" aria-hidden="true" />}
            {entry.label}
            {entry.shortcut ? <kbd className="ml-auto pl-4 font-sans text-[10.5px] text-muted">{entry.shortcut}</kbd> : null}
          </button>
        ))}
    </div>
  );
}
