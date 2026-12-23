'use client';
import { useCallback, useEffect, useRef, useState } from 'react';
import type { RuntimeDiagnostics as Snapshot } from '@/lib/system/diagnostics';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass } from '@/lib/ui';
import { useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';

export function RuntimeDiagnostics() {
  const t = useT();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [message, setMessage] = useState('');
  const [busy, setBusy] = useState(false);
  const pending = useRef<AbortController | null>(null);
  const read = useCallback(async () => {
    pending.current?.abort();
    const controller = new AbortController(); pending.current = controller;
    setBusy(true); setMessage(''); setSnapshot(null);
    try {
      const response = await fetch('/api/system/diagnostics', { cache: 'no-store', signal: controller.signal });
      if (controller.signal.aborted) return;
      if (!response.ok) { setMessage(response.status === 403 ? k('실행 상태 점검은 관리자만 조회할 수 있습니다.') : response.status === 409 ? k('이 장비의 기본 TASTEGEO 연결에서 점검하세요.') : k('실행 상태를 확인하지 못했습니다. 로그인과 연결을 확인하세요.')); return; }
      const body = await response.json() as Snapshot;
      if (!controller.signal.aborted) setSnapshot(body);
    } catch { if (!controller.signal.aborted) setMessage(k('실행 상태를 확인하지 못했습니다. 로그인과 연결을 확인하세요.')); }
    finally { if (!controller.signal.aborted) setBusy(false); }
  }, []);
  useEffect(() => { let active = true; queueMicrotask(() => { if (active) void read(); }); return () => { active = false; pending.current?.abort(); }; }, [read]);
  const sampleLabels = { ready: k('준비됨'), unregistered: k('등록 필요'), missing: k('파일 확인 필요'), unconfigured: k('경로 설정 확인 필요'), unknown: k('확인 불가') };
  return <Section title={t('설치·실행 상태 점검')} aside={t('이 장비')}>
    <div className="flex flex-col gap-3">
      <div><button type="button" className={buttonClass} disabled={busy} onClick={() => void read()}>{t(busy ? k('점검 중…') : k('다시 점검'))}</button></div>
      {message ? <Notice tone="warning">{t(message)}</Notice> : null}
      {snapshot ? <>
        <p className="text-sm">{t('설치 버전')}: <span className="font-mono">{snapshot.installedVersion ?? '—'}</span> · {t('응답 서버 버전')}: <span className="font-mono">{snapshot.runningVersion ?? '—'}</span></p>
        <p className="text-sm">{t('샘플 준비 상태')}: {t(sampleLabels[snapshot.sampleState])}</p>
        {snapshot.issues.length ? snapshot.issues.map((issue) => <Notice key={issue.code} tone="warning"><span className="block font-medium">{t(issue.message)}</span><span className="block mt-1">{t(issue.action)}</span></Notice>) : <Notice tone="ok">{t('설치·실행 버전과 샘플 준비 상태가 일치합니다.')}</Notice>}
      </> : null}
    </div>
  </Section>;
}
