'use client';

import { useState } from 'react';
import { Notice } from '@/components/ui/notice';
import { inputClass, labelClass, primaryButtonClass } from '@/lib/ui';

/** 관리자 비밀번호 바꾸기 서식 — POST /api/auth/password. 성공하면 이 브라우저는 새 세션으로 계속 쓴다. */
export function PasswordForm({ minLength }: { minLength: number }) {
  const [pending, setPending] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; message: string } | null>(null);

  async function submit(form: HTMLFormElement) {
    const data = new FormData(form);
    setPending(true);
    setResult(null);
    try {
      const response = await fetch('/api/auth/password', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          currentPassword: String(data.get('currentPassword') ?? ''),
          newPassword: String(data.get('newPassword') ?? ''),
          confirmPassword: String(data.get('confirmPassword') ?? ''),
        }),
      });
      const body = (await response.json().catch(() => ({}))) as { message?: string };
      setResult({ ok: response.ok, message: body.message ?? (response.ok ? '비밀번호를 바꿨습니다.' : '비밀번호를 바꾸지 못했습니다.') });
      if (response.ok) form.reset();
    } catch {
      setResult({ ok: false, message: '서버에 닿지 못했습니다. 잠시 뒤 다시 시도하세요.' });
    } finally {
      setPending(false);
    }
  }

  return (
    <form
      className="flex max-w-md flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        void submit(event.currentTarget);
      }}
    >
      {result ? <Notice tone={result.ok ? 'ok' : 'danger'} onClose={() => setResult(null)}>{result.message}</Notice> : null}
      <label className={labelClass}>
        지금 비밀번호
        <input name="currentPassword" type="password" autoComplete="current-password" required maxLength={512} className={inputClass} />
      </label>
      <label className={labelClass}>
        새 비밀번호
        <input name="newPassword" type="password" autoComplete="new-password" required minLength={minLength} maxLength={512} className={inputClass} />
        <span className="text-xs font-normal text-muted">{minLength}자 이상. 지금 비밀번호와 달라야 합니다.</span>
      </label>
      <label className={labelClass}>
        새 비밀번호 확인
        <input name="confirmPassword" type="password" autoComplete="new-password" required minLength={minLength} maxLength={512} className={inputClass} />
      </label>
      <div>
        <button type="submit" disabled={pending} className={primaryButtonClass}>{pending ? '바꾸는 중…' : '비밀번호 바꾸기'}</button>
      </div>
    </form>
  );
}
