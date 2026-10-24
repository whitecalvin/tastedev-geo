'use client';

import { useEffect, useRef, useState } from 'react';
import { activeServer, currentActiveId, useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { buttonClass } from '@/lib/ui';

/** A fresh request instance owns its image, errors and Blob URL. */
export function LegendPreview({ url, name }: { url: string; name: string }) {
  const connectionId = activeServer(useServers())?.id;
  const [retry, setRetry] = useState(0);
  return <LegendImage key={`${connectionId ?? ''}|${url}|${retry}`} url={url} name={name} connectionId={connectionId} onRetry={() => setRetry(value => value + 1)} />;
}

function LegendImage({ url, name, connectionId, onRetry }: { url: string; name: string; connectionId: string | undefined; onRetry: () => void }) {
  const t = useT();
  const activeUrl = useRef<string | null>(null);
  const [image, setImage] = useState<string | null>(null);
  const [error, setError] = useState(false);
  useEffect(() => {
    const controller = new AbortController();
    let ownedUrl: string | null = null;
    const current = () => !controller.signal.aborted && currentActiveId() === connectionId;
    if (connectionId) void fetch(url, {
      cache: 'no-store', signal: controller.signal, headers: { 'x-tastegeo-connection': connectionId },
    }).then(async response => {
      if (!response.ok || !response.headers.get('content-type')?.startsWith('image/')) throw new Error('legend');
      const blob = await response.blob();
      if (!current()) return;
      ownedUrl = URL.createObjectURL(blob);
      activeUrl.current = ownedUrl;
      setImage(ownedUrl);
    }).catch(() => { if (current()) setError(true); });
    return () => {
      controller.abort();
      if (activeUrl.current === ownedUrl) activeUrl.current = null;
      if (ownedUrl) URL.revokeObjectURL(ownedUrl);
    };
  }, [connectionId, url]);
  return <div>
    {/* eslint-disable-next-line @next/next/no-img-element -- authenticated, connection-bound Blob image */}
    {image && !error ? <img src={image} alt={t('{0} 범례', name)} className="max-w-full rounded bg-white p-2" onError={() => {
      if (currentActiveId() === connectionId && activeUrl.current === image) setError(true);
    }} /> : null}
    {error ? <div className="flex items-center gap-2"><p className="text-sm text-muted">{t('범례를 그리지 못했습니다.')}</p><button type="button" className={buttonClass} onClick={onRetry}>{t('새로고침')}</button></div> : !image ? <p className="text-sm text-muted">{t('받는 중…')}</p> : null}
  </div>;
}
