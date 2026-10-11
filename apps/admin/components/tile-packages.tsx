'use client';

import { useCallback, useEffect, useState } from 'react';
import { Download, LoaderCircle, Package, RefreshCw, Square, Trash2 } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { Badge, type BadgeTone } from '@/components/ui/badge';
import { TableWrap, Td, Th } from '@/components/ui/table';
import { buttonClass, dangerButtonClass, iconButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';
import { useTabState } from '@/lib/tab-state';
import { PACKAGE_FORMATS, packageRequestProblem, readableSize, suggestPackageName, worldTileCount, xyzPath, type PackageExport, type PackageFile, type PackageFormat, type PackageKind } from '@/lib/tastegeo/tile-packages';

// 타일 패키지 — 레이어의 타일을 MBTiles · PMTiles 한 파일로 내보내(서버의 백그라운드 작업) 오프라인으로 쓰거나,
// 서버의 /tiles/{이름}/{z}/{x}/{y} 로 XYZ 타일을 제공한다(TASTEGEO 전용). 대리 API: /api/tastegeo/tilepackages.

const STATUS: Record<PackageExport['status'], { label: string; tone: BadgeTone }> = {
  waiting: { label: k('대기'), tone: 'neutral' },
  rendering: { label: k('타일 그리는 중'), tone: 'accent' },
  writing: { label: k('파일 쓰는 중'), tone: 'accent' },
  done: { label: k('완료'), tone: 'ok' },
  failed: { label: k('실패'), tone: 'danger' },
  stopped: { label: k('중지됨'), tone: 'warning' },
};
const FORMAT_LABELS: Record<PackageFormat, string> = { 'image/png': 'PNG', 'image/jpeg': 'JPEG', 'application/vnd.mapbox-vector-tile': k('벡터 타일(MVT)') };

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 300) || `HTTP ${response.status}`; }
}

const running = (one: PackageExport) => one.status === 'waiting' || one.status === 'rendering' || one.status === 'writing';

