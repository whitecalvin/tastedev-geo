'use client';

import { useCallback, useEffect, useState } from 'react';
import { KeyRound, LoaderCircle, Plus, Trash2, UserCheck, UserX } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { ROLE_LABEL, ROLE_TEXT, ROLES, type Role } from '@/lib/auth/roles';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { Badge } from '@/components/ui/badge';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, dangerSolidButtonClass, dialogClass, iconButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { useT } from '@/lib/i18n/client';

type Operator = { id: string; username: string; displayName: string; role: Role; disabled: boolean; createdAt: string; updatedAt: string; builtin: boolean };
type Listing = { editable: boolean; builtin: { username: string; displayName: string; role: Role }; users: Operator[] };

const PASSWORD_MIN = 12;

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.trim().slice(0, 300) || `HTTP ${response.status}`; }
}

/** 첫 비밀번호 — 사람이 옮겨 적기 쉬운 글자로 16자. */
function suggestPassword(): string {
  const letters = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789';
  const values = crypto.getRandomValues(new Uint32Array(16));
  return [...values].map((value) => letters[value % letters.length]).join('');
}

/**
 * 운영자 계정 — 주 관리자(admin.env) 말고 더 둘 사람들의 역할 · 막기 · 비밀번호 다시 정하기 · 지우기(관리자만).
 * 역할은 다음 요청부터 듣고, 막거나 비밀번호를 바꾸면 그 사람의 로그인은 바로 끝난다.
 */
