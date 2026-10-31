'use client';

import { useCallback, useEffect, useState } from 'react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { Section, EmptyState } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, dangerButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { k } from '@/lib/i18n/format';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { CatalogVisibility } from '@/components/catalog-visibility';

// 데이터 접근 규칙 — 고른 연결의 /rest/security/acl/layers(GeoServer · 새 TASTEGEO)를 보고 고친다(app/api/tastegeo/security/layer-rules).
// 규칙 이름은 워크스페이스.레이어.모드(r 읽기 · w 쓰기 · a 관리), * 는 모두. TASTEGEO 는 서비스 권한이 허락한 것을 규칙으로 좁히기만 한다.

const MODE_LABEL: Record<string, string> = { r: k('읽기'), w: k('쓰기'), a: k('관리') };

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 200) || `HTTP ${response.status}`; }
}

export function LayerRules() {
  const t = useT();
  const servers = useServers();
  const tastegeo = activeServer(servers)?.kind !== 'geoserver';
  const [rules, setRules] = useState<Record<string, string> | null>(null);
  const [missing, setMissing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // 새 규칙 입력 칸과 고치던 규칙은 탭에 남는다(다른 탭에 갔다 와도 그대로).
  const [workspace, setWorkspace] = useTabState('layerRules.workspace', '*');
  const [layer, setLayer] = useTabState('layerRules.layer', '*');
  const [mode, setMode] = useTabState('layerRules.mode', 'r');
  const [roles, setRoles] = useTabState('layerRules.roles', '');
  const [editing, setEditing] = useTabState<{ rule: string; roles: string } | null>('layerRules.editing', null);
  const [confirm, setConfirm] = useState<string | null>(null);

  const load = useCallback(async () => {
    setError(null);
    try {
      const response = await fetch('/api/tastegeo/security/layer-rules', { cache: 'no-store' });
      if (response.status === 404) { setMissing(true); setRules({}); return; }
      if (!response.ok) { setError(await errorOf(response)); return; }
      setMissing(false);
      setRules(await response.json() as Record<string, string>);
    } catch (failure) { setError(failure instanceof Error ? failure.message : String(failure)); }
  }, []);
  useEffect(() => {
    let alive = true;
    void (async () => { if (alive) await load(); })();
    return () => { alive = false; };
  }, [load, servers.activeId]);

  const send = async (method: 'POST' | 'PUT' | 'DELETE', body: Record<string, string> | null, rule?: string) => {
    setBusy(true); setError(null); setNotice(null);
    try {
      const url = method === 'DELETE' ? `/api/tastegeo/security/layer-rules?${new URLSearchParams({ rule: rule ?? '' })}` : '/api/tastegeo/security/layer-rules';
      const response = await fetch(url, { method, headers: body ? { 'content-type': 'application/json' } : undefined, body: body ? JSON.stringify({ rules: body }) : undefined });
      if (!response.ok) { setError(response.status === 409 ? (method === 'POST' ? t('같은 규칙이 이미 있습니다. 목록에서 고치세요.') : t('그 규칙이 없습니다.')) : await errorOf(response)); return false; }
      await load();
      return true;
    } finally { setBusy(false); }
  };
  const rule = `${workspace.trim() || '*'}.${(workspace.trim() || '*') === '*' ? '*' : layer.trim() || '*'}.${mode}`;
  const add = async () => {
    if (!roles.trim()) { setError(t('역할을 하나 이상 넣으세요(모두는 *).')); return; }
    if (await send('POST', { [rule]: roles.trim() })) { setNotice(t('규칙 {0} 을(를) 더했습니다.', rule)); setRoles(''); }
  };

  const entries = Object.entries(rules ?? {}).sort(([a], [b]) => a.localeCompare(b));
  return (
    <Section
      id="layer-rules"
      title={t('데이터 접근 규칙')}
      description={tastegeo
        ? t('레이어마다 쓸 수 있는 역할을 정합니다(워크스페이스.레이어.모드). TASTEGEO 는 서비스 권한이 허락한 요청을 규칙으로 좁히기만 하고, 가장 구체적인 규칙(레이어 › 워크스페이스 › 전체)이 정합니다. 관리자는 늘 통과합니다. TASTEGEO 역할: reader · administrator · anonymous-reader.')
        : t('레이어마다 쓸 수 있는 역할을 정합니다(워크스페이스.레이어.모드). GeoServer 의 데이터 보안 규칙과 같습니다.')}
    >
      <div className="flex flex-col gap-4">
        <CatalogVisibility key={`${servers.activeId}:${activeServer(servers)?.targetVersion ?? ''}`} />
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
        {notice ? <Notice tone="ok" onClose={() => setNotice(null)}>{notice}</Notice> : null}
        {missing ? <Notice tone="warning">{t('이 서버는 데이터 접근 규칙 API 가 없습니다(옛 TASTEGEO). 서버를 새 판으로 올리세요.')}</Notice> : null}
        {!missing ? (
          <div className="grid items-end gap-3 md:grid-cols-[1fr_1fr_auto_1.4fr_auto]">
            <label className={labelClass}>{t('워크스페이스')}<input value={workspace} onChange={(event) => setWorkspace(event.target.value)} placeholder="*" className={`${inputClass} font-mono`} /></label>
            <label className={labelClass}>{t('레이어')}<input value={layer} onChange={(event) => setLayer(event.target.value)} placeholder="*" disabled={(workspace.trim() || '*') === '*'} className={`${inputClass} font-mono`} /></label>
            <label className={labelClass}>{t('모드')}<select value={mode} onChange={(event) => setMode(event.target.value)} className={inputClass}>
                {Object.entries(MODE_LABEL).map(([value, label]) => <option key={value} value={value}>{t(label)}</option>)}
              </select>
            </label>
            <label className={labelClass}>{t('역할(쉼표로, 모두는 *)')}<input value={roles} onChange={(event) => setRoles(event.target.value)} onKeyDown={(event) => { if (event.key === 'Enter') void add(); }} placeholder="reader, ROLE_ANALYST" className={`${inputClass} font-mono`} /></label>
            <button type="button" onClick={() => void add()} disabled={busy} className={primaryButtonClass}><Plus size={14} aria-hidden="true" />{t('규칙 더하기')}</button>
          </div>
        ) : null}
        {!missing ? <p className="text-xs text-muted">{t('만들 규칙: {0}', rule)}</p> : null}
        {rules === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : entries.length === 0 ? (
          !missing ? <EmptyState>{t('규칙이 없습니다 — 서비스 권한대로 모든 레이어를 씁니다.')}</EmptyState> : null
        ) : (
          <TableWrap label={t('데이터 접근 규칙')}>
            <thead><tr><Th>{t('규칙')}</Th><Th>{t('모드')}</Th><Th>{t('역할')}</Th><Th className="w-48" /></tr></thead>
            <tbody>
              {entries.map(([name, value]) => {
                const suffix = name.slice(name.lastIndexOf('.') + 1);
                return (
                  <tr key={name}>
                    <Td label={t('규칙')} className="break-all font-mono">{name}</Td>
                    <Td label={t('모드')}>{t(MODE_LABEL[suffix] ?? suffix)}</Td>
                    <Td label={t('역할')} className="font-mono">
                      {editing?.rule === name ? (
                        <input value={editing.roles} onChange={(event) => setEditing({ rule: name, roles: event.target.value })} aria-label={t('{0} 역할', name)} className={`${inputClass} !h-8 w-full font-mono`} autoFocus />
                      ) : value}
                    </Td>
                    <Td label="" className="whitespace-nowrap text-right">
                      {editing?.rule === name ? (
                        <>
                          <button type="button" disabled={busy} onClick={() => { void send('PUT', { [name]: editing.roles.trim() }).then((ok) => { if (ok) setEditing(null); }); }} className={`${primaryButtonClass} !h-8`}>{t('저장')}</button>
                          <button type="button" onClick={() => setEditing(null)} className={`${buttonClass} !h-8 ml-1`}>{t('취소')}</button>
                        </>
                      ) : confirm === name ? (
                        <>
                          <button type="button" disabled={busy} onClick={() => { void send('DELETE', null, name).then(() => setConfirm(null)); }} className={`${dangerButtonClass} !h-8`}>{t('정말 지우기')}</button>
                          <button type="button" onClick={() => setConfirm(null)} className={`${buttonClass} !h-8 ml-1`}>{t('취소')}</button>
                        </>
                      ) : (
                        <>
                          <button type="button" onClick={() => setEditing({ rule: name, roles: value })} aria-label={t('{0} 고치기', name)} className={`${buttonClass} !h-8`}><Pencil size={13} aria-hidden="true" /></button>
                          <button type="button" onClick={() => setConfirm(name)} aria-label={t('{0} 지우기', name)} className={`${dangerButtonClass} !h-8 ml-1`}><Trash2 size={13} aria-hidden="true" /></button>
                        </>
                      )}
                    </Td>
                  </tr>
                );
              })}
            </tbody>
          </TableWrap>
        )}
      </div>
    </Section>
  );
}
