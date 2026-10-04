'use client';

import { Badge, type BadgeTone } from '@/components/ui/badge';
import { k } from '@/lib/i18n/format';
import { useT } from '@/lib/i18n/client';

type State = 'healthy' | 'degraded' | 'offline' | 'unknown';
const tones: Record<State, BadgeTone> = { healthy: 'ok', degraded: 'warning', offline: 'danger', unknown: 'neutral' };
const labels: Record<State, string> = { healthy: k('정상'), degraded: k('주의'), offline: k('오프라인'), unknown: k('사용 불가') };

export function StatusBadge({ state, label }: { state: State; label?: string }) {
  const t = useT();
  return <Badge tone={tones[state]}>{label ?? t(labels[state])}</Badge>;
}
