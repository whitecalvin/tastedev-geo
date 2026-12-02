'use client';

import { useCallback, useEffect, useState } from 'react';
import { Plus, Save } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { FLOW_TARGETS, FLOW_UNITS, PROBLEM_LABELS, putRule, ruleLine, TARGET_LABELS, type ControlFlow, type FlowForm, type FlowProblem, type FlowTarget } from '@/lib/tastegeo/control-flow';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Loading, Notice } from '@/components/ui/notice';
import { TableWrap, Td, Th } from '@/components/ui/table';
import { activeServer, useServers } from '@/components/servers/server-store';
import { buttonClass, codeAreaClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

const EMPTY: FlowForm = { target: 'service', service: 'wms', request: '', name: '', value: '', unit: 's', delay: '' };
const SERVICES = ['wms', 'wfs', 'wcs', 'wps', 'gwc', 'features', 'tiles', 'maps'] as const;
const OGC_API = new Set(['features', 'tiles', 'maps']);

async function messageOf(response: Response): Promise<string> {
  const body = await response.json().catch(() => null) as ApiErrorBody | null;
  return body?.message ?? `HTTP ${response.status}`;
}

/** 요청 제한 — 서비스 · 사용자 · 역할 · IP 주소별 동시 요청과 기간당 요청 수를 정하고, 규칙별 현황을 본다. */
export function ControlFlowPanel() {
  const t = useT();
  const servers = useServers();
  const server = activeServer(servers);
  const [data, setData] = useState<ControlFlow | null>(null);
  const [missing, setMissing] = useState(false);
  // 고치던 본문 — 고치기 시작할 때의 서버 본문(base)과 함께 두어, 그사이 바뀐 규칙을 덮지 않는다.
  const [draft, setDraft] = useTabState<{ base: string; text: string } | null>('control-flow.draft', null);
  const [form, setForm] = useState<FlowForm>(EMPTY);
  const [problems, setProblems] = useState<FlowProblem[]>([]);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);
  const [busy, setBusy] = useState(false);

  const tastegeo = server?.kind === 'tastegeo';
  const load = useCallback(async () => {
    const response = await fetch('/api/tastegeo/control-flow', { cache: 'no-store' }).catch(() => null);
    if (response?.ok) { setData(await response.json() as ControlFlow); setMissing(false); return; }
    if (response?.status === 404) { setMissing(true); return; }
    setNotice({ tone: 'danger', text: response ? await messageOf(response) : t('관리 콘솔에 닿지 못했습니다.') });
  }, [t]);
  useEffect(() => {
    if (!tastegeo) return;
    queueMicrotask(() => void load());
    const timer = window.setInterval(() => { if (document.visibilityState === 'visible') void load(); }, 5_000);
    return () => window.clearInterval(timer);
  }, [load, tastegeo, servers.activeId]);

  const header = <PageHeader eyebrow={t('시스템')} title={t('요청 제한')} description={t('지도 서비스의 동시 요청 수와 기간당 요청 수를 제한합니다. 한도를 넘은 요청은 차례를 기다리며, 관리 화면과 REST에는 적용되지 않습니다.')} />;
  if (server && !tastegeo) return <div className="flex flex-col gap-6">{header}<Notice tone="accent">{t('요청 제한은 TASTEGEO 연결에서만 설정합니다. GeoServer는 control-flow 확장의 controlflow.properties 파일을 직접 편집하세요.')}</Notice></div>;
  if (missing) return <div className="flex flex-col gap-6">{header}<Notice tone="warning">{t('이 서버 버전은 요청 제한을 지원하지 않습니다. 서버를 업데이트하세요.')}</Notice></div>;
  if (!data) return <div className="flex flex-col gap-6">{header}{notice ? <Notice tone={notice.tone}>{notice.text}</Notice> : <Loading />}</div>;

  const text = draft?.text ?? data.text;
  const dirty = draft !== null && draft.text !== data.text;
  const edit = (next: string) => { setProblems([]); setDraft((current) => ({ base: current?.base ?? data.text, text: next })); };
  const set = (change: Partial<FlowForm>) => setForm((current) => ({ ...current, ...change }));
  const line = ruleLine(form);
  const rate = form.target === 'user-rate' || form.target === 'ip-rate';
  const addresses = form.target === 'blacklist' || form.target === 'whitelist';
  const shown = problems.length > 0 ? problems : dirty ? [] : data.problems;
  const lines = text.split(/\r?\n/);
  const number = (value = 0) => value.toLocaleString(currentTag());

  const save = async () => {
    setBusy(true); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/control-flow', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ text, previous: draft?.base ?? data.text }) });
      if (response.ok) {
        setData(await response.json() as ControlFlow); setDraft(null); setProblems([]);
        setNotice({ tone: 'ok', text: t('요청 제한을 저장하고 적용했습니다.') });
        return;
      }
      const body = await response.json().catch(() => null) as (ApiErrorBody & { problems?: FlowProblem[] }) | null;
      if (body?.problems) { setProblems(body.problems); setNotice({ tone: 'danger', text: t('규칙에 문제가 있어 저장하지 않았습니다.') }); return; }
      const changed = response.status === 409 && body?.code === 'UPSTREAM_ERROR';
      setNotice({ tone: 'danger', text: changed ? t('편집하는 동안 서버의 규칙이 바뀌었습니다. 편집을 취소하고 다시 시작하세요.') : body?.message ?? `HTTP ${response.status}` });
    } catch { setNotice({ tone: 'danger', text: t('관리 콘솔에 닿지 못했습니다.') }); } finally { setBusy(false); }
  };

  return (
    <div className="flex flex-col gap-6">
      {header}
      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{notice.text}</Notice> : null}
      {!data.configurable ? <Notice tone="warning">{t('서버에 데이터 디렉터리가 없어 요청 제한을 저장할 수 없습니다.')}</Notice> : null}

      <Section title={t('규칙별 현황')} aside={t('5초마다 새로 고침')}>
        {data.rules.length === 0 ? <EmptyState>{t('적용 중인 규칙이 없습니다.')}</EmptyState> : (
          <TableWrap label={t('규칙별 현황')}>
            <thead><tr><Th>{t('규칙')}</Th><Th>{t('한도')}</Th><Th>{t('실행 중')}</Th><Th>{t('대기')}</Th><Th>{t('거부')}</Th></tr></thead>
            <tbody>
              {data.rules.map((rule) => (
                <tr key={rule.key}>
                  <Td label={t('규칙')} className="break-all font-mono">{rule.key}</Td>
                  <Td label={t('한도')}>{rule.kind === 'rate' ? t('{0}초에 {1}개', number(rule.windowSeconds ?? 1), number(rule.limit)) : number(rule.limit)}</Td>
                  <Td label={t('실행 중')}>{rule.kind === 'rate' ? '—' : number(rule.active)}</Td>
                  <Td label={t('대기')}>{rule.kind === 'rate' ? '—' : number(rule.waiting)}</Td>
                  <Td label={t('거부')}><span className={rule.refused > 0 ? 'font-semibold text-warning' : ''}>{number(rule.refused)}</span></Td>
                </tr>
              ))}
            </tbody>
          </TableWrap>
        )}
      </Section>

      <Section title={t('규칙 편집')} description={t('데이터 디렉터리의 {0} 파일입니다. GeoServer의 control-flow 확장과 같은 형식이므로 기존 파일의 내용을 붙여 넣을 수 있습니다.', data.file)}>
        <form className="mb-3 flex flex-wrap items-end gap-3" onSubmit={(event) => { event.preventDefault(); if (line) { edit(putRule(text, line)); set({ value: '', name: '' }); } }}>
          <label className={labelClass}>{t('제한 대상')}
            <select className={inputClass} value={form.target} onChange={(event) => set({ target: event.target.value as FlowTarget, value: '', name: '' })}>
              {FLOW_TARGETS.map((target) => <option key={target} value={target}>{t(TARGET_LABELS[target])}</option>)}
            </select>
          </label>
          {form.target === 'service' || rate ? (
            <label className={labelClass}>{t('서비스')}
              <select className={inputClass} value={form.service} onChange={(event) => set({ service: event.target.value })}>
                <option value="">{t('모든 서비스')}</option>
                {SERVICES.map((one) => <option key={one} value={one}>{one === 'gwc' ? t('타일 캐시') : OGC_API.has(one) ? `OGC API ${one}` : one.toUpperCase()}</option>)}
              </select>
            </label>
          ) : null}
          {(form.target === 'service' || rate) && form.service ? <label className={labelClass}>{t('요청(비우면 모두)')}<input className={inputClass} value={form.request} onChange={(event) => set({ request: event.target.value })} placeholder="GetMap" /></label> : null}
          {form.target === 'role' || form.target === 'address' ? <label className={labelClass}>{form.target === 'role' ? t('역할') : t('IP 주소')}<input className={inputClass} value={form.name} onChange={(event) => set({ name: event.target.value })} /></label> : null}
          <label className={labelClass}>{addresses ? t('IP 주소(쉼표로 구분, CIDR 가능)') : form.target === 'timeout' ? t('시간(초)') : rate ? t('요청 수') : t('동시 요청 수')}
            <input className={`${inputClass} ${addresses ? 'w-72' : 'w-28'}`} type={addresses ? 'text' : 'number'} min={form.target === 'timeout' ? 0 : 1} value={form.value} onChange={(event) => set({ value: event.target.value })} />
          </label>
          {rate ? (
            <>
              <label className={labelClass}>{t('기간')}
                <select className={inputClass} value={form.unit} onChange={(event) => set({ unit: event.target.value })}>{Object.entries(FLOW_UNITS).map(([unit, label]) => <option key={unit} value={unit}>{t(label)}</option>)}</select>
              </label>
              <label className={labelClass}>{t('초과 시 지연(초, 비우면 거부)')}<input className={`${inputClass} w-28`} type="number" min={1} value={form.delay} onChange={(event) => set({ delay: event.target.value })} /></label>
            </>
          ) : null}
          <button type="submit" className={buttonClass} disabled={!line}><Plus size={15} aria-hidden="true" />{t('규칙 추가')}</button>
        </form>
        <textarea aria-label={t('규칙 본문')} className={codeAreaClass} rows={Math.min(24, Math.max(8, lines.length + 1))} spellCheck={false} value={text} onChange={(event) => edit(event.target.value)} />
        {shown.length > 0 ? (
          <ul aria-label={t('규칙 문제')} className="mt-2 flex flex-col gap-1 text-[13px] text-danger">
            {shown.map((problem) => <li key={problem.line}>{t('{0}번째 줄', problem.line)} — {t(PROBLEM_LABELS[problem.code] ?? problem.code)} <code className="break-all">{lines[problem.line - 1]?.trim()}</code></li>)}
          </ul>
        ) : null}
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <button type="button" className={primaryButtonClass} disabled={busy || !dirty || !data.configurable} onClick={() => void save()}><Save size={15} aria-hidden="true" />{t('저장하고 적용')}</button>
          <button type="button" className={buttonClass} disabled={busy || draft === null} onClick={() => { setDraft(null); setProblems([]); setNotice(null); }}>{t('편집 취소')}</button>
          <p className="text-xs text-muted">{data.timeoutSeconds === null ? t('최대 대기 시간을 정하지 않으면 서버의 요청 제한 시간({0}초)까지 기다립니다.', data.requestTimeoutSeconds) : t('최대 {0}초 기다린 뒤 503으로 응답합니다.', data.timeoutSeconds)}</p>
        </div>
      </Section>
    </div>
  );
}
