'use client';

import { X } from 'lucide-react';
import { useT } from '@/lib/i18n/client';

export type NoticeTone = 'ok' | 'warning' | 'danger' | 'accent';

const tones: Record<NoticeTone, string> = {
  ok: 'border-ok/35 bg-ok-soft',
  warning: 'border-warning/40 bg-warning-soft',
  danger: 'border-danger/45 bg-danger-soft text-danger',
  accent: 'border-accent/50 bg-accent-soft',
};

/** 무대 위에 붙는 알림 줄(tastedev-admin Flash 와 같은 꼴 — 떠다니지 않는다). */
export function Notice({ tone, title, children, onClose, role }: { tone: NoticeTone; title?: string; children?: React.ReactNode; onClose?: () => void; role?: 'alert' | 'status' }) {
  const t = useT();
  return (
    <div role={role ?? (tone === 'danger' ? 'alert' : 'status')} className={`flex items-start gap-3 border px-4 py-3 text-sm ${tones[tone]}`}>
      <div className="min-w-0 flex-1">
        {title ? <p className="font-semibold">{typeof title === 'string' ? t(title) : title}</p> : null}
        {children ? <div className={title ? 'mt-0.5 text-[13px] break-words' : 'break-words'}>{typeof children === 'string' ? t(children) : children}</div> : null}
      </div>
      {onClose ? <button type="button" onClick={onClose} aria-label={t('알림 닫기')} className="-m-1 p-1 text-muted hover:text-ink"><X size={16} /></button> : null}
    </div>
  );
}

/** 불러오는 동안. */
export function Loading({ label }: { label?: string }) {
  const t = useT();
  return <p role="status" className="py-6 text-sm text-muted">{label ?? t('불러오는 중…')}</p>;
}
