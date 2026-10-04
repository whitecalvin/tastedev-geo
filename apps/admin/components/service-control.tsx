'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import { LoaderCircle, Play, RotateCw, Square } from 'lucide-react';
import { Section } from '@/components/ui/section';
import { Field, FieldGrid } from '@/components/ui/field-grid';
import { Notice } from '@/components/ui/notice';
import { Badge, type BadgeTone } from '@/components/ui/badge';
import { buttonClass, dangerButtonClass, dangerSolidButtonClass, dialogClass, primaryButtonClass } from '@/lib/ui';
import {
  actionAllowed, settledState, SERVICE_ACTION_LABEL, SERVICE_STATE_LABEL,
  type ServiceAction, type ServiceState, type ServiceStatus,
} from '@/lib/system/service';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { currentTag, useT } from '@/lib/i18n/client';

const TONE: Record<ServiceState, BadgeTone> = { running: 'ok', stopped: 'neutral', starting: 'warning', stopping: 'warning', failed: 'danger', unknown: 'neutral' };
const ICON = { start: Play, stop: Square, restart: RotateCw } as const;

/**
 * 대시보드의 「서버 서비스」 칸 — 이 장비의 TASTEGEO 서버를 시작 · 종료 · 다시 시작한다(/api/system/service).
 * 종료 · 다시 시작은 한 번 더 묻는다. 동작 뒤에는 바라던 상태가 될 때까지(최대 30초) 1초마다 다시 묻고, 끝나면 onSettled 로 대시보드를 새로 받는다.
 */
export function ServiceControl({ onSettled }: { onSettled: () => void }) {
  const t = useT();
  const [status, setStatus] = useState<ServiceStatus | null>(null);
  const [busy, setBusy] = useState<ServiceAction | null>(null);
  const [asking, setAsking] = useState<ServiceAction | null>(null);
  const [error, setError] = useState<string | null>(null);
  const alive = useRef(true);

  const read = useCallback(async (): Promise<ServiceStatus | null> => {
    try {
      const response = await fetch('/api/system/service', { cache: 'no-store' });
      if (!response.ok) return null;
      const next = await response.json() as ServiceStatus;
      if (alive.current) setStatus(next);
      return next;
    } catch { return null; }
  }, []);

  useEffect(() => {
    alive.current = true;
    queueMicrotask(() => void read());
    return () => { alive.current = false; };
  }, [read]);

  const run = async (action: ServiceAction) => {
    setAsking(null); setBusy(action); setError(null);
    try {
      const response = await fetch('/api/system/service', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ action }) });
      if (!response.ok) {
        const body = await response.json().catch(() => null) as ApiErrorBody | null;
        setError(body?.message ?? t('{0}하지 못했습니다.', t(SERVICE_ACTION_LABEL[action])));
        return;
      }
      const goal = settledState(action);
      for (let waited = 0; waited < 30_000 && alive.current; waited += 1000) {
        const next = await read();
        if (next && (next.state === goal || next.state === 'failed')) {
          if (next.state === 'failed') setError(t('서비스가 실패 상태입니다. 서버 로그나 서비스 관리자 기록(journalctl -u tastegeo)을 확인하세요.'));
          break;
        }
        await new Promise((resolve) => setTimeout(resolve, 1000));
      }
      onSettled();
    } finally {
      if (alive.current) setBusy(null);
    }
  };

  if (!status) {
    return <Section title={t('서버 서비스')} aside={t('이 장비')}><p className="flex items-center gap-2 text-sm text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('서비스 상태를 묻는 중…')}</p></Section>;
  }

  if (!status.available) {
    return (
      <Section title={t('서버 서비스')} aside={t('이 장비')}>
        <p className="text-sm leading-relaxed text-muted">{status.reason ? t(status.reason) : t('서비스 제어를 쓸 수 없습니다.')}</p>
        <p className="mt-2 text-xs leading-relaxed text-muted">{t('패키지로 설치한 장비에서는 관리 콘솔이 같은 장비의 TASTEGEO 서비스를 시작 · 종료합니다(admin.env 의 TASTEGEO_SERVICE_CONTROL · TASTEGEO_SERVICE_NAME).')}</p>
      </Section>
    );
  }

  return (
    <Section title={t('서버 서비스')} aside={status.manager === 'systemd' ? t('systemd · 이 장비') : t('Windows 서비스 · 이 장비')}>
      <div className="flex flex-col gap-4">
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
        <FieldGrid label={t('서버 서비스')}>
          <Field label={t('상태')}><span className="inline-flex items-center gap-2"><Badge tone={TONE[status.state]}>{t(SERVICE_STATE_LABEL[status.state])}</Badge><span className="font-mono text-xs text-muted">{status.detail}</span></span></Field>
          <Field label={t('서비스')}><span className="font-mono">{status.name}</span></Field>
          <Field label={t('프로세스')}><span className="num font-mono">{status.pid ?? '—'}</span></Field>
          <Field label={t('바뀐 때')}>{status.since ? new Date(status.since).toLocaleString(currentTag()) : '—'}</Field>
        </FieldGrid>
        <div className="flex flex-wrap gap-2">
          {(['start', 'stop', 'restart'] as const).map((action) => {
            const Icon = ICON[action];
            const working = busy === action;
            return (
              <button
                key={action}
                type="button"
                disabled={busy !== null || !actionAllowed(status.state, action)}
                onClick={() => (action === 'start' ? void run(action) : setAsking(action))}
                className={action === 'start' ? primaryButtonClass : action === 'stop' ? dangerButtonClass : buttonClass}
              >
                {working ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Icon size={14} aria-hidden="true" />}
                {working ? t('{0} 중…', t(SERVICE_ACTION_LABEL[action])) : t(SERVICE_ACTION_LABEL[action])}
              </button>
            );
          })}
        </div>
      </div>

      {asking ? (
        <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4">
          <section role="alertdialog" aria-modal="true" aria-label={t('서버 {0} 확인', t(SERVICE_ACTION_LABEL[asking]))} className={`${dialogClass} border-danger`}>
            <div className="flex flex-col gap-4 p-5">
              <h2 className="text-lg font-bold tracking-[-0.01em]">{t('서버를')} {t(SERVICE_ACTION_LABEL[asking])}{t('할까요?')}</h2>
              <p className="text-sm leading-relaxed text-muted">
                {asking === 'stop'
                  ? t('서버가 멈추면 WMS · WFS · WMTS 요청과 이 콘솔의 카탈로그 작업이 모두 끊깁니다. 다시 켜려면 여기서 「시작」을 누르세요.')
                  : t('잠깐 동안 요청이 끊깁니다. 저장하지 않은 서버 쪽 작업이 있으면 먼저 마치세요.')}
              </p>
              <div className="flex flex-wrap justify-end gap-2">
                <button type="button" onClick={() => setAsking(null)} className={buttonClass} autoFocus>{t('취소')}</button>
                <button type="button" onClick={() => void run(asking)} className={dangerSolidButtonClass}>{t(SERVICE_ACTION_LABEL[asking])}</button>
              </div>
            </div>
          </section>
        </div>
      ) : null}
    </Section>
  );
}
