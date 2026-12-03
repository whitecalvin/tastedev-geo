'use client';

import { useCallback, useEffect, useState } from 'react';
import { RefreshCw } from 'lucide-react';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Loading, Notice } from '@/components/ui/notice';
import { buttonClass, dangerButtonClass, dangerSolidButtonClass, dialogClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { JsonViewer } from './json-viewer';
import { ContactSettings } from './contact-settings';
import { useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';

type SystemSection = 'status' | 'settings' | 'logging' | 'security' | 'operations';
const labels: Record<SystemSection, { title: string; description: string }> = {
  status: { title: k('시스템 상태'), description: k('TASTEGEO 런타임과 의존성 상태를 확인합니다.') },
  settings: { title: k('전역 설정'), description: k('서비스 담당자 정보를 편집하고 서버가 공개하는 전역 설정을 조회합니다.') },
  logging: { title: k('로깅'), description: k('현재 적용된 로깅 프로파일을 확인합니다.') },
  security: { title: k('보안'), description: k('카탈로그 접근 모드와 역할 정보를 확인합니다.') },
  operations: { title: k('운영 작업'), description: k('카탈로그 Reload 와 Reset 을 신중하게 실행합니다.') },
};
const operations = {
  RELOAD: { title: k('카탈로그 Reload'), text: k('영속 설정을 다시 읽고 활성 카탈로그에 원자적으로 적용합니다.') },
  RESET: { title: k('카탈로그 Reset'), text: k('런타임 카탈로그 상태를 초기 기준으로 되돌립니다. 진행 중인 요청에 영향을 줄 수 있습니다.') },
} as const;

export function SystemPanel({ section }: { section: SystemSection }) {
  const t = useT();
  const meta = labels[section];
  const [value, setValue] = useState<unknown>(null);
  const [roles, setRoles] = useState<unknown>(null);
  const [loading, setLoading] = useState(section !== 'operations');
  const [error, setError] = useState('');
  const [operation, setOperation] = useState<'RELOAD' | 'RESET' | null>(null);
  const [confirmation, setConfirmation] = useState('');
  const [running, setRunning] = useState(false);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);

  const load = useCallback(async () => {
    if (section === 'operations') return;
    setLoading(true); setError('');
    try {
      const response = await fetch(`/api/tastegeo/system/${section}`, { cache: 'no-store' }); const body = await response.json(); if (!response.ok) throw body; setValue(body);
      if (section === 'security') { const rolesResponse = await fetch('/api/tastegeo/system/roles', { cache: 'no-store' }); if (rolesResponse.ok) setRoles(await rolesResponse.json()); }
    } catch (caught) { setError((caught as { message?: string }).message ?? t('시스템 정보를 불러오지 못했습니다.')); }
    finally { setLoading(false); }
  }, [section, t]);
  useEffect(() => { queueMicrotask(() => void load()); }, [load]);

  const execute = async () => {
    if (!operation || confirmation !== operation) return;
    setRunning(true); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/system/operations', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ confirmation: operation }) });
      const body = await response.text(); if (!response.ok) { let parsed; try { parsed = JSON.parse(body); } catch {} throw new Error(parsed?.message ?? body); }
      setNotice({ tone: 'ok', text: t('{0} 작업을 마쳤습니다. 서버 준비 상태를 다시 확인하세요.', operation) }); setOperation(null); setConfirmation('');
    } catch (caught) { setNotice({ tone: 'danger', text: caught instanceof Error ? caught.message : t('작업에 실패했습니다.') }); }
    finally { setRunning(false); }
  };

  return (
    <div className="flex flex-col gap-8">
      <PageHeader eyebrow={t('시스템')} title={t(meta.title)} description={t(meta.description)}>
        {section !== 'operations' ? <button type="button" onClick={() => void load()} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />{t('새로고침')}</button> : null}
      </PageHeader>

      {notice ? <Notice tone={notice.tone} onClose={() => setNotice(null)}>{t(notice.text)}</Notice> : null}

      {section === 'settings' ? <ContactSettings /> : null}
      {section === 'operations' ? (
        <div className="grid gap-8 md:grid-cols-2">
          {(['RELOAD', 'RESET'] as const).map((action) => (
            <Section key={action} title={t(operations[action].title)}>
              <p className="text-sm leading-relaxed text-muted">{t(operations[action].text)}</p>
              <button type="button" onClick={() => { setOperation(action); setConfirmation(''); }} className={`mt-4 ${action === 'RESET' ? dangerButtonClass : primaryButtonClass}`}>{action} {t('준비')}</button>
            </Section>
          ))}
        </div>
      ) : loading ? <Loading /> : error ? <Notice tone="danger" title={t('불러오지 못했습니다')}>{t(error)}</Notice> : (
        <div className={`grid gap-8 ${section === 'security' ? 'xl:grid-cols-2' : ''}`}>
          <Section title={t('{0} 응답', t(meta.title))}><JsonViewer value={value} className="max-h-[620px] min-h-72" /></Section>
          {section === 'security' ? <Section title={t('보안 역할')}><JsonViewer value={roles ?? { availability: t('사용 불가') }} className="max-h-[620px] min-h-72" /></Section> : null}
        </div>
      )}

      {operation ? <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4">
        <section role="alertdialog" aria-modal="true" aria-label={t('{0} 실행 확인', operation)} className={`${dialogClass} ${operation === 'RESET' ? 'border-danger' : 'border-line-strong'}`}>
          <div className="flex flex-col gap-4 p-5">
            <h2 className="text-lg font-bold tracking-[-0.01em]">{t(operations[operation].title)} {t('실행')}</h2>
            <p className="text-sm text-muted">{t('작업 중 설정이나 요청 처리에 영향을 줄 수 있습니다.')}</p>
            <label className={labelClass}><span>{t('확인을 위해')} <code className="rounded-sm bg-head px-1 font-mono">{operation}</code> {t('를 입력하세요')}</span><input value={confirmation} onChange={(event) => setConfirmation(event.target.value)} autoComplete="off" className={`${inputClass} font-mono`} /></label>
            <div className="flex flex-wrap justify-end gap-2">
              <button type="button" onClick={() => setOperation(null)} className={buttonClass}>{t('취소')}</button>
              <button type="button" disabled={confirmation !== operation || running} onClick={() => void execute()} className={operation === 'RESET' ? dangerSolidButtonClass : primaryButtonClass}>{running ? t('실행 중…') : t('실행')}</button>
            </div>
          </div>
        </section>
      </div> : null}
    </div>
  );
}
