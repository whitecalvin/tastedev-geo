'use client';

import { Database, Layers } from 'lucide-react';
import type { ServerKind } from '@/lib/servers/kinds';
import type { ServerStatus } from './server-store';
import { useT } from '@/lib/i18n/client';

/** 종류 아이콘 — TASTEGEO 는 제품 마크처럼 레이어, GeoServer 는 데이터베이스 꼴. */
export function KindIcon({ kind, size = 15 }: { kind: ServerKind; size?: number }) {
  return kind === 'geoserver'
    ? <Database size={size} aria-hidden="true" className="shrink-0 text-[var(--warn)]" />
    : <Layers size={size} aria-hidden="true" className="shrink-0 text-accent" />;
}

/** 상태 점(셸의 .dot 꼴). */
export function StatusDot({ status }: { status: ServerStatus | undefined }) {
  const t = useT();
  const tone = !status || status.state === 'checking' ? 'warn' : status.state === 'online' ? '' : 'bad';
  const label = !status ? t('확인 전') : status.state === 'checking' ? t('확인 중') : status.state === 'online' ? t('연결됨') : t('연결 안 됨');
  return (
    <span
      role="img"
      aria-label={label}
      title={status?.message ? t(status.message) : t(label)}
      className={`inline-block size-2 shrink-0 rounded-full ${tone === 'bad' ? 'bg-[var(--bad)]' : tone === 'warn' ? 'bg-[var(--warn)]' : 'bg-[var(--good)]'}`}
    />
  );
}
