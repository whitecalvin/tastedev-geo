import type { NextRequest } from 'next/server';
import { getAdminSession } from '@/lib/auth/session';
import { roleAtLeast } from '@/lib/auth/roles';
import { audited } from '@/lib/tastegeo/auth';
import { getServerStore } from '@/lib/servers/active';
import { guard, problem } from '@/lib/servers/api';
import { normalizeSettings } from '@/lib/alerts/rules';
import { newRuleId, readAlertSettings, runtime as alertState, writeAlertSettings } from '@/lib/alerts/store';
import { k } from '@/lib/i18n/format';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 알림 — 규칙 · 웹훅(관리자만 바꾼다, lib/auth/roles.ts), 지금 울리는 알림과 최근 기록(모두 본다).
// 웹훅 주소에는 토큰이 들어 있기도 해서 관리자에게만 그대로 보인다.

export async function GET(request: NextRequest) {
  const denied = await guard(request, false); if (denied) return denied;
  const user = await getAdminSession();
  const canEdit = Boolean(user && roleAtLeast(user.role, 'admin'));
  const settings = readAlertSettings();
  const servers = getServerStore().list().map((one) => ({ id: one.id, name: one.name, kind: one.kind }));
  return Response.json({
    canEdit,
    settings: { rules: settings.rules, webhookUrl: canEdit ? settings.webhookUrl : '' },
    hasWebhook: Boolean(settings.webhookUrl),
    active: [...alertState.active.entries()].map(([ruleId, state]) => ({ ruleId, since: state.since, value: state.value })),
    history: alertState.history,
    lastCheck: alertState.lastCheck,
    monitoring: alertState.started,
    servers,
  }, { headers: { 'cache-control': 'no-store' } });
}

export const PUT = audited(async (request: NextRequest) => {
  const denied = await guard(request, true); if (denied) return denied;
  let body: unknown;
  try { body = await request.json(); } catch { return problem(400, 'INVALID_JSON', k('요청 형식이 올바르지 않습니다.')); }
  const { settings, problem: invalid } = normalizeSettings(body, newRuleId);
  if (!settings) return problem(400, 'INVALID_ALERTS', invalid ?? k('알림 설정 형식이 올바르지 않습니다.'));
  const known = new Set(getServerStore().list().map((one) => one.id));
  if (settings.rules.some((rule) => !known.has(rule.serverId))) return problem(400, 'UNKNOWN_SERVER', k('없는 연결을 고른 규칙이 있습니다.'));
  try {
    writeAlertSettings(settings);
  } catch {
    return problem(500, 'ALERTS_NOT_SAVED', k('알림 설정을 저장하지 못했습니다. 서비스 계정이 설정 폴더에 쓸 수 있는지 확인하세요.'));
  }
  return Response.json({ settings }, { headers: { 'cache-control': 'no-store' } });
});