export function TilePackages() {
  const t = useT();
  const servers = useServers();
  const tastegeo = activeServer(servers)?.kind === 'tastegeo';
  const [layers, setLayers] = useState<string[]>([]);
  const [list, setList] = useState<{ exports: PackageExport[]; packages: PackageFile[]; unsupported?: boolean } | null>(null);
  const [layer, setLayer] = useTabState('tilePackages.layer', '');
  const [name, setName] = useTabState('tilePackages.name', '');
  const [kind, setKind] = useTabState<PackageKind>('tilePackages.kind', 'pmtiles');
  const [format, setFormat] = useTabState<PackageFormat>('tilePackages.format', 'image/png');
  const [zoomStart, setZoomStart] = useTabState('tilePackages.zoomStart', 0);
  const [zoomStop, setZoomStop] = useTabState('tilePackages.zoomStop', 8);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);

  const load = useCallback(async () => {
    const response = await fetch('/api/tastegeo/tilepackages', { cache: 'no-store' }).catch(() => null);
    if (!response?.ok) { setList({ exports: [], packages: [] }); return; }
    setList(await response.json() as { exports: PackageExport[]; packages: PackageFile[]; unsupported?: boolean });
  }, []);
  useEffect(() => {
    if (!tastegeo) return;
    let alive = true;
    void (async () => { if (alive) await load(); })();
    fetch('/api/tastegeo/gwc/layers.json', { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : []))
      .then((value: unknown) => {
        if (!alive) return;
        const names = Array.isArray(value) ? value.filter((one): one is string => typeof one === 'string') : [];
        setLayers(names);
        setLayer((current) => (current && names.includes(current) ? current : names[0] ?? ''));
      })
      .catch(() => { if (alive) setLayers([]); });
    return () => { alive = false; };
  }, [load, tastegeo, servers.activeId, setLayer]);
  const polling = list?.exports.some(running) ?? false;
  useEffect(() => {
    if (!polling) return;
    const timer = window.setInterval(() => void load(), 2000);
    return () => window.clearInterval(timer);
  }, [polling, load]);

  if (!tastegeo) return null;

  const start = async () => {
    const request = { name: name || suggestPackageName(layer), layer, package: kind, format, zoomStart, zoomStop };
    const problem = packageRequestProblem(request);
    if (problem) { setError(t(problem)); return; }
    setBusy(true); setError(null); setNotice(null);
    try {
      const response = await fetch('/api/tastegeo/tilepackages', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(request) });
      if (!response.ok) { setError(await errorOf(response)); return; }
      const started = await response.json().catch(() => null) as { tiles?: number } | null;
      setNotice(t('내보내기를 시작했습니다(타일 {0}개). 아래 목록에서 진행을 확인합니다.', started?.tiles ?? '?'));
      await load();
    } finally { setBusy(false); }
  };
  const call = async (url: string) => {
    setError(null);
    const response = await fetch(url, { method: 'DELETE' }).catch(() => null);
    if (!response?.ok) { setError(response ? await errorOf(response) : t('서버에 연결할 수 없습니다.')); return; }
    setConfirm(null);
    await load();
  };
  const vector = format === 'application/vnd.mapbox-vector-tile';

  return (
    <Section
      id="tile-packages"
      title={t('타일 패키지(MBTiles · PMTiles)')}
      description={t('레이어의 타일을 파일 하나로 내보내 오프라인 지도 앱에서 쓰거나, 서버의 /tiles/이름/{z}/{x}/{y} 주소로 XYZ 타일을 제공합니다. 웹 메르카토르(EPSG:900913) 격자로 만들고, 서버의 데이터 폴더(tile-packages)에 둡니다.')}
    >
      <div className="flex flex-col gap-4">
        {error ? <Notice tone="danger" onClose={() => setError(null)}>{error}</Notice> : null}
        {notice ? <Notice tone="ok" onClose={() => setNotice(null)}>{notice}</Notice> : null}
        {list?.unsupported ? <Notice tone="warning">{t('이 서버는 타일 패키지 API 가 없습니다(TASTEGEO 새 판에서 지원).')}</Notice> : null}
        <div className="grid items-end gap-3 sm:grid-cols-2 lg:grid-cols-[minmax(0,2fr)_minmax(0,1.2fr)_repeat(2,minmax(0,1fr))_repeat(2,5rem)_auto]">
          <label className={labelClass}>{t('레이어')}
            <select value={layer} onChange={(event) => { setLayer(event.target.value); setName(''); }} className={`${inputClass} font-mono`}>
              {layers.length === 0 ? <option value="">{t('캐시하는 레이어가 없습니다')}</option> : layers.map((one) => <option key={one} value={one}>{one}</option>)}
            </select>
          </label>
          <label className={labelClass}>{t('패키지 이름')}
            <input value={name} placeholder={layer ? suggestPackageName(layer) : ''} onChange={(event) => setName(event.target.value)} className={`${inputClass} font-mono`} />
          </label>
          <label className={labelClass}>{t('파일 형식')}
            <select value={kind} onChange={(event) => setKind(event.target.value === 'mbtiles' ? 'mbtiles' : 'pmtiles')} className={inputClass}>
              <option value="pmtiles">PMTiles</option>
              <option value="mbtiles">MBTiles</option>
            </select>
          </label>
          <label className={labelClass}>{t('타일 형식')}
            <select value={format} onChange={(event) => setFormat(event.target.value as PackageFormat)} className={inputClass}>
              {PACKAGE_FORMATS.map((one) => <option key={one} value={one}>{t(FORMAT_LABELS[one])}</option>)}
            </select>
          </label>
          <label className={labelClass}>{t('줌 시작')}
            <input type="number" min={0} max={24} value={zoomStart} onChange={(event) => setZoomStart(Math.max(0, Math.min(24, Number.parseInt(event.target.value, 10) || 0)))} className={inputClass} />
          </label>
          <label className={labelClass}>{t('줌 끝')}
            <input type="number" min={0} max={24} value={zoomStop} onChange={(event) => setZoomStop(Math.max(0, Math.min(24, Number.parseInt(event.target.value, 10) || 0)))} className={inputClass} />
          </label>
          <button type="button" onClick={() => void start()} disabled={busy || !layer} className={primaryButtonClass}>
            {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Package size={14} aria-hidden="true" />}{t('내보내기')}
          </button>
        </div>
        <p className="text-xs text-muted">
          {t('레이어 범위 안의 타일만 만듭니다. 온 세계라면 최대 {0}개입니다.', worldTileCount(Math.min(zoomStart, zoomStop), zoomStop).toLocaleString())}
          {vector ? ` ${t('벡터 타일은 벡터 레이어에서만 만들 수 있습니다.')}` : ''}
        </p>

        <div className="flex items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">{t('내보내기 작업')}</h3>
          <button type="button" onClick={() => void load()} className={iconButtonClass} aria-label={t('새로 고침')} title={t('새로 고침')}><RefreshCw size={16} aria-hidden="true" /></button>
        </div>
        {list === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : list.exports.length === 0 ? <p className="text-sm text-muted">{t('내보내기 작업이 없습니다.')}</p> : (
          <TableWrap label={t('내보내기 작업')}>
            <thead><tr><Th>{t('파일')}</Th><Th>{t('레이어')}</Th><Th>{t('상태')}</Th><Th>{t('진행')}</Th><Th className="w-16" /></tr></thead>
            <tbody>
              {list.exports.map((one) => {
                const percent = one.total ? Math.round((one.done / one.total) * 100) : 0;
                return (
                  <tr key={one.id}>
                    <Td label={t('파일')} className="font-mono text-xs">{one.file}</Td>
                    <Td label={t('레이어')} className="font-mono text-xs">{one.layer}</Td>
                    <Td label={t('상태')}><span title={one.message ?? undefined}><Badge tone={STATUS[one.status].tone}>{t(STATUS[one.status].label)}</Badge></span></Td>
                    <Td label={t('진행')}>
                      <div className="flex items-center gap-2">
                        <div className="h-1.5 w-24 overflow-hidden rounded bg-head" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent} aria-label={t('진행')}><div className="h-full bg-primary" style={{ width: `${percent}%` }} /></div>
                        <span className="text-xs text-muted">{t('{0} / {1}', one.done.toLocaleString(), one.total.toLocaleString())}{one.failed ? ` · ${t('실패 {0}', one.failed)}` : ''}</span>
                      </div>
                    </Td>
                    <Td className="text-right">{running(one) ? <button type="button" onClick={() => void call(`/api/tastegeo/tilepackages/jobs/${one.id}`)} className={iconButtonClass} aria-label={t('중지')} title={t('중지')}><Square size={16} aria-hidden="true" /></button> : null}</Td>
                  </tr>
                );
              })}
            </tbody>
          </TableWrap>
        )}

        <h3 className="text-sm font-semibold">{t('패키지 파일')}</h3>
        {list === null ? null : list.packages.length === 0 ? <p className="text-sm text-muted">{t('패키지 파일이 없습니다.')}</p> : (
          <TableWrap label={t('패키지 파일')}>
            <thead><tr><Th>{t('파일')}</Th><Th>{t('레이어')}</Th><Th>{t('줌')}</Th><Th>{t('크기')}</Th><Th>{t('XYZ 주소')}</Th><Th className="w-40" /></tr></thead>
            <tbody>
              {list.packages.map((one) => (
                <tr key={one.file}>
                  <Td label={t('파일')} className="font-mono text-xs">{one.file}</Td>
                  <Td label={t('레이어')} className="font-mono text-xs">{one.layer ?? ''}</Td>
                  <Td label={t('줌')} className="text-xs">{one.minZoom ?? '?'}–{one.maxZoom ?? '?'}</Td>
                  <Td label={t('크기')} className="num text-xs">{readableSize(one.size)}</Td>
                  <Td label={t('XYZ 주소')} className="font-mono text-xs">{xyzPath(one)}</Td>
                  <Td className="whitespace-nowrap text-right">
                    <a href={`/api/tastegeo/tilepackages/${one.file}`} download className={`${buttonClass} !h-8`}><Download size={13} aria-hidden="true" />{t('내려받기')}</a>
                    {confirm === one.file ? (
                      <button type="button" onClick={() => void call(`/api/tastegeo/tilepackages/${one.file}`)} className={`${dangerButtonClass} !h-8 ml-1`}>{t('정말 지우기')}</button>
                    ) : <button type="button" onClick={() => setConfirm(one.file)} aria-label={t('{0} 지우기', one.file)} className={`${dangerButtonClass} !h-8 ml-1`}><Trash2 size={13} aria-hidden="true" /></button>}
                  </Td>
                </tr>
              ))}
            </tbody>
          </TableWrap>
        )}
      </div>
    </Section>
  );
}
