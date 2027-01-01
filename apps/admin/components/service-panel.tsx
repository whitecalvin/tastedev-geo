'use client';

import { useCallback, useEffect, useState } from 'react';
import { Download, Pencil, RefreshCw, X } from 'lucide-react';
import type { ServiceId } from '@/lib/tastegeo/capabilities';
import { capabilitiesVersion, services } from '@/lib/tastegeo/capabilities';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Loading, Notice } from '@/components/ui/notice';
import { buttonClass, codeAreaClass, iconButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { readWfsSettings, validMaxFeatures, WFS_MAX_FEATURES, WFS_SERVICE_LEVELS, writeWfsSetting } from '@/lib/tastegeo/wfs-settings';
import { JsonViewer } from './json-viewer';
import { StatusBadge } from './status-badge';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { k } from '@/lib/i18n/format';

const LEVEL_LABELS: Record<typeof WFS_SERVICE_LEVELS[number], string> = { BASIC: k('조회만(BASIC)'), TRANSACTIONAL: k('조회와 편집(TRANSACTIONAL)'), COMPLETE: k('조회 · 편집 · 잠금(COMPLETE)') };

/** WFS 세부 설정 칸 — 아래 JSON 과 같은 글을 고친다. */
function WfsFields({ text, onChange }: { text: string; onChange: (text: string) => void }) {
  const t = useT();
  const values = readWfsSettings(text);
  if (!values) return <Notice tone="warning">{t('JSON 형식을 확인하세요.')}</Notice>;
  const valid = validMaxFeatures(values.maxFeatures);
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      <label className={labelClass}>{t('한 번에 내보낼 최대 피처 수')}
        <input type="number" min={1} max={WFS_MAX_FEATURES} step={1} value={values.maxFeatures} aria-invalid={!valid || undefined} onChange={(event) => onChange(writeWfsSetting(text, 'maxFeatures', event.target.value))} className={inputClass} />
        <span className={`text-xs font-normal ${valid ? 'text-muted' : 'text-danger'}`}>{valid ? t('요청이 더 많이 지정해도 이 수까지만 보냅니다. 비우면 현재 값을 유지합니다.') : t('1 이상 2147483647 이하의 정수를 입력하세요.')}</span>
      </label>
      <label className={labelClass}>{t('서비스 수준')}
        <select value={values.serviceLevel} onChange={(event) => onChange(writeWfsSetting(text, 'serviceLevel', event.target.value))} className={inputClass}>
          {values.serviceLevel ? null : <option value="">{t('고르세요')}</option>}
          {WFS_SERVICE_LEVELS.map((level) => <option key={level} value={level}>{t(LEVEL_LABELS[level])}</option>)}
        </select>
        <span className="text-xs font-normal text-muted">{t('허용하지 않는 작업은 기능 문서에서 빼고 요청도 거절합니다.')}</span>
      </label>
      <label className="inline-flex items-start gap-2 text-[13px] font-semibold sm:col-span-2">
        <input type="checkbox" checked={values.featureBounding} onChange={(event) => onChange(writeWfsSetting(text, 'featureBounding', event.target.checked))} className="mt-0.5" />
        <span>{t('피처마다 범위 포함')}<span className="block text-xs font-normal text-muted">{t('GML과 GeoJSON 응답에 피처별 범위를 넣습니다. 응답이 커집니다.')}</span></span>
      </label>
    </div>
  );
}

