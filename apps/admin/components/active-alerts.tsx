'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import { KIND_LABELS, formatValue } from '@/lib/alerts/rules';
import type { AlertsResponse } from '@/components/alerts';
import { Notice } from '@/components/ui/notice';
import { useT } from '@/lib/i18n/client';

/** 대시보드 위 — 지금 울리는 알림이 있으면 띠로 보인다(모든 연결의 것, components/alerts.tsx 와 같은 /api/alerts). */
export function ActiveAlerts() {
  const t = useT();
  const [data, setData] = useState<AlertsResponse | null>(null);
  useEffect(() => {
    let cancelled = false;
    const load = async () => {
      const response = await fetch('/api/alerts', { cache: 'no-store' }).catch(() => null);
      if (!cancelled && response?.ok) setData(await response.json() as AlertsResponse);
    };
    queueMicrotask(() => void load());
    const timer = window.setInterval(() => { if (document.visibilityState === 'visible') void load(); }, 30_000);
    return () => { cancelled = true; window.clearInterval(timer); };
  }, []);
  const rows = (data?.active ?? []).flatMap((one) => {
    const rule = data?.settings.rules.find((candidate) => candidate.id === one.ruleId);
    return rule ? [{ ...one, rule, server: data?.servers.find((server) => server.id === rule.serverId)?.name ?? rule.serverId }] : [];
  });
  if (!rows.length) return null;
  return (
    <Notice tone="danger" title={t('울리는 알림 {0}건', rows.length)}>
      <ul className="mt-1 flex flex-col gap-0.5">
        {rows.map((row) => <li key={row.ruleId}><span className="font-semibold">{row.server}</span> — {t(KIND_LABELS[row.rule.kind])} {t(formatValue(row.rule.kind, row.value))} ({t('임계값 {0}', t(formatValue(row.rule.kind, row.rule.threshold)))})</li>)}
      </ul>
      <Link href="/admin/system/alerts" className="mt-1 inline-block text-accent hover:underline">{t('알림 화면 열기')}</Link>
    </Notice>
  );
}
