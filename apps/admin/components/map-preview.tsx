'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import { Crosshair, Eye, EyeOff, Layers3, Printer, RefreshCw } from 'lucide-react';
import type { NamedResource } from '@/lib/tastegeo/types';
import { extractResourceList } from '@/lib/tastegeo/resources';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, inputClass, labelClass } from '@/lib/ui';
import { JsonViewer } from './json-viewer';
import { wmsImageLoader } from '@/lib/map/wms-image';
import { findCapabilitiesLayer } from '@/lib/tastegeo/layer-detail';
import { DimensionPicker, dimensionParameters } from '@/components/dimension-picker';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { activeServer, useServers } from '@/components/servers/server-store';
import { PrintFrameOverlay, PrintPanel, usePrintFrame, usePrintOptions } from './map-print';

export function MapPreview() {
  const t = useT();
  const mapElement = useRef<HTMLDivElement>(null);
  const mapRef = useRef<import('ol/Map').default | null>(null);
  const sourceRef = useRef<import('ol/source/ImageWMS').default | null>(null);
  const layerRef = useRef<import('ol/layer/Image').default<import('ol/source/ImageWMS').default> | null>(null);
  // 지도가 만들어진 뒤 레이어 설정 효과를 한 번 더 돌린다(그 전에 고른 레이어도 켜지게).
  const [mapReady, setMapReady] = useState(false);
  const [mapObject, setMapObject] = useState<import('ol/Map').default | null>(null);
  // 지도 인쇄(TASTEGEO 의 /rest/print) — 켜면 지도 위에 인쇄 틀이 나온다.
  const tastegeo = activeServer(useServers())?.kind === 'tastegeo';
  const [printing, setPrinting] = useTabState('mapPreview.printing', false);
  const [printOptions, setPrintOptions] = usePrintOptions();
  // 목록도 마지막으로 받은 것을 탭에 남겨, 돌아왔을 때 다시 받는 동안 빈 칸 · 안내가 번쩍이지 않게 한다.
  const [workspaces, setWorkspaces] = useTabState<NamedResource[]>('mapPreview.workspaces', []);
  // 고른 것 · 지도 위치 · 조회 결과는 탭에 남는다(다른 탭에 갔다 와도 그대로).
  const [workspace, setWorkspace] = useTabState('workspace', '');
  const [layers, setLayers] = useTabState<{ workspace: string; items: NamedResource[] } | null>('mapPreview.layers', null);
  const [styles, setStyles] = useTabState<NamedResource[]>('mapPreview.styles', []);
  const [layer, setLayer] = useTabState('layer', ''); const [style, setStyle] = useTabState('style', ''); const [opacity, setOpacity] = useTabState('opacity', 100); const [visible, setVisible] = useTabState('visible', true); const [loading, setLoading] = useState(true); const [mapError, setMapError] = useState(''); const [featureInfo, setFeatureInfo] = useTabState<unknown>('featureInfo', null); const [requestUrl, setRequestUrl] = useTabState('requestUrl', '');
  // 고른 워크스페이스의 레이어 목록을 받았는지 — 받기 전에는 「고르세요」 안내를 보이지 않는다.
  const layersLoaded = layers?.workspace === workspace;
  // 받기 전에도 고른 레이어는 칸에 보이게 그 이름을 넣어 둔다.
  const layerOptions = layersLoaded ? layers.items : layer ? [{ name: layer }] : [];
  const [view, setView] = useTabState<{ center: number[]; zoom: number } | null>('view', null);
  const viewRef = useRef(view);
  useEffect(() => { viewRef.current = view; }, [view]);

  // 시간 · 높이처럼 차원이 있는 레이어 — WMS Capabilities 를 한 번 받아 고른 레이어의 차원을 찾는다.
  const [capabilities, setCapabilities] = useState('');
  // 고른 값은 레이어마다 — 다른 레이어로 바꾸면 그 레이어의 기본값부터.
  const [picked, setPicked] = useTabState<{ layer: string; values: Record<string, string> }>('dimensions', { layer: '', values: {} });
  useEffect(() => { fetch('/api/tastegeo/services/wms?view=capabilities', { cache: 'no-store' }).then((response) => (response.ok ? response.text() : '')).then(setCapabilities).catch(() => setCapabilities('')); }, []);
  const dimensions = useMemo(() => (capabilities && workspace && layer ? findCapabilitiesLayer(capabilities, workspace, layer, new DOMParser())?.dimensions ?? [] : []), [capabilities, workspace, layer]);
  const qualifiedLayer = workspace && layer ? `${workspace}:${layer}` : '';
  const chosen = useMemo(() => (picked.layer === qualifiedLayer ? picked.values : {}), [picked, qualifiedLayer]);

  useEffect(() => { fetch('/api/tastegeo/workspaces').then((response) => { if (!response.ok) throw new Error(String(response.status)); return response.json() as Promise<NamedResource[]>; }).then((value) => { const items = Array.isArray(value) ? value : []; setWorkspaces(items); setWorkspace((current) => (current && items.some((item) => item.name === current) ? current : items[0]?.name ?? '')); }).catch(() => setMapError(t('워크스페이스를 불러오지 못했습니다.'))); }, [t, setWorkspace, setWorkspaces]);
  useEffect(() => {
    if (!workspace) return;
    Promise.all([
      fetch(`/api/tastegeo/catalog/layers?workspace=${encodeURIComponent(workspace)}`).then((response) => response.json()),
      fetch(`/api/tastegeo/catalog/styles?workspace=${encodeURIComponent(workspace)}`).then((response) => response.json()),
    ]).then(([layerPayload, stylePayload]) => { const layerItems = extractResourceList('layers', layerPayload); const styleItems = extractResourceList('styles', stylePayload); setLayers({ workspace, items: layerItems }); setStyles(styleItems);
      // 남은 고른 값이 이 워크스페이스에 있으면 그대로, 없으면 첫 레이어 · 기본 스타일.
      setLayer((current) => (current && layerItems.some((item) => item.name === current) ? current : layerItems[0]?.name ?? '')); setStyle((current) => (current && styleItems.some((item) => item.name === current) ? current : '')); }).catch(() => setMapError(t('레이어 정보를 불러오지 못했습니다.')));
  }, [workspace, t, setLayer, setStyle, setLayers, setStyles]);

  useEffect(() => {
    let disposed = false;
    Promise.all([import('ol/Map'), import('ol/View'), import('ol/layer/Image'), import('ol/source/ImageWMS'), import('ol/control')]).then(([MapModule, ViewModule, ImageLayerModule, ImageWMSModule, controlModule]) => {
      if (disposed || !mapElement.current) return;
      const source = new ImageWMSModule.default({ url: '/api/tastegeo/map', params: { LAYERS: '', STYLES: '', FORMAT: 'image/png', TRANSPARENT: true }, ratio: 1, serverType: 'geoserver' });
      const imageLayer = new ImageLayerModule.default({ source, opacity: 1, visible: false }); // 레이어를 고르면 켠다(아래 효과)
      // 그림을 직접 받는다(lib/map/wms-image.ts) — 그림이 아닌 응답은 콘솔 오류 없이 오류 글로.
      source.setImageLoadFunction(wmsImageLoader((message) => { if (!disposed) setMapError(message); }));
      source.on('imageloadstart', () => { setLoading(true); setMapError(''); });
      source.on('imageloadend', () => setLoading(false));
      source.on('imageloaderror', () => { setLoading(false); setMapError(t('WMS 지도를 불러오지 못했습니다. 서비스 상태와 레이어 CRS를 확인하세요.')); });
      const map = new MapModule.default({ target: mapElement.current, layers: [imageLayer], view: new ViewModule.default({ center: viewRef.current?.center ?? [14135126, 4518366], zoom: viewRef.current?.zoom ?? 7, projection: 'EPSG:3857' }), controls: controlModule.defaults({ attribution: false, rotate: false }) });
      map.on('moveend', () => { const center = map.getView().getCenter(); const zoom = map.getView().getZoom(); if (center && zoom !== undefined) setView({ center: [...center], zoom }); });
      map.on('singleclick', async (event) => {
        const url = source.getFeatureInfoUrl(event.coordinate, map.getView().getResolution() ?? 1, 'EPSG:3857', { INFO_FORMAT: 'application/json', FEATURE_COUNT: 10 });
        if (!url) return;
        try { const response = await fetch(url); const text = await response.text(); setRequestUrl(url); if (!response.ok) throw new Error(text); try { setFeatureInfo(JSON.parse(text)); } catch { setFeatureInfo({ response: text }); } }
        catch (caught) { setFeatureInfo({ error: caught instanceof Error ? caught.message : t('GetFeatureInfo 요청 실패') }); }
      });
      mapRef.current = map; sourceRef.current = source; layerRef.current = imageLayer; setLoading(false); setMapReady(true); setMapObject(map);
    });
    return () => { disposed = true; mapRef.current?.setTarget(undefined); mapRef.current = null; setMapObject(null); };
  }, [t, setView, setFeatureInfo, setRequestUrl]);

  useEffect(() => {
    const qualified = workspace && layer ? `${workspace}:${layer}` : '';
    sourceRef.current?.updateParams({ LAYERS: qualified, QUERY_LAYERS: qualified, STYLES: style, FORMAT: 'image/png', TRANSPARENT: true, ...dimensionParameters(dimensions, chosen) });
    // 레이어를 고르기 전에는 묻지 않는다(빈 LAYERS 는 늘 오류 응답).
    layerRef.current?.setOpacity(opacity / 100); layerRef.current?.setVisible(visible && qualified !== '');
  }, [workspace, layer, style, opacity, visible, mapReady, dimensions, chosen]);

  const printFrame = usePrintFrame(mapObject, printOptions, printing && tastegeo && Boolean(layer));
  const resetView = () => { mapRef.current?.getView().setCenter([14135126, 4518366]); mapRef.current?.getView().setZoom(7); sourceRef.current?.refresh(); };

  const displayRequestUrl = requestUrl || (workspace && layer ? `/api/tastegeo/map?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=${encodeURIComponent(`${workspace}:${layer}`)}&STYLES=${encodeURIComponent(style)}&CRS=EPSG%3A3857&FORMAT=image%2Fpng` : '');

  return <div className="flex flex-col gap-8">
    <PageHeader eyebrow={t('운영')} title={t('지도 미리보기')} description={t('OpenLayers 로 실제 WMS 레이어를 보고, 지도를 눌러 피처 정보(GetFeatureInfo)를 조회합니다.')} />
    <div className="grid gap-8 xl:grid-cols-[260px_minmax(0,1fr)]">
      <Section title={t('레이어 설정')}>
        <div className="flex flex-col gap-4">
          <label className={labelClass}>{t('워크스페이스')}<select value={workspace} onChange={(event) => { setWorkspace(event.target.value); setFeatureInfo(null); setRequestUrl(''); }} className={inputClass}><option value="">{t('선택')}</option>{workspaces.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          <label className={labelClass}>{t('레이어')}<select value={layer} onChange={(event) => setLayer(event.target.value)} className={inputClass}><option value="">{t('선택')}</option>{layerOptions.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          <label className={labelClass}>{t('스타일')}<select value={style} onChange={(event) => setStyle(event.target.value)} className={inputClass}><option value="">{t('기본 스타일')}</option>{styles.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          {dimensions.length ? <div className="flex flex-col gap-1"><DimensionPicker dimensions={dimensions} chosen={chosen} onChange={(name, value) => setPicked({ layer: qualifiedLayer, values: { ...chosen, [name]: value } })} /></div> : null}
          <label className={labelClass}><span className="flex justify-between">{t('투명도')}<span className="num font-mono font-normal text-muted">{opacity}%</span></span><input type="range" min="0" max="100" value={opacity} onChange={(event) => setOpacity(Number(event.target.value))} className="w-full accent-[var(--accent)]" /></label>
          <div className="grid grid-cols-2 gap-2">
            <button type="button" onClick={() => setVisible((value) => !value)} aria-pressed={visible} className={buttonClass}>{visible ? <Eye size={14} aria-hidden="true" /> : <EyeOff size={14} aria-hidden="true" />}{visible ? t('보임') : t('숨김')}</button>
            <button type="button" onClick={resetView} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />{t('처음 보기')}</button>
          </div>
          <p className="flex gap-2 text-xs leading-relaxed text-muted"><Crosshair size={14} className="mt-0.5 shrink-0" aria-hidden="true" />{t('지도를 누르면 GetFeatureInfo 결과가 아래에 나옵니다.')}</p>
        </div>
      </Section>
      <Section title={layer ? `${workspace}:${layer}` : t('레이어를 고르세요')} aside={<span className="inline-flex items-center gap-2">{loading ? <span className="text-accent">{t('불러오는 중…')}</span> : null}EPSG:3857 · PNG · WMS 1.3.0{tastegeo && layer ? <button type="button" onClick={() => setPrinting(!printing)} aria-pressed={printing} className={`${buttonClass} !h-8 ${printing ? '!border-accent text-accent' : ''}`}><Printer size={14} aria-hidden="true" />{t('인쇄')}</button> : null}</span>}>
        <div className="relative h-[min(64vh,680px)] min-h-[440px] overflow-hidden border border-line bg-[var(--bg-deep)]">
          <div ref={mapElement} className="h-full w-full" />
          <PrintFrameOverlay frame={printFrame} />
          {!layer && layersLoaded ? <div className="pointer-events-none absolute inset-0 grid place-items-center bg-[var(--bg-deep)]/80 text-center"><div><Layers3 className="mx-auto text-muted" aria-hidden="true" /><p className="mt-3 text-sm font-semibold">{t('미리 볼 레이어를 고르세요')}</p></div></div> : null}
          {mapError ? <div className="absolute bottom-4 left-4 right-4"><Notice tone="danger">{t(mapError)}</Notice></div> : null}
        </div>
        {printing && tastegeo && layer ? <PrintPanel layer={qualifiedLayer} style={style} time={dimensionParameters(dimensions, chosen).TIME} frame={printFrame} options={printOptions} onChange={setPrintOptions} /> : null}
      </Section>
    </div>
    <div className="grid gap-8 xl:grid-cols-2">
      <Section title="GetFeatureInfo"><JsonViewer value={featureInfo ?? { message: t('지도를 누르면 결과가 나옵니다.') }} className="h-72" /></Section>
      <Section title={t('요청 정보')}>
        <p className="break-all border border-line bg-[var(--bg-deep)] p-3 font-mono text-[11px] leading-5 text-[var(--ink-soft)]">{displayRequestUrl || t('WMS 요청 URL 이 아직 없습니다.')}</p>
        <p className="mt-2 text-xs text-muted">{t('브라우저에는 TASTEGEO 서버 주소나 관리자 Authorization 헤더가 드러나지 않습니다.')}</p>
      </Section>
    </div>
  </div>;
}
