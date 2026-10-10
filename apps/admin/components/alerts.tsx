'use client';

import { useCallback, useEffect, useState } from 'react';
import { BellRing, Plus, Send, Trash2 } from 'lucide-react';
import { ALERT_KINDS, KIND_LABELS, KIND_LIMITS, formatValue, type AlertEvent, type AlertKind, type AlertRule, type AlertSettings } from '@/lib/alerts/rules';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, iconButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

export type AlertsResponse = {
  canEdit: boolean;
  settings: AlertSettings;
  hasWebhook: boolean;
  active: Array<{ ruleId: string; since: number; value: number | null }>;
  history: AlertEvent[];
  lastCheck: number | null;
  monitoring: boolean;
  servers: Array<{ id: string; name: string; kind: string }>;
};

async function messageOf(response: Response): Promise<string> {
  const body = await response.json().catch(() => null) as ApiErrorBody | null;
  return body?.message ?? `HTTP ${response.status}`;
}

const time = (at: number) => new Date(at).toLocaleString(currentTag());

/**
 * 알림 — 연결마다 규칙(서버 오류율 · 평균 응답 · 타일 캐시 디스크 · 응답 없음)을 두면 관리 콘솔이 1분마다 그 연결만 읽어
 * 임계값을 넘는지 보고(lib/alerts/monitor.ts), 울림 · 풀림을 대시보드와 웹훅으로 알린다. 규칙 · 웹훅은 관리자만 바꾼다.
 */
