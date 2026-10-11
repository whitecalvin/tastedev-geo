'use client';

import { useCallback, useEffect, useState } from 'react';
import { BadgeCheck, LoaderCircle, Save, Trash2 } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, dangerButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { EMPTY_JWT_SETTINGS, formatRoleMap, jwtSettingsProblem, parseJwtSettings, parseRoleMap, type JwtSettings } from '@/lib/tastegeo/jwt-settings';

// SSO(JWT · OpenID Connect) — 서버가 OIDC 제공자(Keycloak · Azure AD 등)의 Bearer 토큰으로 사용자를 들이게 한다(TASTEGEO 전용).
// 공개 키는 제공자 주소(discovery 나 JWKS)에서 서버가 받아 10분마다 새로 받거나, JWKS 를 직접 넣는다. 토큰 시험으로 미리 확인한다.

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 300) || `HTTP ${response.status}`; }
}

type TestResult = { valid: boolean; user?: string; roles?: string[]; error?: string };

export function JwtSettingsPanel() {
  const t = useT();
  const servers = useServers();
  const tastegeo = activeServer(servers)?.kind === 'tastegeo';
  const [settings, setSettings] = useTabState<JwtSettings | null>('jwt.settings', null);
  const [roleMapText, setRoleMapText] = useTabState('jwt.roleMap', '');
  const [unsupported, setUnsupported] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [token, setToken] = useState('');
  const [result, setResult] = useState<TestResult | null>(null);

  const load = useCallback(async (force: boolean) => {
    const response = await fetch('/api/tastegeo/security/jwt', { cache: 'no-store' }).catch(() => null);
    if (!response?.ok) { setError(response ? await errorOf(response) : t('서버에 연결할 수 없습니다.')); return; }
    const body = await response.json() as Record<string, unknown>;
    if (body.unsupported) { setUnsupported(true); return; }
    const parsed = parseJwtSettings(body);
    // 고치던 값이 남아 있으면 그대로(새로 받은 값은 저장 · 지우기 뒤에만).
    setSettings((current) => (force || !current ? parsed : current));
    setRoleMapText((current) => (force || !current ? formatRoleMap(parsed.roleMap) : current));
  }, [t, setSettings, setRoleMapText]);
  useEffect(() => {
    if (!tastegeo) return;
    let alive = true;
    void (async () => { if (alive) await load(false); })();
    return () => { alive = false; };
  }, [tastegeo, load, servers.activeId]);

  if (!tastegeo) return null;
  const value = settings ?? EMPTY_JWT_SETTINGS;
  const change = (patch: Partial<JwtSettings>) => setSettings({ ...value, ...patch });

  const save = async () => {
    const next = { ...value, roleMap: parseRoleMap(roleMapText) };
    const problem = jwtSettingsProblem(next);
    if (problem) { setError(t(problem)); return; }
    setBusy(true); setError(null); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/security/jwt', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(next) });
      if (!response.ok) { setError(await errorOf(response)); return; }
      setNotice(t('SSO 설정을 저장했습니다. 서버가 제공자의 공개 키를 받았습니다.'));
      await load(true);
    } finally { setBusy(false); }
  };
  const remove = async () => {
    setBusy(true); setError(null); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/security/jwt', { method: 'DELETE' });
      if (!response.ok) { setError(await errorOf(response)); return; }
      setNotice(t('SSO 설정을 지웠습니다.'));
      await load(true);
    } finally { setBusy(false); }
  };
  const test = async () => {
    setResult(null); setError(null);
    const response = await fetch('/api/tastegeo/security/jwt/test', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ token }) }).catch(() => null);
    if (!response?.ok) { setError(response ? await errorOf(response) : t('서버에 연결할 수 없습니다.')); return; }
    setResult(await response.json() as TestResult);
  };

  return (
    <Section
      id="jwt-settings"
      title={t('SSO(JWT · OpenID Connect)')}
      description={t('OpenID Connect 제공자(Keycloak · Azure AD 등)가 서명한 Bearer 토큰으로 사용자가 서버에 들어옵니다. 사용자 이름과 역할은 토큰의 클레임에서 읽고, 역할 연결로 서버 역할에 맞춥니다. RS256 · ES256 서명을 받습니다.')}
    >
      {unsupported ? <Notice tone="warning">{t('이 서버는 SSO(JWT) 설정 API 가 없습니다(TASTEGEO 새 판에서 지원).')}</Notice> : (
        <div className="flex flex-col gap-4">
          {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
          {notice ? <Notice tone="ok" onClose={() => setNotice(null)}>{notice}</Notice> : null}
          <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={value.enabled} onChange={(event) => change({ enabled: event.target.checked })} />{t('SSO 켜기')}</label>
          <div className="grid gap-3 md:grid-cols-2">
            <label className={labelClass}>{t('발급자(issuer)')}<input value={value.issuer} onChange={(event) => change({ issuer: event.target.value })} placeholder="https://idp.example.com/realms/gis" className={`${inputClass} font-mono`} /></label>
            <label className={labelClass}>{t('대상(audience, 선택)')}<input value={value.audience ?? ''} onChange={(event) => change({ audience: event.target.value })} placeholder="tastegeo" className={`${inputClass} font-mono`} /></label>
            <label className={`${labelClass} md:col-span-2`}>{t('공개 키 주소(discovery 나 JWKS)')}<input value={value.jwksUri ?? ''} onChange={(event) => change({ jwksUri: event.target.value })} placeholder="https://idp.example.com/realms/gis/.well-known/openid-configuration" className={`${inputClass} font-mono`} /></label>
            <label className={`${labelClass} md:col-span-2`}>{t('공개 키(JWKS)를 직접 넣기(선택 — 넣으면 주소 대신 씁니다)')}<textarea value={value.jwks ?? ''} onChange={(event) => change({ jwks: event.target.value })} rows={3} spellCheck={false} className={`${inputClass} !h-auto font-mono text-xs`} /></label>
            <label className={labelClass}>{t('사용자 이름 클레임')}<input value={value.userClaim} onChange={(event) => change({ userClaim: event.target.value })} className={`${inputClass} font-mono`} /></label>
            <label className={labelClass}>{t('역할 클레임(점으로 안쪽 값)')}<input value={value.rolesClaim} onChange={(event) => change({ rolesClaim: event.target.value })} placeholder="realm_access.roles" className={`${inputClass} font-mono`} /></label>
            <label className={`${labelClass} md:col-span-2`}>{t('역할 연결(한 줄에 하나: 제공자 역할 = 서버 역할, 없는 역할은 이름 그대로)')}<textarea value={roleMapText} onChange={(event) => setRoleMapText(event.target.value)} rows={3} placeholder="gis-admin = administrator" spellCheck={false} className={`${inputClass} !h-auto font-mono text-xs`} /></label>
            <label className={labelClass}>{t('시계 오차 허용(초)')}<input type="number" min={0} max={3600} value={value.leewaySeconds} onChange={(event) => change({ leewaySeconds: Number.parseInt(event.target.value, 10) || 0 })} className={inputClass} /></label>
          </div>
          <div className="flex flex-wrap gap-2">
            <button type="button" onClick={() => void save()} disabled={busy} className={primaryButtonClass}>{busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Save size={14} aria-hidden="true" />}{t('저장')}</button>
            <button type="button" onClick={() => void remove()} disabled={busy} className={dangerButtonClass}><Trash2 size={14} aria-hidden="true" />{t('SSO 설정 지우기')}</button>
          </div>
          <div className="flex flex-col gap-2 border-t border-line pt-4">
            <label className={labelClass}>{t('토큰 시험(저장한 설정으로 검증합니다)')}<textarea value={token} onChange={(event) => setToken(event.target.value)} rows={3} spellCheck={false} placeholder="eyJhbGciOi…" className={`${inputClass} !h-auto font-mono text-xs`} /></label>
            <div><button type="button" onClick={() => void test()} disabled={!token.trim()} className={buttonClass}><BadgeCheck size={14} aria-hidden="true" />{t('토큰 시험')}</button></div>
            {result ? (result.valid
              ? <Notice tone="ok">{t('들어올 수 있습니다 — 사용자 {0}, 역할 {1}', result.user ?? '', (result.roles ?? []).join(', '))}</Notice>
              : <Notice tone="danger">{t('들어올 수 없습니다 — {0}', result.error ?? '')}</Notice>) : null}
          </div>
        </div>
      )}
    </Section>
  );
}