export function Operators({ me }: { me: string }) {
  const t = useT();
  const [listing, setListing] = useState<Listing | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [draft, setDraft] = useState({ username: '', displayName: '', role: 'viewer' as Role, password: '' });
  const [busy, setBusy] = useState(false);
  const [resetting, setResetting] = useState<{ user: Operator; password: string } | null>(null);
  const [removing, setRemoving] = useState<Operator | null>(null);

  const load = useCallback(async () => {
    const response = await fetch('/api/users', { cache: 'no-store' });
    if (!response.ok) { setError(await errorOf(response)); return; }
    setListing(await response.json() as Listing);
  }, []);
  useEffect(() => { queueMicrotask(() => void load()); }, [load]);

  const send = async (url: string, init: RequestInit, done: string) => {
    setBusy(true); setError(null); setNotice(null);
    try {
      const response = await fetch(url, { ...init, headers: { 'content-type': 'application/json' } });
      if (!response.ok) { setError(await errorOf(response)); return false; }
      setNotice(done); await load(); return true;
    } finally { setBusy(false); }
  };

  const add = async () => {
    if (draft.password.length < PASSWORD_MIN) { setError(t('첫 비밀번호는 {0}자 이상입니다.', PASSWORD_MIN)); return; }
    if (await send('/api/users', { method: 'POST', body: JSON.stringify(draft) }, t('「{0}」 계정을 만들었습니다. 첫 비밀번호를 그 사람에게 따로 전하세요.', draft.username))) {
      setAdding(false); setDraft({ username: '', displayName: '', role: 'viewer', password: '' });
    }
  };

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('관리자')} title={t('운영자 계정')} description={t('이 관리 콘솔에 로그인할 사람과 그 역할입니다. 역할을 바꾸면 다음 요청부터, 막거나 비밀번호를 바꾸면 그 사람의 로그인이 바로 끝납니다.')}>
        <button type="button" onClick={() => { setAdding(true); setDraft((current) => ({ ...current, password: suggestPassword() })); }} disabled={!listing?.editable} className={primaryButtonClass}><Plus size={14} aria-hidden="true" />{t('계정 더하기')}</button>
      </PageHeader>
      {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
      {notice ? <Notice tone="ok" onClose={() => setNotice(null)}>{notice}</Notice> : null}
      {listing && !listing.editable ? <Notice tone="warning">{t('계정 파일 자리가 없어 계정을 더할 수 없습니다. admin.env 에 TASTEGEO_ADMIN_USERS_FILE(또는 TASTEGEO_ADMIN_CREDENTIALS_FILE)을 넣으세요.')}</Notice> : null}

      <Section title={t('역할')}>
        <dl className="grid gap-2 text-sm md:grid-cols-3">
          {ROLES.map((role) => <div key={role} className="rounded-md border border-line px-3 py-2"><dt className="font-semibold">{t(ROLE_LABEL[role])}</dt><dd className="mt-1 text-xs leading-relaxed text-muted">{t(ROLE_TEXT[role])}</dd></div>)}
        </dl>
      </Section>

      <Section title={t('계정')} aside={listing ? t('{0}명', listing.users.length + 1) : undefined}>
        {!listing ? <p className="flex items-center gap-2 text-sm text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('불러오는 중…')}</p> : (
          <TableWrap label={t('운영자 계정')}>
            <thead><tr><Th>{t('아이디')}</Th><Th>{t('표시 이름')}</Th><Th>{t('역할')}</Th><Th>{t('상태')}</Th><Th className="w-40 text-right">{t('작업')}</Th></tr></thead>
            <tbody>
              <tr>
                <Td label={t('아이디')} className="font-mono text-xs">{listing.builtin.username}</Td>
                <Td label={t('표시 이름')}>{listing.builtin.displayName}</Td>
                <Td label={t('역할')}><Badge tone="accent">{t('주 관리자')}</Badge></Td>
                <Td label={t('상태')} className="text-xs text-muted">{t('admin.env · 지울 수 없음')}</Td>
                <Td label={t('작업')} />
              </tr>
              {listing.users.map((user) => {
                const self = user.username === me;
                return (
                  <tr key={user.id} className={user.disabled ? 'opacity-60' : ''}>
                    <Td label={t('아이디')} className="font-mono text-xs">{user.username}{self ? <span className="ml-1.5 text-muted">{t('(나)')}</span> : null}</Td>
                    <Td label={t('표시 이름')}>{user.displayName}</Td>
                    <Td label={t('역할')}>
                      <select value={user.role} disabled={busy || self} onChange={(event) => void send(`/api/users/${user.id}`, { method: 'PUT', body: JSON.stringify({ role: event.target.value }) }, t('「{0}」의 역할을 {1}(으)로 바꿨습니다.', user.username, t(ROLE_LABEL[event.target.value as Role])))} aria-label={t('{0} 역할', user.username)} className={`${inputClass} !h-8`}>
                        {ROLES.map((role) => <option key={role} value={role}>{t(ROLE_LABEL[role])}</option>)}
                      </select>
                    </Td>
                    <Td label={t('상태')}>{user.disabled ? <Badge tone="danger">{t('막힘')}</Badge> : <Badge tone="ok">{t('쓰는 중')}</Badge>}</Td>
                    <Td label={t('작업')} className="text-right">
                      <span className="inline-flex gap-1">
                        <button type="button" disabled={busy || self} onClick={() => void send(`/api/users/${user.id}`, { method: 'PUT', body: JSON.stringify({ disabled: !user.disabled }) }, user.disabled ? t('「{0}」을 다시 쓰게 했습니다.', user.username) : t('「{0}」을 막았습니다. 그 사람의 로그인은 끝났습니다.', user.username))} title={user.disabled ? t('다시 쓰기') : t('막기')} aria-label={user.disabled ? t('{0} 다시 쓰기', user.username) : t('{0} 막기', user.username)} className={iconButtonClass}>
                          {user.disabled ? <UserCheck size={15} aria-hidden="true" /> : <UserX size={15} aria-hidden="true" />}
                        </button>
                        <button type="button" disabled={busy} onClick={() => setResetting({ user, password: suggestPassword() })} title={t('비밀번호 다시 정하기')} aria-label={t('{0} 비밀번호 다시 정하기', user.username)} className={iconButtonClass}><KeyRound size={15} aria-hidden="true" /></button>
                        <button type="button" disabled={busy || self} onClick={() => setRemoving(user)} title={t('지우기')} aria-label={t('{0} 지우기', user.username)} className={`${iconButtonClass} hover:text-danger`}><Trash2 size={15} aria-hidden="true" /></button>
                      </span>
                    </Td>
                  </tr>
                );
              })}
            </tbody>
          </TableWrap>
        )}
        {listing && listing.users.length === 0 ? <div className="mt-3"><EmptyState>{t('아직 더한 운영자가 없습니다. 「계정 더하기」로 읽기 전용 · 편집자 계정을 만드세요.')}</EmptyState></div> : null}
      </Section>

      {adding ? (
        <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4">
          <section role="dialog" aria-modal="true" aria-label={t('계정 더하기')} className={`${dialogClass} border-accent`}>
            <div className="flex flex-col gap-3 p-5">
              <h2 className="text-lg font-bold">{t('계정 더하기')}</h2>
              <label className={labelClass}>{t('아이디')}<input value={draft.username} onChange={(event) => setDraft({ ...draft, username: event.target.value })} autoComplete="off" className={`${inputClass} font-mono`} autoFocus /></label>
              <label className={labelClass}>{t('표시 이름')}<input value={draft.displayName} onChange={(event) => setDraft({ ...draft, displayName: event.target.value })} placeholder={draft.username || t('예: 홍길동')} className={inputClass} /></label>
              <label className={labelClass}>{t('역할')}<select value={draft.role} onChange={(event) => setDraft({ ...draft, role: event.target.value as Role })} className={inputClass}>
                  {ROLES.map((role) => <option key={role} value={role}>{t(ROLE_LABEL[role])}</option>)}
                </select>
                <span className="text-xs font-normal text-muted">{t(ROLE_TEXT[draft.role])}</span>
              </label>
              <label className={labelClass}>{t('첫 비밀번호')}<input value={draft.password} onChange={(event) => setDraft({ ...draft, password: event.target.value })} autoComplete="off" className={`${inputClass} font-mono`} /><span className="text-xs font-normal text-muted">{PASSWORD_MIN}{t('자 이상. 이 창을 닫으면 다시 볼 수 없으니 옮겨 적어 전하세요. 그 사람이 로그인한 뒤 「관리자 계정」에서 바꿉니다.')}</span></label>
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setAdding(false)} className={buttonClass}>{t('취소')}</button>
                <button type="button" onClick={() => void add()} disabled={busy || !draft.username.trim()} className={primaryButtonClass}>{t('만들기')}</button>
              </div>
            </div>
          </section>
        </div>
      ) : null}

      {resetting ? (
        <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4">
          <section role="dialog" aria-modal="true" aria-label={t('비밀번호 다시 정하기')} className={`${dialogClass} border-accent`}>
            <div className="flex flex-col gap-3 p-5">
              <h2 className="text-lg font-bold">「{resetting.user.username}{t('」 비밀번호 다시 정하기')}</h2>
              <label className={labelClass}>{t('새 비밀번호')}<input value={resetting.password} onChange={(event) => setResetting({ ...resetting, password: event.target.value })} autoComplete="off" className={`${inputClass} font-mono`} autoFocus /><span className="text-xs font-normal text-muted">{t('그 사람의 지금 로그인은 끝납니다. 새 비밀번호를 따로 전하세요.')}</span></label>
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setResetting(null)} className={buttonClass}>{t('취소')}</button>
                <button type="button" disabled={busy || resetting.password.length < PASSWORD_MIN} onClick={() => void send(`/api/users/${resetting.user.id}`, { method: 'PUT', body: JSON.stringify({ password: resetting.password }) }, t('「{0}」의 비밀번호를 다시 정했습니다.', resetting.user.username)).then((ok) => { if (ok) setResetting(null); })} className={primaryButtonClass}>{t('정하기')}</button>
              </div>
            </div>
          </section>
        </div>
      ) : null}

      {removing ? (
        <div className="fixed inset-0 z-[60] grid place-items-center bg-black/55 p-4">
          <section role="alertdialog" aria-modal="true" aria-label={t('계정 지우기')} className={`${dialogClass} border-danger`}>
            <div className="flex flex-col gap-4 p-5">
              <h2 className="text-lg font-bold">「{removing.username}{t('」 계정을 지울까요?')}</h2>
              <p className="text-sm text-muted">{t('그 사람의 로그인은 바로 끝나고 되돌릴 수 없습니다. 잠깐 멈추려면 「막기」를 쓰세요. 감사 기록은 남습니다.')}</p>
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setRemoving(null)} className={buttonClass} autoFocus>{t('취소')}</button>
                <button type="button" disabled={busy} onClick={() => void send(`/api/users/${removing.id}`, { method: 'DELETE' }, t('「{0}」 계정을 지웠습니다.', removing.username)).then(() => setRemoving(null))} className={dangerSolidButtonClass}>{t('지우기')}</button>
              </div>
            </div>
          </section>
        </div>
      ) : null}
    </div>
  );
}
