"use client";

// 끌어서 바꾸는 크기 — 왼쪽 판의 너비(frame.tsx)와 서랍의 높이(drawer.tsx)가 같이 쓴다.
// 브라우저(localStorage)에 남아 다음에도 그대로이고, 손잡이를 두 번 누르면 처음 크기로.

import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";

export type Bounds = { start: number; least: number; most: number };

export type Sized = {
  size: number;
  reset: () => void;
  /** 손잡이에 그대로 펼쳐 단다 — onPointerDown · onPointerMove · onPointerUp · onPointerCancel · onDoubleClick. */
  handle: {
    onPointerDown: (event: ReactPointerEvent<HTMLElement>) => void;
    onPointerMove: (event: ReactPointerEvent<HTMLElement>) => void;
    onPointerUp: (event: ReactPointerEvent<HTMLElement>) => void;
    onPointerCancel: (event: ReactPointerEvent<HTMLElement>) => void;
    onDoubleClick: () => void;
  };
};

/**
 * `key` 로 남기는 크기. `axis` 가 "x" 면 오른쪽으로 끌수록 커지고, "-x" 면 왼쪽으로(오른쪽에 붙은 판), "y" 면 위로 끌수록 커진다(아래 서랍).
 */
export function useKeptSize(key: string, bounds: Bounds, axis: "x" | "-x" | "y"): Sized {
  const [size, setSize] = useState<number>(bounds.start);
  const [restored, setRestored] = useState(false);
  const grabbed = useRef<{ at: number; size: number } | null>(null);
  const clamp = (next: number) => Math.min(bounds.most, Math.max(bounds.least, Math.round(next)));

  // 남긴 크기를 처음 한 번 되살리고, 그 뒤 바뀔 때마다 적는다.
  useEffect(() => {
    queueMicrotask(() => {
      try {
        const kept = Number(localStorage.getItem(key));
        if (Number.isFinite(kept) && kept > 0) setSize(clamp(kept));
      } catch {
        // 읽지 못하면 처음 크기로.
      }
      setRestored(true);
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- 처음 한 번
  }, [key]);
  useEffect(() => {
    if (!restored) return;
    try {
      localStorage.setItem(key, String(size));
    } catch {
      // 남기지 못해도 이번 화면은 그대로 쓴다.
    }
  }, [key, restored, size]);

  const at = (event: ReactPointerEvent<HTMLElement>) => (axis === "x" ? event.clientX : axis === "-x" ? -event.clientX : -event.clientY);
  const onPointerDown = (event: ReactPointerEvent<HTMLElement>) => {
    if (event.button !== 0) return;
    grabbed.current = { at: at(event), size };
    event.currentTarget.setPointerCapture(event.pointerId);
    event.currentTarget.classList.add("grabbing");
    event.preventDefault();
  };
  const onPointerMove = (event: ReactPointerEvent<HTMLElement>) => {
    const held = grabbed.current;
    if (held) setSize(clamp(held.size + at(event) - held.at));
  };
  const onPointerUp = (event: ReactPointerEvent<HTMLElement>) => {
    if (!grabbed.current) return;
    grabbed.current = null;
    event.currentTarget.classList.remove("grabbing");
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
  };
  const reset = () => setSize(bounds.start);
  return { size, reset, handle: { onPointerDown, onPointerMove, onPointerUp, onPointerCancel: onPointerUp, onDoubleClick: reset } };
}
