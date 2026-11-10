'use client';

import { useEffect, useRef, useState } from 'react';
import { useT } from '@/lib/i18n/client';
import { useEditSession } from '@/components/edit-session';
import { CATALOG_VERSION } from '@/lib/catalog-draft';
import { CONNECTION_HEADER, VERSION_HEADER } from '@/lib/servers/tab-binding';
import { buttonClass, inputClass, labelClass } from '@/lib/ui';

/** The generation is operator input, never stored in drafts. */
export function FileEditPreparation({ workspace, name, version, connection, connectionVersion, fileType = 'GeoPackage', onPrepared }: {
  workspace: string; name: string; version: string | null; connection: string; connectionVersion: string;
  fileType?: 'GeoPackage' | 'Shapefile';
  onPrepared: () => void;
}) {
  const t = useT();
  const { owner, role, check, expired } = useEditSession();
  const [generation, setGeneration] = useState('');
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const pending = useRef<AbortController | null>(null);
  useEffect(() => () => pending.current?.abort(), []);
  const valid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(generation);
  const prepare = async () => {
    if (role !== 'admin' || !version || !valid || busy || !(await check())) return;
    const abort = new AbortController(); pending.current = abort;
    setBusy(true); setMessage('');
    try {
      const response = await fetch('/api/tastegeo/catalog/file-preparation', { method: 'POST', signal: abort.signal, headers: {
        'content-type': 'application/json', 'x-tastegeo-catalog-draft': '1', 'x-tastegeo-draft-owner': owner,
        [CATALOG_VERSION]: version, [CONNECTION_HEADER]: connection, [VERSION_HEADER]: connectionVersion,
      }, body: JSON.stringify({ workspace, name, generation }) });
      await response.body?.cancel();
      if (abort.signal.aborted) return;
      if (response.status === 401) { expired(); return; }
      if (!response.ok) { setMessage(t('편집 준비를 완료하지 못했습니다.') + ` (HTTP ${response.status})`); return; }
      setGeneration('');
      setMessage(t('준비했습니다. 현재 데이터를 비교한 뒤 쓰기 허용을 저장하세요.'));
      onPrepared();
    } catch { if (!abort.signal.aborted) setMessage(t('편집 준비를 완료하지 못했습니다.')); }
    finally { if (!abort.signal.aborted) setBusy(false); }
  };
  if (role !== 'admin') return null;
  return <section className="space-y-2 border-t border-line pt-3" aria-label={t('{0} 편집 준비', fileType)}>
    <p className="text-xs text-muted">{t('파일 준비는 쓰기 허용과 별개입니다. 기존 복구 정보를 덮어쓰지 않습니다.')}</p>
    <label className={labelClass}>{t('운영 설정의 복구 세대(UUID)')}<input className={inputClass} value={generation} onChange={(e) => setGeneration(e.target.value)} disabled={busy} maxLength={36} autoComplete="off" spellCheck={false} /></label>
    <button type="button" className={buttonClass} disabled={busy || !valid || !version} onClick={() => void prepare()}>{t('{0} 편집 준비', fileType)}</button>
    {message ? <p role="status" className="text-sm text-muted">{message}</p> : null}
  </section>;
}
