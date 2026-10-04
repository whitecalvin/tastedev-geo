'use client';

import { useState } from 'react';
import { Check, Copy, KeyRound } from 'lucide-react';
import type { FirstPasswordHint as Hint } from '@/lib/auth/first-password';
import { useT } from '@/lib/i18n/client';

/** 로그인 화면의 첫 비밀번호 안내 — 이 장비의 운영체제에 맞는 확인 명령과 복사 단추(lib/auth/first-password.ts). */
export function FirstPasswordHint({ hint }: { hint: Hint }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  const copy = () => {
    void navigator.clipboard?.writeText(hint.command).then(() => { setCopied(true); window.setTimeout(() => setCopied(false), 2000); }).catch(() => undefined);
  };
  const where = { windows: t('Windows — 관리자 PowerShell 에서'), linux: t('Linux — 터미널에서'), macos: t('macOS — 터미널에서') }[hint.platform];
  return (
    <div className="mt-5 rounded-md border border-line bg-[var(--bg-row)] px-3.5 py-3 text-[13px]">
      <p className="flex items-center gap-1.5 font-semibold"><KeyRound size={14} aria-hidden="true" className="text-accent" />{t('처음 로그인하나요?')}</p>
      <p className="mt-1 leading-relaxed text-muted">{t('아이디는 {0} 입니다. 첫 비밀번호는 설치 때 이 장비에 만들어졌습니다. {1} 다음 명령으로 확인하세요.', hint.username, where)}</p>
      <div className="mt-2 flex items-center gap-1 rounded border border-line bg-surface">
        <code className="min-w-0 flex-1 overflow-x-auto whitespace-nowrap px-2.5 py-2 font-mono text-[12px]">{hint.command}</code>
        <button type="button" onClick={copy} title={t('명령 복사')} aria-label={t('명령 복사')} className="grid size-8 shrink-0 place-items-center text-muted hover:text-ink">
          {copied ? <Check size={14} aria-hidden="true" className="text-ok" /> : <Copy size={14} aria-hidden="true" />}
        </button>
      </div>
      <p className="mt-2 text-xs leading-relaxed text-muted">{t('로그인한 뒤 시스템 › 관리자 계정에서 비밀번호를 바꾸세요. 바꾸면 이 안내는 사라집니다.')}</p>
    </div>
  );
}
