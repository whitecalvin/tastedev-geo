// tastedev-etl packages/shell/src/bench.ts 를 옮겨 온 것.
// 탭 셈. 파일도 도구도 모릅니다 — 열쇠(`key`)가 있는 것이면 무엇이든 탭입니다.

/** 같은 것을 두 번 열지 않습니다. 이미 있으면 그 탭으로 갑니다. */
export function opened<T extends { key: string }>(tabs: T[], next: T): { tabs: T[]; active: string } {
  const had = tabs.find((tab) => tab.key === next.key);
  if (had) return { tabs, active: had.key };
  return { tabs: [...tabs, next], active: next.key };
}

/** `from` 을 `to` 의 자리로 옮긴 차례 — 탭을 끌어 놓았을 때. 같은 것이거나 모르는 열쇠면 그대로. */
export function reordered<T extends { key: string }>(tabs: T[], from: string, to: string): T[] {
  const start = tabs.findIndex((tab) => tab.key === from);
  const end = tabs.findIndex((tab) => tab.key === to);
  if (start < 0 || end < 0 || start === end) return tabs;
  const next = tabs.slice();
  const [moved] = next.splice(start, 1);
  next.splice(end, 0, moved);
  return next;
}

/** 탭을 닫으면 옆의 것이 앞으로 옵니다. 마지막이면 아무것도 열려 있지 않습니다. */
export function closed<T extends { key: string }>(tabs: T[], active: string, key: string): { tabs: T[]; active: string } {
  const at = tabs.findIndex((tab) => tab.key === key);
  if (at < 0) return { tabs, active };
  const rest = tabs.filter((tab) => tab.key !== key);
  if (active !== key) return { tabs: rest, active };
  const neighbour = rest[Math.min(at, rest.length - 1)];
  return { tabs: rest, active: neighbour ? neighbour.key : "" };
}
