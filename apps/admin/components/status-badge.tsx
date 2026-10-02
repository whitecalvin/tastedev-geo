import { Badge, type BadgeTone } from '@/components/ui/badge';

type State = 'healthy' | 'degraded' | 'offline' | 'unknown';
const tones: Record<State, BadgeTone> = { healthy: 'ok', degraded: 'warning', offline: 'danger', unknown: 'neutral' };
const labels: Record<State, string> = { healthy: '정상', degraded: '주의', offline: '오프라인', unknown: '사용 불가' };

export function StatusBadge({ state, label }: { state: State; label?: string }) {
  return <Badge tone={tones[state]}>{label ?? labels[state]}</Badge>;
}
