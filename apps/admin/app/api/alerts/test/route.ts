import type { NextRequest } from 'next/server';
import { audited } from '@/lib/tastegeo/auth';
import { guard, problem } from '@/lib/servers/api';
import { webhookBody, type AlertEvent } from '@/lib/alerts/rules';
import { sendWebhook } from '@/lib/alerts/monitor';
import { pushHistory, readAlertSettings } from '@/lib/alerts/store';
import { k, kf } from '@/lib/i18n/format';

export const runtime = 'nodejs';
export const dynamic = 'force-dynamic';

// 웹훅 시험 — 저장된 웹훅 주소로 시험 알림 한 건을 보낸다(관리자만). 결과는 최근 기록에도 남는다.
export const POST = audited(async (request: NextRequest) => {
  const denied = await guard(request, true); if (denied) return denied;
  const { webhookUrl } = readAlertSettings();
  if (!webhookUrl) return problem(400, 'NO_WEBHOOK', k('먼저 웹훅 주소를 저장하세요.'));
  const event: AlertEvent = { at: Date.now(), state: 'test', ruleId: '-', serverId: '-', serverName: 'TASTEGEO', kind: 'unreachable', threshold: 0, value: null };
  const failure = await sendWebhook(webhookUrl, webhookBody(event));
  if (failure) event.webhookError = failure;
  pushHistory(event);
  return failure
    ? problem(502, 'WEBHOOK_FAILED', kf('웹훅을 보내지 못했습니다 — {0}', failure))
    : Response.json({ ok: true }, { headers: { 'cache-control': 'no-store' } });
});
