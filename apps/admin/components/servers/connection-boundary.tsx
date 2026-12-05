'use client';
import { useEffect, useState } from 'react';
import { usePathname, useRouter, useSearchParams } from 'next/navigation';
import { useServers, refreshServers } from './server-store';
import { useEditSession } from '@/components/edit-session';
import { boundTabHref, connectionPage, TAB_VERSION, tabVersion } from '@/lib/servers/tab-binding';
import { buttonClass } from '@/lib/ui';
import { useT } from '@/lib/i18n/client';
export function ConnectionBoundary({ children }: { children: React.ReactNode }) {
  const t = useT(), servers = useServers(), pathname = usePathname(), search = useSearchParams(), router = useRouter();
  const { check } = useEditSession();
  const server = servers.servers.find(one => one.id === servers.activeId);
  const expected = tabVersion(search), applies = connectionPage(pathname) && !!server;
  const blocked = applies && (!expected || expected !== server?.targetVersion);
  // 판 값이 아예 없는 주소(즐겨찾기 · 직접 입력 · 그렇게 열려 저장된 탭)는 바뀐 연결을 가리킬 수 없으므로 지금 판으로 묶는다.
  // 다른 판이 적힌 주소만 확인 화면을 보인다.
  const versions = search.getAll(TAB_VERSION);
  const unversioned = versions.length === 0 || (versions.length === 1 && versions[0] === '');
  const current = server?.targetVersion ?? '';
  const href = pathname + '?' + search.toString();
  const serverId = server?.id ?? '';
  useEffect(() => {
    if (applies && unversioned && current && serverId) router.replace(boundTabHref(href, serverId, current));
  }, [applies, unversioned, current, serverId, href, router]);
  const [confirmed, setConfirmed] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    if (!applies) return;
    const refresh = () => { void refreshServers(); };
    const timer = window.setInterval(refresh, 5000);
    window.addEventListener('focus', refresh); window.addEventListener('tastegeo:connection-changed', refresh);
    return () => { clearInterval(timer); window.removeEventListener('focus', refresh); window.removeEventListener('tastegeo:connection-changed', refresh); };
  }, [applies]);
  const accept = async () => {
    if (!confirmed || !server || !await check()) return;
    const response = await fetch('/api/servers', { cache: 'no-store' });
    if (!response.ok) { setError(t('현재 연결을 확인하지 못했습니다.')); return; }
    const current = (await response.json()).servers.find((one: { id: string }) => one.id === server.id);
    if (!current || current.targetVersion !== server.targetVersion) { setConfirmed(false); await refreshServers(); setError(t('확인 중 연결이 다시 변경되었습니다. 현재 대상을 다시 확인하세요.')); return; }
    router.replace(boundTabHref(pathname + '?' + search.toString(), server.id, current.targetVersion));
  };
  return <>
    {blocked && !unversioned ? <section role="alert" className="mb-4 border border-line p-4">
      <h2 className="font-semibold">{t('연결 설정 확인이 필요합니다.')}</h2>
      <p className="mt-2">{t('기존 초안은 보존했습니다. 현재 실행 대상을 확인한 뒤 데이터를 비교하고 저장 기준을 갱신하세요.')}</p>
      <p className="mt-2 break-all">{server.name} · {server.kind} · {server.baseUrl}</p>
      <label className="mt-3 flex gap-2"><input type="checkbox" checked={confirmed} onChange={e => setConfirmed(e.target.checked)} />{t('현재 실행 대상을 확인했습니다.')}</label>
      <button className={buttonClass + ' mt-3'} disabled={!confirmed} onClick={() => void accept()}>{t('현재 연결 확인 후 계속')}</button>
      {error ? <p>{error}</p> : null}
    </section> : null}
    <div hidden={Boolean(blocked)} inert={Boolean(blocked)}>{children}</div>
  </>;
}
