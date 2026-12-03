'use client';

import { useCallback, useEffect, useState } from 'react';
import { LoaderCircle, Save } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { Section } from '@/components/ui/section';
import { Loading, Notice } from '@/components/ui/notice';
import { inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';

// 담당자 정보 — 서비스 기능 문서(GetCapabilities)와 CSW 메타데이터 레코드에 실리는 연락처. 이름은 GeoServer REST 와 같다.
const FIELDS = [
  ['contactOrganization', k('기관')], ['contactPerson', k('담당자')], ['contactPosition', k('직책')],
  ['contactEmail', k('이메일')], ['contactVoice', k('전화번호')], ['contactFacsimile', k('팩스 번호')],
  ['addressCountry', k('국가')], ['addressState', k('시 · 도')], ['addressCity', k('시 · 군 · 구')],
  ['addressDeliveryPoint', k('상세 주소')], ['addressPostalCode', k('우편번호')],
] as const;

type Values = Record<string, string>;

async function errorOf(response: Response): Promise<string> {
  const body = await response.json().catch(() => null) as ApiErrorBody | null;
  return body?.message || `HTTP ${response.status}`;
}

export function ContactSettings() {
  // 연결을 바꾸면 고치던 값이 다른 서버에 저장되지 않게 양식을 새로 만든다.
  return <ContactForm key={useServers().activeId} />;
}

function ContactForm() {
  const t = useT();
  const [values, setValues] = useState<Values | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'danger'; text: string } | null>(null);

  const load = useCallback(async () => {
    const response = await fetch('/api/tastegeo/system/contact', { cache: 'no-store' }).catch(() => null);
    if (!response?.ok) { setNotice({ tone: 'danger', text: response ? await errorOf(response) : t('서버에 연결할 수 없습니다.') }); return; }
    const { contact } = await response.json() as { contact?: Values | '' };
    setValues(Object.fromEntries(FIELDS.map(([name]) => [name, (contact || {})[name] ?? ''])));
  }, [t]);
  useEffect(() => { queueMicrotask(() => void load()); }, [load]);

  const save = async () => {
    setBusy(true); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/system/contact', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ contact: values }) }).catch(() => null);
      setNotice(response?.ok ? { tone: 'ok', text: t('담당자 정보를 저장했습니다.') } : { tone: 'danger', text: response ? await errorOf(response) : t('서버에 연결할 수 없습니다.') });
    } finally { setBusy(false); }
  };

  return (
    <Section title={t('담당자 정보')} description={t('WMS · WFS · WCS · WMTS · CSW의 GetCapabilities와 CSW 메타데이터 레코드에 공개됩니다. 공개할 항목만 입력하세요.')}>
      {notice ? <div className="mb-4"><Notice tone={notice.tone} onClose={() => setNotice(null)}>{t(notice.text)}</Notice></div> : null}
      {values ? (
        <form className="flex flex-col gap-4" onSubmit={(event) => { event.preventDefault(); void save(); }}>
          <div className="grid gap-3 md:grid-cols-2">
            {FIELDS.map(([name, label]) => (
              <label key={name} className={labelClass}>{t(label)}<input type={name === 'contactEmail' ? 'email' : 'text'} value={values[name]} maxLength={250} onChange={(event) => setValues({ ...values, [name]: event.target.value })} className={inputClass} /></label>
            ))}
          </div>
          <div><button type="submit" disabled={busy} className={primaryButtonClass}>{busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Save size={14} aria-hidden="true" />}{t('저장')}</button></div>
        </form>
      ) : notice ? null : <Loading />}
    </Section>
  );
}
