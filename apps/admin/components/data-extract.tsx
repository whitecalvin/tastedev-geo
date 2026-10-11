'use client';

import { useEffect, useRef, useState } from 'react';
import { Download, Eraser, LoaderCircle, Maximize, Play, SquareDashed } from 'lucide-react';
import type { ApiErrorBody, NamedResource } from '@/lib/tastegeo/types';
import { extractResourceList } from '@/lib/tastegeo/resources';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { wmsImageLoader } from '@/lib/map/wms-image';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { EXTRACT_CRS, EXTRACT_FORMATS, extentWkt, extractProblem, type ExtractFormatKey } from '@/lib/tastegeo/extract';
import type { WpsExecutionStatus } from '@/lib/tastegeo/wps';

// 데이터 추출 — 레이어를 고르고 지도에서 영역을 그린 뒤(선택), 조건 · 좌표계 · 파일 형식을 정해 서버의 WPS gs:Download 로
// 백그라운드에서 파일을 만들어 받는다. 서버는 레이어를 이 관리 화면의 연결 권한으로 WFS 로 읽는다.

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.slice(0, 300) || `HTTP ${response.status}`; }
}

type Run = { id: string; status: WpsExecutionStatus['status']; percent: number; message: string | null };

export function DataExtract() {
  const t = useT();
  const mapElement = useRef<HTMLDivElement>(null);
  const mapRef = useRef<import('ol/Map').default | null>(null);
  const sourceRef = useRef<import('ol/source/ImageWMS').default | null>(null);
  const drawSourceRef = useRef<import('ol/source/Vector').default | null>(null);
  const drawRef = useRef<import('ol/interaction/Draw').default | null>(null);
  const [workspaces, setWorkspaces] = useState<NamedResource[]>([]);
  const [layers, setLayers] = useState<NamedResource[]>([]);
  const [workspace, setWorkspace] = useTabState('extract.workspace', '');
  const [layer, setLayer] = useTabState('extract.layer', '');
  const [format, setFormat] = useTabState<ExtractFormatKey>('extract.format', 'shape-zip');
  const [targetCrs, setTargetCrs] = useTabState('extract.crs', '');
  const [filter, setFilter] = useTabState('extract.filter', '');
  const [roi, setRoi] = useTabState('extract.roi', '');
  const [run, setRun] = useTabState<Run | null>('extract.run', null);
  const [drawing, setDrawing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const roiRef = useRef(roi);
  useEffect(() => { roiRef.current = roi; }, [roi]);

  useEffect(() => {
    let alive = true;
    fetch('/api/tastegeo/workspaces').then((response) => (response.ok ? response.json() : [])).then((value: unknown) => {
      if (!alive) return;
      const items = Array.isArray(value) ? value as NamedResource[] : [];
      setWorkspaces(items);
      setWorkspace((current) => (current && items.some((item) => item.name === current) ? current : items[0]?.name ?? ''));
    }).catch(() => { if (alive) setError(t('워크스페이스를 불러오지 못했습니다.')); });
    return () => { alive = false; };
  }, [t, setWorkspace]);
  useEffect(() => {
    if (!workspace) return;
    let alive = true;
    fetch(`/api/tastegeo/catalog/layers?workspace=${encodeURIComponent(workspace)}`).then((response) => response.json()).then((payload: unknown) => {
      if (!alive) return;
      const items = extractResourceList('layers', payload);
      setLayers(items);
      setLayer((current) => (current && items.some((item) => item.name === current) ? current : items[0]?.name ?? ''));
    }).catch(() => { if (alive) setLayers([]); });
    return () => { alive = false; };
  }, [workspace, setLayer]);

  // 지도 — 고른 레이어(WMS)와 그린 영역.
  useEffect(() => {
    let disposed = false;
    Promise.all([import('ol/Map'), import('ol/View'), import('ol/layer/Image'), import('ol/source/ImageWMS'), import('ol/layer/Vector'), import('ol/source/Vector'), import('ol/format/WKT'), import('ol/control')]).then(([MapModule, ViewModule, ImageLayerModule, ImageWMSModule, VectorLayerModule, VectorSourceModule, WKTModule, controlModule]) => {
      if (disposed || !mapElement.current) return;
      const source = new ImageWMSModule.default({ url: '/api/tastegeo/map', params: { LAYERS: '', FORMAT: 'image/png', TRANSPARENT: true }, ratio: 1, serverType: 'geoserver' });
      source.setImageLoadFunction(wmsImageLoader(() => {}));
      const drawSource = new VectorSourceModule.default();
      if (roiRef.current) {
        try { drawSource.addFeature(new WKTModule.default().readFeature(roiRef.current)); } catch { /* 읽지 못한 영역은 그리지 않는다 */ }
      }
      const map = new MapModule.default({
        target: mapElement.current,
        layers: [new ImageLayerModule.default({ source }), new VectorLayerModule.default({ source: drawSource, style: { 'stroke-color': '#e11d48', 'stroke-width': 2, 'fill-color': 'rgba(225, 29, 72, 0.08)' } })],
        view: new ViewModule.default({ center: [14135126, 4518366], zoom: 7, projection: 'EPSG:3857' }),
        controls: controlModule.defaults({ attribution: false, rotate: false }),
      });
      const drawn = drawSource.getFeatures().length ? drawSource.getExtent() : null;
      if (drawn) map.getView().fit(drawn, { padding: [40, 40, 40, 40], maxZoom: 16 });
      mapRef.current = map; sourceRef.current = source; drawSourceRef.current = drawSource;
    });
    return () => { disposed = true; mapRef.current?.setTarget(undefined); mapRef.current = null; };
  }, []);
  useEffect(() => {
    sourceRef.current?.updateParams({ LAYERS: workspace && layer ? `${workspace}:${layer}` : '', FORMAT: 'image/png', TRANSPARENT: true });
  }, [workspace, layer]);

  const startDrawing = async () => {
    const map = mapRef.current; const drawSource = drawSourceRef.current;
    if (!map || !drawSource) return;
    const [{ default: Draw, createBox }, { default: WKT }] = await Promise.all([import('ol/interaction/Draw'), import('ol/format/WKT')]);
    if (drawRef.current) map.removeInteraction(drawRef.current);
    const draw = new Draw({ source: drawSource, type: 'Circle', geometryFunction: createBox() });
    draw.on('drawstart', () => drawSource.clear());
    draw.on('drawend', (event) => {
      const geometry = event.feature.getGeometry();
      if (geometry) setRoi(new WKT().writeGeometry(geometry, { decimals: 2 }));
      map.removeInteraction(draw); drawRef.current = null; setDrawing(false);
    });
    map.addInteraction(draw); drawRef.current = draw; setDrawing(true);
  };
  const fitRegionToView = async () => {
    const map = mapRef.current; const drawSource = drawSourceRef.current;
    if (!map || !drawSource) return;
    const wkt = extentWkt(map.getView().calculateExtent(map.getSize()));
    const { default: WKT } = await import('ol/format/WKT');
    drawSource.clear(); drawSource.addFeature(new WKT().readFeature(wkt));
    setRoi(wkt);
  };
  const clearRoi = () => { drawSourceRef.current?.clear(); setRoi(''); };

  // 돌고 있는 추출의 진행 — 1.5초마다.
  const polling = run && (run.status === 'accepted' || run.status === 'running');
  useEffect(() => {
    if (!polling || !run) return;
    const timer = window.setInterval(async () => {
      const response = await fetch(`/api/tastegeo/wps/executions/${encodeURIComponent(run.id)}`, { cache: 'no-store' }).catch(() => null);
      if (!response?.ok) return;
      const status = await response.json() as WpsExecutionStatus;
      setRun({ id: run.id, status: status.status, percent: status.percent, message: status.message });
    }, 1500);
    return () => window.clearInterval(timer);
  }, [polling, run, setRun]);

  const start = async () => {
    const request = { layer: workspace && layer ? `${workspace}:${layer}` : '', format, filter, targetCRS: targetCrs || undefined, roi: roi || undefined, roiCRS: roi ? 'EPSG:3857' : undefined };
    const problem = extractProblem(request);
    if (problem) { setError(t(problem)); return; }
    setBusy(true); setError(null);
    try {
      const response = await fetch('/api/tastegeo/extract', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(request) });
      if (!response.ok) { setError(await errorOf(response)); return; }
      const { executionId } = await response.json() as { executionId: string };
      setRun({ id: executionId, status: 'accepted', percent: 0, message: null });
    } finally { setBusy(false); }
  };

  return (
    <div className="flex flex-col gap-8">
      <PageHeader eyebrow={t('카탈로그')} title={t('데이터 추출')} description={t('레이어의 피처를 지도에서 그린 영역과 조건으로 골라 원하는 좌표계 · 파일 형식으로 받습니다(WPS gs:Download, 서버의 백그라운드 작업).')} />
      <div className="grid gap-8 xl:grid-cols-[320px_minmax(0,1fr)]">
        <Section title={t('추출 조건')}>
          <div className="flex flex-col gap-4">
            {error ? <Notice tone="danger" onClose={() => setError(null)}>{error}</Notice> : null}
            <label className={labelClass}>{t('워크스페이스')}<select value={workspace} onChange={(event) => setWorkspace(event.target.value)} className={inputClass}>{workspaces.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
            <label className={labelClass}>{t('레이어')}<select value={layer} onChange={(event) => setLayer(event.target.value)} className={inputClass}>{layers.length === 0 && layer ? <option>{layer}</option> : null}{layers.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
            <label className={labelClass}>{t('파일 형식')}<select value={format} onChange={(event) => setFormat(event.target.value as ExtractFormatKey)} className={inputClass}>{EXTRACT_FORMATS.map((one) => <option key={one.key} value={one.key}>{one.label}</option>)}</select></label>
            <label className={labelClass}>{t('좌표계')}<select value={targetCrs} onChange={(event) => setTargetCrs(event.target.value)} className={inputClass}>{EXTRACT_CRS.map((one) => <option key={one} value={one}>{one || t('레이어의 좌표계 그대로')}</option>)}</select></label>
            <label className={labelClass}>{t('조건(CQL, 선택)')}<input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder="POPULATION > 10000" className={`${inputClass} font-mono`} /></label>
            <div className="flex flex-col gap-2 text-sm">
              <span className="text-muted">{t('영역')}: {roi ? t('그린 영역 안의 피처만') : t('없음(레이어 전체)')}</span>
              <div className="flex flex-wrap gap-2">
                <button type="button" onClick={() => void startDrawing()} aria-pressed={drawing} className={`${buttonClass} !h-9`}><SquareDashed size={14} aria-hidden="true" />{t('영역 그리기')}</button>
                <button type="button" onClick={() => void fitRegionToView()} className={`${buttonClass} !h-9`}><Maximize size={14} aria-hidden="true" />{t('지금 화면')}</button>
                <button type="button" onClick={clearRoi} disabled={!roi} className={`${buttonClass} !h-9`}><Eraser size={14} aria-hidden="true" />{t('영역 지우기')}</button>
              </div>
              {drawing ? <p className="text-xs text-muted">{t('지도에서 끌어 사각형을 그립니다.')}</p> : null}
            </div>
            <button type="button" onClick={() => void start()} disabled={busy || Boolean(polling)} className={primaryButtonClass}>
              {busy || polling ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Play size={14} aria-hidden="true" />}{t('추출하기')}
            </button>
            {run ? (
              <div className="flex flex-col gap-2 rounded-md border border-line p-3 text-sm" aria-live="polite">
                {run.status === 'succeeded' ? (
                  <>
                    <span>{t('파일이 준비되었습니다.')}</span>
                    <a href={`/api/tastegeo/extract/${encodeURIComponent(run.id)}`} download className={primaryButtonClass}><Download size={14} aria-hidden="true" />{t('내려받기')}</a>
                  </>
                ) : run.status === 'failed' || run.status === 'dismissed' ? (
                  <Notice tone="danger">{run.message ?? t('추출하지 못했습니다.')}</Notice>
                ) : (
                  <>
                    <span className="text-muted">{t('추출하는 중…')} {run.percent}%</span>
                    <div className="h-1.5 overflow-hidden rounded bg-head" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={run.percent} aria-label={t('진행')}><div className="h-full bg-primary" style={{ width: `${run.percent}%` }} /></div>
                  </>
                )}
              </div>
            ) : null}
          </div>
        </Section>
        <Section title={workspace && layer ? `${workspace}:${layer}` : t('레이어를 고르세요')}>
          <div ref={mapElement} className="h-[min(64vh,680px)] min-h-[440px] border border-line bg-[var(--bg-deep)]" />
        </Section>
      </div>
    </div>
  );
}
