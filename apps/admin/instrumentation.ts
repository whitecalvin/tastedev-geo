// 관리 콘솔 서버가 켜질 때 — 알림 평가를 1분마다 돌린다(lib/alerts/monitor.ts). TASTEGEO_ADMIN_ALERTS=off 면 끈다.
export async function register() {
  if (process.env.NEXT_RUNTIME !== 'nodejs' || process.env.TASTEGEO_ADMIN_ALERTS === 'off') return;
  const { startAlertMonitor } = await import('./lib/alerts/monitor');
  startAlertMonitor();
}
