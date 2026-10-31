'use client';

import { useEffect, useId, useState } from 'react';
import { useT } from '@/lib/i18n/client';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { Notice } from '@/components/ui/notice';

const MODES = ['HIDE', 'CHALLENGE', 'MIXED'] as const;
type Mode = typeof MODES[number];
function isMode(value: unknown): value is Mode { return MODES.includes(value as Mode); }

/** The parent keys this component by the tab's connection and target version. */
export function CatalogVisibility() {
  const t = useT();
  const id = useId();
  const [current, setCurrent] = useState<Mode | null>(null);
  const [selected, setSelected] = useState<Mode>('HIDE');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    void (async () => {
      try {
        const response = await fetch('/api/tastegeo/security/catalog-mode', { cache: 'no-store', signal: controller.signal });
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        const value = await response.json() as { mode?: unknown };
        if (!isMode(value.mode)) throw new Error(t('요청이 올바르지 않습니다.'));
        if (!controller.signal.aborted) { setCurrent(value.mode); setSelected(value.mode); setError(null); }
      } catch (failure) { if (!controller.signal.aborted) setError(failure instanceof Error ? failure.message : String(failure)); }
    })();
    return () => controller.abort();
  }, [retry, t]);
  const save = async () => {
    setBusy(true); setError(null);
    try {
      const response = await fetch('/api/tastegeo/security/catalog-mode', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ mode: selected }) });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      // Read the committed setting again; a failed/uncertain response never becomes success.
      setCurrent(null); setRetry((value) => value + 1);
    } catch (failure) { setError(failure instanceof Error ? failure.message : String(failure)); }
    finally { setBusy(false); }
  };
  return <div className="flex flex-col gap-2">
    <label htmlFor={id} className={labelClass}>{t('카탈로그 공개 모드')}</label>
    <div className="flex items-center gap-2">
      <select id={id} className={inputClass} disabled={busy || current === null} value={current === null ? '' : selected} onChange={(event) => { if (isMode(event.target.value)) setSelected(event.target.value); }}>
        <option value="" disabled>{error ? t('알 수 없음') : t('불러오는 중…')}</option>
        {MODES.map((mode) => <option key={mode} value={mode}>{mode}</option>)}
      </select>
      <button type="button" className={primaryButtonClass} disabled={busy || current === null || selected === current} onClick={() => { void save(); }}>{t('저장')}</button>
      <button type="button" className={buttonClass} disabled={busy} onClick={() => { setCurrent(null); setRetry((value) => value + 1); }}>{t('새로고침')}</button>
    </div>
    <p className="text-xs text-muted">{selected === 'HIDE' ? t('목록과 직접 조회에서 권한 없는 레이어를 숨깁니다.') : selected === 'MIXED' ? t('목록에서는 숨기고 직접 요청에는 인증이나 권한을 요구합니다.') : t('목록과 메타데이터를 공개하고 데이터 요청에는 인증이나 권한을 요구합니다.')}</p>
    {error ? <Notice tone="danger">{error}</Notice> : null}
  </div>;
}
