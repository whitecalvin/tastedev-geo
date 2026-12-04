'use client';

import { useCallback, useEffect, useState } from 'react';
import { LoaderCircle, RefreshCw } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { refreshServerTree } from '@/components/servers/server-explorer';
import { useT } from '@/lib/i18n/client';

// 클러스터 설정 맞추기 — 부하 분산기 뒤의 여러 TASTEGEO 가 공유 디스크의 상태 파일 하나를 보고, 다른 서버가 쓴 새 판을
// 몇 초 안에 받는다(app/api/tastegeo/cluster → 서버 /admin/cluster). 이 카드는 고른 서버의 상태와 「지금 맞추기」.

type Cluster = {
  enabled: boolean; durable?: boolean; node?: string; intervalSeconds?: number; revision?: number | null; fileRevision?: number | null;
  lastCheck?: number | null; lastApplied?: number | null; applied?: number; lastError?: string | null;
  version?: string; mixedVersions?: boolean; nodes?: ClusterNode[];
};
type ClusterNode = { node: string; address?: string; ready?: boolean; version: string; revision: number; checked: number; responding: boolean };

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 200) || `HTTP ${response.status}`; }
}

const when = (seconds: number | null | undefined) => (seconds ? new Date(seconds * 1000).toLocaleString() : '—');

export function ClusterStatus() {
  const t = useT();
  const servers = useServers();
  const server = activeServer(servers);
  const tastegeo = server?.kind !== 'geoserver';
  const [cluster, setCluster] = useState<Cluster | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setError(null);
    try {
      const response = await fetch('/api/tastegeo/cluster', { cache: 'no-store' });
      if (response.status === 404) { setCluster({ enabled: false }); return; }
      if (!response.ok) { setError(await errorOf(response)); return; }
      setCluster(await response.json() as Cluster);
    } catch (failure) { setError(failure instanceof Error ? failure.message : String(failure)); }
  }, []);
  useEffect(() => {
    if (!tastegeo) return;
    let alive = true;
    void (async () => { if (alive) await load(); })();
    return () => { alive = false; };
  }, [load, tastegeo, servers.activeId]);

  if (!tastegeo) return null;
  const sync = async () => {
    setBusy(true); setError(null); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/cluster', { method: 'POST' });
      if (!response.ok) { setError(await errorOf(response)); return; }
      const result = await response.json() as { applied: boolean };
      setNotice(result.applied ? t('다른 서버가 바꾼 설정을 받았습니다.') : t('이미 최신입니다.'));
      if (result.applied && server) refreshServerTree(server.id);
      await load();
    } finally { setBusy(false); }
  };
  const behind = cluster?.enabled && cluster.fileRevision != null && cluster.revision != null && cluster.fileRevision > cluster.revision;

  return (
    <Section
      id="cluster"
      title={t('클러스터 설정 맞추기')}
      description={t('부하 분산기 뒤에 둔 여러 TASTEGEO 가 공유 디스크의 상태 파일 하나(state_path)를 함께 씁니다. 한 서버에서 바꾼 카탈로그 · 서비스 설정 · 데이터 접근 규칙 · 사용자를 다른 서버가 몇 초 안에 받고, 아직 받지 않은 변경 위에는 덮어쓰지 않습니다.')}
    >
      <div className="flex flex-col gap-3">
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
        {notice ? <Notice tone="ok" onClose={() => setNotice(null)}>{notice}</Notice> : null}
        {cluster === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : !cluster.enabled ? (
          <Notice tone="accent">
            {cluster.durable === false
              ? t('이 서버는 상태 파일 없이 data_dir 만 읽고 있어 클러스터로 묶을 수 없습니다.')
              : t('클러스터 맞추기가 꺼져 있습니다. 서버마다 같은 공유 경로의 state_path 와 TASTEGEO_CLUSTER_SYNC_SECONDS(예: 5)를 주고 다시 켜세요.')}
          </Notice>
        ) : (
          <>
            {cluster.lastError ? <Notice tone="warning">{t('마지막 확인이 실패했습니다: {0}', cluster.lastError)}</Notice> : null}
            {cluster.mixedVersions ? <Notice tone="warning">{t('서버마다 TASTEGEO 판이 다릅니다. 같은 판으로 올리기 전에는 설정이 맞춰지지 않을 수 있습니다.')}</Notice> : null}
            {cluster.nodes?.some((one) => !one.responding) ? <Notice tone="warning">{t('응답이 끊긴 서버가 있습니다: {0}', cluster.nodes.filter((one) => !one.responding).map((one) => one.node).join(', '))}</Notice> : null}
            <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 text-sm">
              <dt className="text-muted">{t('이 서버')}</dt><dd>{cluster.node}</dd>
              <dt className="text-muted">{t('적용한 판 / 파일의 판')}</dt>
              <dd>{cluster.revision ?? '—'} / {cluster.fileRevision ?? '—'}{behind ? <span className="ml-2 text-xs text-warning">{t('곧 받습니다')}</span> : null}</dd>
              <dt className="text-muted">{t('확인 간격')}</dt><dd>{t('{0}초', cluster.intervalSeconds ?? 0)}</dd>
              <dt className="text-muted">{t('마지막 확인')}</dt><dd>{when(cluster.lastCheck)}</dd>
              <dt className="text-muted">{t('마지막으로 받음')}</dt><dd>{when(cluster.lastApplied)}{cluster.applied ? ` · ${t('{0}번', cluster.applied)}` : ''}</dd>
            </dl>
            {cluster.nodes?.length ? (
              <table className="w-full text-left text-sm">
                <thead className="text-xs text-muted"><tr><th className="py-1 font-normal">{t('서버')}</th><th className="font-normal">{t('주소')}</th><th className="font-normal">{t('상태')}</th><th className="font-normal">{t('판')}</th><th className="font-normal">{t('적용한 판')}</th><th className="font-normal">{t('마지막 확인')}</th></tr></thead>
                <tbody>
                  {cluster.nodes.map((one) => (
                    <tr key={one.node} className="border-t border-line">
                      <td className="py-1">{one.node}{one.node === cluster.node ? <span className="ml-1 text-xs text-muted">{t('(이 서버)')}</span> : null}</td>
                      <td>{one.address ?? '—'}</td>
                      <td className={one.responding && one.ready !== false ? undefined : 'text-warning'}>{!one.responding ? t('응답 없음') : one.ready === undefined ? '—' : one.ready ? t('준비됨') : t('요청을 받지 않음')}</td>
                      <td className={one.version !== cluster.version ? 'text-warning' : undefined}>{one.version}</td>
                      <td>{one.revision}</td>
                      <td className={one.responding ? undefined : 'text-warning'}>{when(one.checked)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : null}
            <div>
              <button type="button" onClick={() => void sync()} disabled={busy} className={primaryButtonClass}>
                {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <RefreshCw size={14} aria-hidden="true" />}
                {t('지금 맞추기')}
              </button>
            </div>
          </>
        )}
      </div>
    </Section>
  );
}
