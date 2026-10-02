// 단추 · 입력의 꼴 — tastedev-admin 화면들이 쓰는 클래스 묶음과 같다(app/globals.css 의 색 이름).
// h-11 은 좁은 화면의 손가락 크기이고, 셸 안(1024px~)에서는 32px 로 줄어든다(app/shell.css).
export const buttonClass = 'inline-flex h-11 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md border border-line bg-surface px-3 text-[13px] font-semibold transition-colors hover:border-line-strong hover:bg-head disabled:opacity-60';
export const primaryButtonClass = 'inline-flex h-11 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md bg-primary px-3 text-[13px] font-semibold text-on-primary disabled:opacity-60';
export const dangerButtonClass = 'inline-flex h-11 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md border border-danger/50 px-3 text-[13px] font-semibold text-danger transition-colors hover:bg-danger-soft disabled:opacity-60';
export const dangerSolidButtonClass = 'inline-flex h-11 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md bg-danger px-4 text-[13px] font-semibold text-on-danger disabled:opacity-60';
export const iconButtonClass = 'inline-flex size-11 items-center justify-center rounded-md text-muted transition-colors hover:bg-head hover:text-ink';
export const inputClass = 'h-11 rounded-md border border-line bg-surface px-3 text-[13px] font-normal focus:border-accent focus:outline-none';
export const labelClass = 'flex flex-col gap-1.5 text-[13px] font-semibold';
export const codeAreaClass = 'w-full rounded-md border border-line bg-[var(--bg-deep)] p-3 font-mono text-xs leading-6 text-[var(--ink-soft)] focus:border-accent focus:outline-none';
/** 대화상자 — 위 4px 괘선, 그림자 하나(tastedev-admin ConfirmDialog). */
export const dialogClass = 'm-auto w-[min(32rem,calc(100vw-2rem))] border-t-4 bg-surface p-0 text-ink shadow-[var(--shadow-deep)]';