export function Alerts() {
  const t = useT();
  const [data, setData] = useState<AlertsResponse | null>(null);
  // 고치던 규칙은 탭에 남긴다 — 고치기 시작할 때 받은 규칙(base)과 함께 두고, 돌아왔을 때 서버 규칙이 그사이 바뀌었으면 버린다.
  // 웹훅 주소는 토큰이 들어 있을 수 있어 남기지 않는다(돌아오면 저장된 값으로 다시 시작).
  const [rulesDraft, setRulesDraft] = useTabState<{ base: AlertRule[]; rules: AlertRule[] } | null>('alerts.rules', null);
  const [webhookUrl, setWebhookUrl] = useState<string | null>(null);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);
  const [busy, setBusy] = useState(false);

  // resetDraft: 'keep' 은 처음 열 때(남은 고침을 서버 규칙이 그대로면 살린다), true 는 저장 뒤(서버 값으로 다시 시작).
  const load = useCallback(async (resetDraft: boolean | 'keep') => {
    const response = await fetch('/api/alerts', { cache: 'no-store' }).catch(() => null);
    if (!response?.ok) { setNotice({ tone: 'danger', text: response ? await messageOf(response) : t('관리 콘솔에 닿지 못했습니다.') }); return; }
    const next = await response.json() as AlertsResponse;
    setData(next);
    if (!resetDraft) return;
    const fresh = { base: next.settings.rules, rules: next.settings.rules };
    setRulesDraft((current) => (resetDraft === 'keep' && current && JSON.stringify(current.base) === JSON.stringify(next.settings.rules) ? current : fresh));
    setWebhookUrl(next.settings.webhookUrl);
  }, [t, setRulesDraft]);
  useEffect(() => { queueMicrotask(() => void load('keep')); }, [load]);
  useEffect(() => {
    const timer = window.setInterval(() => { if (document.visibilityState === 'visible') void load(false); }, 15_000);
    return () => window.clearInterval(timer);
  }, [load]);

  const draft: AlertSettings | null = rulesDraft && webhookUrl !== null ? { rules: rulesDraft.rules, webhookUrl } : null;
  if (!data || !draft) return <p className="text-sm text-muted">{t('불러오는 중…')}</p>;
  const setDraft = (next: AlertSettings) => {
    setRulesDraft((current) => ({ base: current?.base ?? data.settings.rules, rules: next.rules }));
    setWebhookUrl(next.webhookUrl);
  };
  const serverName = (id: string) => data.servers.find((one) => one.id === id)?.name ?? id;
  const ruleOf = (id: string) => data.settings.rules.find((rule) => rule.id === id);
  const editable = data.canEdit;
  const dirty = JSON.stringify(draft) !== JSON.stringify(data.settings);

  const update = (index: number, change: Partial<AlertRule>) => setDraft({ ...draft, rules: draft.rules.map((rule, at) => (at === index ? { ...rule, ...change } : rule)) });
  const addRule = () => {
    const serverId = data.servers[0]?.id;
    if (!serverId) return;
    setDraft({ ...draft, rules: [...draft.rules, { id: '', serverId, kind: 'server_errors', threshold: KIND_LIMITS.server_errors.fallback, enabled: true }] });
  };
  const save = async () => {
    setBusy(true);
    const response = await fetch('/api/alerts', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(draft) });
    setBusy(false);
    if (!response.ok) { setNotice({ tone: 'danger', text: await messageOf(response) }); return; }
    setNotice({ tone: 'ok', text: t('알림 설정을 저장했습니다. 다음 확인(1분 안)부터 적용됩니다.') });
    await load(true);
  };
  const test = async () => {
    setBusy(true);
    const response = await fetch('/api/alerts/test', { method: 'POST' });
    setBusy(false);
    setNotice(response.ok ? { tone: 'ok', text: t('시험 알림을 웹훅으로 보냈습니다.') } : { tone: 'danger', text: await messageOf(response) });
    await load(false);
  };

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('관리자')} title={t('알림')} description={t('규칙을 둔 연결만 1분마다 지표를 읽어, 임계값을 넘으면 대시보드와 웹훅으로 알립니다.')} />
      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{t(notice.text)}</Notice> : null}
      {!data.monitoring ? <Notice tone="warning">{t('알림 확인이 돌고 있지 않습니다(TASTEGEO_ADMIN_ALERTS=off 이거나 관리 콘솔이 막 켜졌습니다).')}</Notice> : null}

      <Section title={t('지금 울리는 알림')} aside={data.lastCheck ? t('마지막 확인 {0}', time(data.lastCheck)) : t('아직 확인 전')}>
        {data.active.length === 0 ? <EmptyState>{t('울리는 알림이 없습니다.')}</EmptyState> : (
          <ul className="flex flex-col gap-2">
            {data.active.map((one) => {
              const rule = ruleOf(one.ruleId);
              if (!rule) return null;
              return (
                <li key={one.ruleId} className="flex flex-wrap items-center gap-2 rounded-md border border-danger/40 bg-danger/5 px-3 py-2 text-sm">
                  <BellRing size={15} className="text-danger" aria-hidden="true" />
                  <span className="font-semibold">{serverName(rule.serverId)}</span>
                  <span>{t(KIND_LABELS[rule.kind])} {t(formatValue(rule.kind, one.value))}</span>
                  <span className="text-muted">{t('임계값 {0} · {1}부터', t(formatValue(rule.kind, rule.threshold)), time(one.since))}</span>
                </li>
              );
            })}
          </ul>
        )}
      </Section>

      <Section title={t('규칙')} aside={editable ? undefined : t('관리자만 바꿉니다')}>
        {draft.rules.length === 0 ? <EmptyState>{t('규칙이 없습니다. 규칙을 더하면 그 연결을 1분마다 읽습니다.')}</EmptyState> : (
          <TableWrap label={t('알림 규칙')}>
            <thead><tr><Th>{t('연결')}</Th><Th>{t('종류')}</Th><Th>{t('임계값')}</Th><Th>{t('켜기')}</Th><Th className="w-10" /></tr></thead>
            <tbody>
              {draft.rules.map((rule, index) => {
                const limits = KIND_LIMITS[rule.kind];
                return (
                  <tr key={`${rule.id}-${index}`}>
                    <Td label={t('연결')}>
                      <select disabled={!editable} value={rule.serverId} onChange={(event) => update(index, { serverId: event.target.value })} aria-label={t('연결')} className={inputClass}>
                        {data.servers.map((one) => <option key={one.id} value={one.id}>{one.name}</option>)}
                      </select>
                    </Td>
                    <Td label={t('종류')}>
                      <select disabled={!editable} value={rule.kind} onChange={(event) => { const kind = event.target.value as AlertKind; update(index, { kind, threshold: KIND_LIMITS[kind].fallback }); }} aria-label={t('종류')} className={inputClass}>
                        {ALERT_KINDS.map((kind) => <option key={kind} value={kind}>{t(KIND_LABELS[kind])}</option>)}
                      </select>
                    </Td>
                    <Td label={t('임계값')}>
                      <span className="inline-flex items-center gap-1.5">
                        <input disabled={!editable} type="number" min={limits.min} max={limits.max} step="any" value={rule.threshold} onChange={(event) => update(index, { threshold: Number(event.target.value) })} aria-label={t('임계값')} className={`${inputClass} w-28`} />
                        <span className="text-xs text-muted">{t(limits.unit)}{rule.kind === 'unreachable' ? '' : t(' 이상')}</span>
                      </span>
                    </Td>
                    <Td label={t('켜기')}><input disabled={!editable} type="checkbox" checked={rule.enabled} onChange={(event) => update(index, { enabled: event.target.checked })} aria-label={t('켜기')} /></Td>
                    <Td>{editable ? <button type="button" onClick={() => setDraft({ ...draft, rules: draft.rules.filter((_, at) => at !== index) })} className={`${iconButtonClass} hover:text-danger`} aria-label={t('규칙 지우기')}><Trash2 size={15} /></button> : null}</Td>
                  </tr>
                );
              })}
            </tbody>
          </TableWrap>
        )}
        <p className="mt-2 text-xs text-muted">{t('오류율 · 평균 응답은 1분 사이 요청이 20건 이상일 때만 봅니다. 디스크는 타일 캐시 한도 대비, 응답 없음은 이어서 닿지 않은 시간입니다.')}</p>
        {editable ? (
          <div className="mt-4 flex flex-col gap-3">
            <label className={labelClass}>{t('웹훅 주소')}
              <input value={draft.webhookUrl} onChange={(event) => setDraft({ ...draft, webhookUrl: event.target.value })} placeholder="https://hooks.example.com/…" className={`${inputClass} w-full max-w-xl font-mono`} />
              <span className="text-xs font-normal text-muted">{t('울림 · 풀림마다 JSON 을 POST 합니다(text 필드는 Slack · Teams 에 그대로 보입니다). 비우면 화면에만 알립니다.')}</span>
            </label>
            <div className="flex flex-wrap gap-2">
              <button type="button" onClick={addRule} disabled={!data.servers.length} className={buttonClass}><Plus size={14} aria-hidden="true" />{t('규칙 더하기')}</button>
              <button type="button" onClick={() => void save()} disabled={busy || !dirty} className={primaryButtonClass}>{t('저장')}</button>
              <button type="button" onClick={() => void test()} disabled={busy || dirty || !data.hasWebhook} className={buttonClass} title={dirty ? t('먼저 저장하세요') : undefined}><Send size={14} aria-hidden="true" />{t('웹훅 시험')}</button>
            </div>
          </div>
        ) : null}
      </Section>

      <Section title={t('최근 기록')} aside={t('관리 콘솔이 켜진 뒤, 최근 100건')}>
        {data.history.length === 0 ? <EmptyState>{t('기록이 없습니다.')}</EmptyState> : (
          <TableWrap label={t('알림 기록')}>
            <thead><tr><Th>{t('시각')}</Th><Th>{t('상태')}</Th><Th>{t('연결')}</Th><Th>{t('종류')}</Th><Th className="text-right">{t('값')}</Th><Th>{t('웹훅')}</Th></tr></thead>
            <tbody>
              {data.history.map((event, index) => (
                <tr key={`${event.at}-${event.ruleId}-${index}`}>
                  <Td label={t('시각')} className="whitespace-nowrap text-xs tabular-nums">{time(event.at)}</Td>
                  <Td label={t('상태')} className={event.state === 'fired' ? 'font-semibold text-danger' : event.state === 'resolved' ? 'text-ok' : ''}>{{ fired: t('울림'), resolved: t('풀림'), test: t('시험') }[event.state]}</Td>
                  <Td label={t('연결')}>{event.state === 'test' ? '—' : event.serverName}</Td>
                  <Td label={t('종류')}>{event.state === 'test' ? '—' : t(KIND_LABELS[event.kind])}</Td>
                  <Td label={t('값')} className="text-right tabular-nums">{event.state === 'test' ? '—' : `${t(formatValue(event.kind, event.value))} / ${t(formatValue(event.kind, event.threshold))}`}</Td>
                  <Td label={t('웹훅')} className="text-xs">{event.webhookError ? <span className="text-danger">{event.webhookError}</span> : data.hasWebhook ? t('보냄') : '—'}</Td>
                </tr>
              ))}
            </tbody>
          </TableWrap>
        )}
      </Section>
    </div>
  );
}
