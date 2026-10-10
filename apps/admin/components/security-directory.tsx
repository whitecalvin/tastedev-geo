'use client';

import { useCallback, useEffect, useState } from 'react';
import { KeyRound, Plus, Trash2, X } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { Section, EmptyState } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, dangerButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

// 사용자 · 그룹 · 역할 — 고른 연결의 보안 REST(app/api/tastegeo/security/directory)로 만들고 지우고 잇는다.
// TASTEGEO 의 관리 사용자는 Basic 으로 로그인하고, 자기 역할 · 그룹 역할에 reader · anonymous-reader 를 더해 쓴다.
// 데이터 접근 규칙(아래 구역)이 그 역할로 레이어를 좁힌다.

type Directory = { users: Array<{ name: string; enabled: boolean; roles: string[]; groups: string[]; authKey?: boolean }>; groups: Array<{ name: string; roles: string[] }>; roles: string[]; truncated?: boolean };
const BUILTIN = new Set(['administrator', 'reader', 'anonymous-reader']);

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 200) || `HTTP ${response.status}`; }
}

function Chip({ label, onRemove, removeLabel }: { label: string; onRemove?: () => void; removeLabel: string }) {
  return (
    <span className="inline-flex items-center gap-1 rounded border border-line px-1.5 py-0.5 font-mono text-xs">
      {label}
      {onRemove ? <button type="button" onClick={onRemove} aria-label={removeLabel} className="text-muted hover:text-danger"><X size={11} aria-hidden="true" /></button> : null}
    </span>
  );
}