export function ServicePanel({ service }: { service: ServiceId }) {
  const t = useT();
  const config = services[service];
  const [settings, setSettings] = useState<unknown>(null);
  const [capabilities, setCapabilities] = useState('');
  const [capabilityVersion, setCapabilityVersion] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  // 수정 중인지와 고치던 설정 JSON 은 탭에 남는다(다시 불러와도 고치던 글은 덮어쓰지 않는다).
  const [editing, setEditing] = useTabState('servicePanel.editing', false);
  const [text, setText] = useTabState('servicePanel.draft', '');
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'warning' | 'danger'; text: string } | null>(null);

  const load = useCallback(async () => {
    setLoading(true); setError(''); setNotice(null); setCapabilityVersion('');
    try {
      const [settingsResponse, capabilityResponse] = await Promise.all([
        fetch(`/api/tastegeo/services/${service}`, { cache: 'no-store' }),
        fetch(`/api/tastegeo/services/${service}?view=capabilities`, { cache: 'no-store' }),
      ]);
      const settingsBody = await settingsResponse.text();
      const capabilityBody = await capabilityResponse.text();
      if (!settingsResponse.ok) { let parsed; try { parsed = JSON.parse(settingsBody); } catch {} throw new Error(parsed?.message ?? settingsBody); }
      setSettings(JSON.parse(settingsBody));
      setCapabilities(capabilityResponse.ok ? capabilityBody : '');
      const version = capabilityResponse.ok ? capabilitiesVersion(capabilityBody, service) : null;
      const valid = Boolean(version);
      setCapabilityVersion(version ?? '');
      if (!capabilityResponse.ok || !valid) setNotice({ tone: 'warning', text: t('Capabilities 를 가져오지 못했습니다. 설정 조회는 쓸 수 있습니다.') });
      return Boolean(capabilityResponse.ok && valid);
    } catch (caught) { setError(caught instanceof Error ? caught.message : t('서비스 정보를 불러오지 못했습니다.')); }
    finally { setLoading(false); }
  }, [service, t]);
  useEffect(() => { queueMicrotask(() => void load()); }, [load]);

  const wfs = service === 'wfs' && editing ? readWfsSettings(text) : null;
  const invalid = wfs !== null && !validMaxFeatures(wfs.maxFeatures);
  const save = async () => {
    if (invalid) return;
    setSaving(true); setNotice(null);
    try {
      const payload = JSON.parse(text);
      const response = await fetch(`/api/tastegeo/services/${service}`, { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(payload) });
      const body = await response.text(); if (!response.ok) { let parsed; try { parsed = JSON.parse(body); } catch {} throw new Error(parsed?.message ?? body); }
      setEditing(false); if (await load()) setNotice({ tone: 'ok', text: t('서비스 설정을 저장했습니다.') });
    } catch (caught) { setNotice({ tone: 'danger', text: caught instanceof Error ? caught.message : t('저장하지 못했습니다.') }); }
    finally { setSaving(false); }
  };
  const download = () => { const blob = new Blob([capabilities], { type: 'application/xml' }); const url = URL.createObjectURL(blob); const link = document.createElement('a'); link.href = url; link.download = `${service}-capabilities.xml`; link.click(); URL.revokeObjectURL(url); };

  return (
    <div className="flex flex-col gap-8">
      <PageHeader
        eyebrow={t('서비스')}
        title={t('{0} 서비스', config.label)}
        description={t('서비스 설정과 실제 GetCapabilities 응답을 확인합니다. 서버가 광고하지 않는 확장 기능은 이 화면에서 켜지 않습니다.')}
        status={loading ? null : error ? <StatusBadge state="offline" label={t('사용 불가')} /> : <StatusBadge state="healthy" label={t('REST 설정 사용 가능')} />}
        meta={[{ label: t('판'), value: capabilityVersion || '—' }]}
      >
        <button type="button" onClick={() => void load()} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />{t('새로고침')}</button>
      </PageHeader>

      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{t(notice.text)}</Notice> : null}

      {loading ? <Loading /> : error ? <Notice tone="danger" title={t('서비스 사용 불가')}>{t(error)}</Notice> : (
        <div className="grid gap-8 xl:grid-cols-[.9fr_1.1fr]">
          <Section title={t('서비스 설정')} aside={editing ? null : <button type="button" onClick={() => { setText(JSON.stringify(settings, null, 2)); setEditing(true); }} className="inline-flex items-center gap-1 text-accent hover:underline"><Pencil size={12} aria-hidden="true" />{t('수정')}</button>}>
            {editing ? (
              <div className="flex flex-col gap-3">
                {service === 'wfs' ? <WfsFields text={text} onChange={setText} /> : null}
                <textarea value={text} onChange={(event) => setText(event.target.value)} onKeyDown={(event) => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') { event.preventDefault(); if (!saving) void save(); } }} title={t('Ctrl+S 저장')} spellCheck={false} aria-label={t('{0} 설정 JSON', config.label)} className={`${codeAreaClass} h-[430px]`} />
                <div className="flex justify-end gap-2">
                  <button type="button" onClick={() => setEditing(false)} className={buttonClass}><X size={14} aria-hidden="true" />{t('취소')}</button>
                  <button type="button" onClick={() => void save()} disabled={saving || invalid} className={primaryButtonClass}>{saving ? t('저장 중…') : t('설정 저장')}</button>
                </div>
              </div>
            ) : <JsonViewer value={settings} className="h-[430px]" />}
          </Section>
          <Section title="GetCapabilities" aside={capabilities ? <span className="inline-flex items-center gap-2">{capabilityVersion || '—'} · XML<button type="button" onClick={download} className={`${iconButtonClass} !size-7`} aria-label={t('Capabilities 내려받기')}><Download size={14} /></button></span> : <StatusBadge state="unknown" label={t('응답 없음')} />}>
            {capabilities
              ? <pre className="h-[430px] overflow-auto border border-line bg-[var(--bg-deep)] p-3 font-mono text-[11px] leading-5 text-[var(--ink-soft)]">{capabilities}</pre>
              : <EmptyState>{t('Capabilities 응답이 없습니다. 서비스가 꺼져 있거나 쓸 수 없습니다.')}</EmptyState>}
          </Section>
        </div>
      )}
    </div>
  );
}
