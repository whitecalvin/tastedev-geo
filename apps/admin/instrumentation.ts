// 관리 콘솔 서버가 켜질 때 — 알림 평가를 1분마다 돌린다(lib/alerts/monitor.ts). TASTEGEO_ADMIN_ALERTS=off 면 끈다.
export async function register() {
  // 런타임 분기를 import 바깥에 둬야 Edge 번들에 Node 전용 fs/crypto 가 포함되지 않는다.
  if (process.env.NEXT_RUNTIME === 'nodejs') {
    const { assertNodeRuntime } = await import('./lib/runtime/node-policy.mjs');
    assertNodeRuntime();
    if (process.env.TASTEGEO_ADMIN_ALERTS === 'off') return;
    const { startAlertMonitor } = await import('./lib/alerts/monitor');
    startAlertMonitor();
  }
}