export function SecurityDirectory() {
  const t = useT();
  const servers = useServers();
  const tastegeo = activeServer(servers)?.kind !== 'geoserver';
  const [directory, setDirectory] = useState<Directory | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // 입력 중인 이름은 탭에 남긴다. 비밀번호와 발급한 인증 키는 남기지 않는다.
  const [userName, setUserName] = useTabState('securityDirectory.userName', '');
  const [password, setPassword] = useState('');
  const [groupName, setGroupName] = useTabState('securityDirectory.groupName', '');
  const [roleName, setRoleName] = useTabState('securityDirectory.roleName', '');
  const [confirm, setConfirm] = useState<string | null>(null);
  // 방금 발급한 인증 키 — 서버는 해시만 남기므로 이때 한 번만 보여 준다.
  const [issued, setIssued] = useState<{ user: string; key: string } | null>(null);

  const load = useCallback(async () => {
    setError(null);
    try {
      const response = await fetch('/api/tastegeo/security/directory', { cache: 'no-store' });
      if (!response.ok) { setError(await errorOf(response)); return; }
      setDirectory(await response.json() as Directory);
    } catch (failure) { setError(failure instanceof Error ? failure.message : String(failure)); }
  }, []);
  useEffect(() => {
    let alive = true;
    void (async () => { if (alive) await load(); })();
    return () => { alive = false; };
  }, [load, servers.activeId]);

  const act = async (body: Record<string, unknown>, done?: string) => {
    setBusy(true); setError(null); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/security/directory', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });
      if (!response.ok) { setError(await errorOf(response)); return false; }
      if (done) setNotice(done);
      setConfirm(null);
      await load();
      return true;
    } finally { setBusy(false); }
  };
  const issueKey = async (user: string) => {
    setBusy(true); setError(null); setNotice(null); setIssued(null);
    try {
      const response = await fetch('/api/tastegeo/security/directory', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ action: 'issueKey', name: user }) });
      if (!response.ok) { setError(await errorOf(response)); return; }
      setIssued({ user, key: (await response.json() as { authkey: string }).authkey });
      setConfirm(null);
      await load();
    } finally { setBusy(false); }
  };
  const allRoles = [...new Set([...(tastegeo ? [...BUILTIN] : []), ...(directory?.roles ?? [])])].sort();

  return (
    <Section
      id="security-directory"
      title={t('사용자 · 그룹 · 역할')}
      description={tastegeo
        ? t('서버에 로그인할 사용자와 그룹, 역할을 만듭니다(Basic 인증). 사용자는 자기 역할과 그룹의 역할에 reader · anonymous-reader 를 더해 쓰고, 데이터 접근 규칙이 그 역할로 레이어를 좁힙니다. 비밀번호는 해시로만 저장합니다.')
        : t('GeoServer 의 사용자 · 그룹 · 역할을 봅니다. 만들고 지우는 것도 GeoServer REST 로 합니다.')}
    >
      <div className="flex flex-col gap-5">
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
        {notice ? <Notice tone="ok" onClose={() => setNotice(null)}>{notice}</Notice> : null}
        {issued ? (
          <Notice tone="warning" title={t('{0} 의 인증 키', issued.user)} onClose={() => setIssued(null)}>
            <p>{t('이 키는 지금 한 번만 보입니다. 복사해 두세요. 주소 끝에 ?authkey=키 를 붙이거나 X-Auth-Key 헤더로 보내면 이 사용자로 로그인합니다.')}</p>
            <input readOnly value={issued.key} onFocus={(event) => event.target.select()} aria-label={t('인증 키')} className={`${inputClass} mt-2 w-full font-mono text-xs`} />
          </Notice>
        ) : null}
        {directory === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : (
          <>
            <div className="flex flex-col gap-2">
              <h3 className="text-[13px] font-semibold">{t('사용자')}</h3>
              <div className="grid items-end gap-3 md:grid-cols-[1fr_1fr_auto]">
                <label className={labelClass}>{t('사용자 이름')}<input value={userName} onChange={(event) => setUserName(event.target.value)} autoComplete="off" className={`${inputClass} font-mono`} /></label>
                <label className={labelClass}>{t('비밀번호(8자 이상)')}<input type="password" value={password} onChange={(event) => setPassword(event.target.value)} autoComplete="new-password" className={inputClass} /></label>
                <button type="button" disabled={busy || !userName.trim() || password.length < 8} onClick={() => { void act({ action: 'addUser', name: userName.trim(), password }, t('사용자 {0} 을(를) 만들었습니다.', userName.trim())).then((ok) => { if (ok) { setUserName(''); setPassword(''); } }); }} className={primaryButtonClass}><Plus size={14} aria-hidden="true" />{t('사용자 만들기')}</button>
              </div>
              {directory.users.length === 0 ? <EmptyState>{t('사용자가 없습니다.')}</EmptyState> : (
                <TableWrap label={t('사용자')}>
                  <thead><tr><Th>{t('사용자')}</Th><Th>{t('켜짐')}</Th><Th>{t('그룹')}</Th><Th>{t('역할')}</Th>{tastegeo ? <Th>{t('인증 키')}</Th> : null}<Th className="w-40" /></tr></thead>
                  <tbody>
                    {directory.users.map((user) => (
                      <tr key={user.name}>
                        <Td label={t('사용자')} className="font-mono">{user.name}</Td>
                        <Td label={t('켜짐')}><input type="checkbox" checked={user.enabled} disabled={busy} aria-label={t('{0} 켜기', user.name)} onChange={(event) => { void act({ action: 'updateUser', name: user.name, enabled: event.target.checked }); }} /></Td>
                        <Td label={t('그룹')}>
                          <div className="flex flex-wrap items-center gap-1">
                            {user.groups.map((group) => <Chip key={group} label={group} removeLabel={t('{0} 에서 빼기', group)} onRemove={() => { void act({ action: 'removeMember', user: user.name, group }); }} />)}
                            <select value="" disabled={busy} aria-label={t('{0} 그룹에 넣기', user.name)} onChange={(event) => { if (event.target.value) void act({ action: 'addMember', user: user.name, group: event.target.value }); }} className={`${inputClass} !h-7 !px-1 text-xs`}>
                              <option value="">{t('+ 그룹')}</option>
                              {directory.groups.filter((group) => !user.groups.includes(group.name)).map((group) => <option key={group.name} value={group.name}>{group.name}</option>)}
                            </select>
                          </div>
                        </Td>
                        <Td label={t('역할')}>
                          <div className="flex flex-wrap items-center gap-1">
                            {user.roles.map((role) => <Chip key={role} label={role} removeLabel={t('{0} 역할 빼기', role)} onRemove={() => { void act({ action: 'unassignRole', role, user: user.name }); }} />)}
                            <select value="" disabled={busy} aria-label={t('{0} 에게 역할 주기', user.name)} onChange={(event) => { if (event.target.value) void act({ action: 'assignRole', role: event.target.value, user: user.name }); }} className={`${inputClass} !h-7 !px-1 text-xs`}>
                              <option value="">{t('+ 역할')}</option>
                              {allRoles.filter((role) => !user.roles.includes(role)).map((role) => <option key={role} value={role}>{role}</option>)}
                            </select>
                          </div>
                        </Td>
                        {tastegeo ? (
                          <Td label={t('인증 키')} className="whitespace-nowrap">
                            <button type="button" disabled={busy} onClick={() => { void issueKey(user.name); }} className={`${buttonClass} !h-8`} title={user.authKey ? t('새 키를 발급하면 이전 키는 더 쓸 수 없습니다.') : undefined}><KeyRound size={13} aria-hidden="true" />{user.authKey ? t('다시 발급') : t('발급')}</button>
                            {user.authKey ? (confirm === `key:${user.name}` ? (
                              <button type="button" disabled={busy} onClick={() => { void act({ action: 'revokeKey', name: user.name }, t('{0} 의 인증 키를 폐기했습니다.', user.name)); }} className={`${dangerButtonClass} !h-8 ml-1`}>{t('정말 폐기')}</button>
                            ) : <button type="button" onClick={() => setConfirm(`key:${user.name}`)} className={`${dangerButtonClass} !h-8 ml-1`}>{t('폐기')}</button>) : null}
                          </Td>
                        ) : null}
                        <Td label="" className="whitespace-nowrap text-right">
                          <button type="button" disabled={busy} onClick={() => { const next = window.prompt(t('{0} 의 새 비밀번호(8자 이상)', user.name)); if (next && next.length >= 8) void act({ action: 'updateUser', name: user.name, password: next }, t('{0} 의 비밀번호를 바꿨습니다.', user.name)); }} className={`${buttonClass} !h-8`}>{t('비밀번호')}</button>
                          {confirm === `user:${user.name}` ? (
                            <button type="button" disabled={busy} onClick={() => { void act({ action: 'removeUser', name: user.name }); }} className={`${dangerButtonClass} !h-8 ml-1`}>{t('정말 지우기')}</button>
                          ) : <button type="button" onClick={() => setConfirm(`user:${user.name}`)} aria-label={t('{0} 지우기', user.name)} className={`${dangerButtonClass} !h-8 ml-1`}><Trash2 size={13} aria-hidden="true" /></button>}
                        </Td>
                      </tr>
                    ))}
                  </tbody>
                </TableWrap>
              )}
              {directory.truncated ? <p className="text-xs text-muted">{t('사용자가 많아 앞의 300명만 보입니다.')}</p> : null}
            </div>

            <div className="grid gap-5 lg:grid-cols-2">
              <div className="flex flex-col gap-2">
                <h3 className="text-[13px] font-semibold">{t('그룹')}</h3>
                <div className="flex items-end gap-2">
                  <label className={`${labelClass} flex-1`}>{t('그룹 이름')}<input value={groupName} onChange={(event) => setGroupName(event.target.value)} className={`${inputClass} font-mono`} /></label>
                  <button type="button" disabled={busy || !groupName.trim()} onClick={() => { void act({ action: 'addGroup', name: groupName.trim() }).then((ok) => { if (ok) setGroupName(''); }); }} className={primaryButtonClass}><Plus size={14} aria-hidden="true" />{t('그룹 만들기')}</button>
                </div>
                {directory.groups.length === 0 ? <EmptyState>{t('그룹이 없습니다.')}</EmptyState> : (
                  <ul aria-label={t('그룹')} className="m-0 list-none divide-y divide-line rounded border border-line p-0 text-sm">
                    {directory.groups.map((group) => (
                      <li key={group.name} className="flex flex-wrap items-center gap-2 px-3 py-2">
                        <span className="font-mono">{group.name}</span>
                        {group.roles.map((role) => <Chip key={role} label={role} removeLabel={t('{0} 역할 빼기', role)} onRemove={() => { void act({ action: 'unassignRole', role, group: group.name }); }} />)}
                        <select value="" disabled={busy} aria-label={t('{0} 에게 역할 주기', group.name)} onChange={(event) => { if (event.target.value) void act({ action: 'assignRole', role: event.target.value, group: group.name }); }} className={`${inputClass} !h-7 !px-1 text-xs`}>
                          <option value="">{t('+ 역할')}</option>
                          {allRoles.filter((role) => !group.roles.includes(role)).map((role) => <option key={role} value={role}>{role}</option>)}
                        </select>
                        {confirm === `group:${group.name}` ? (
                          <button type="button" disabled={busy} onClick={() => { void act({ action: 'removeGroup', name: group.name }); }} className={`${dangerButtonClass} !h-7 ml-auto`}>{t('정말 지우기')}</button>
                        ) : <button type="button" onClick={() => setConfirm(`group:${group.name}`)} aria-label={t('{0} 지우기', group.name)} className={`${dangerButtonClass} !h-7 ml-auto`}><Trash2 size={12} aria-hidden="true" /></button>}
                      </li>
                    ))}
                  </ul>
                )}
              </div>
              <div className="flex flex-col gap-2">
                <h3 className="text-[13px] font-semibold">{t('역할')}</h3>
                <div className="flex items-end gap-2">
                  <label className={`${labelClass} flex-1`}>{t('역할 이름')}<input value={roleName} onChange={(event) => setRoleName(event.target.value)} placeholder="ROLE_ANALYST" className={`${inputClass} font-mono`} /></label>
                  <button type="button" disabled={busy || !roleName.trim()} onClick={() => { void act({ action: 'addRole', name: roleName.trim() }).then((ok) => { if (ok) setRoleName(''); }); }} className={primaryButtonClass}><Plus size={14} aria-hidden="true" />{t('역할 만들기')}</button>
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {allRoles.map((role) => (
                    <Chip key={role} label={role} removeLabel={t('{0} 역할 지우기', role)} onRemove={BUILTIN.has(role) && tastegeo ? undefined : () => { void act({ action: 'removeRole', name: role }); }} />
                  ))}
                </div>
                {tastegeo ? <p className="text-xs text-muted">{t('administrator · reader · anonymous-reader 는 기본 역할이라 지우지 못합니다. 역할을 지우면 준 곳에서도 빠집니다.')}</p> : null}
              </div>
            </div>
          </>
        )}
      </div>
    </Section>
  );
}
