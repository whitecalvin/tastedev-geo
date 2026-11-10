'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import { Crosshair, Eye, EyeOff, Layers3, Printer, RefreshCw } from 'lucide-react';
import type { NamedResource } from '@/lib/tastegeo/types';
import { parseFeatureJson } from '@/lib/tastegeo/feature-edit';
import { extractResourceList } from '@/lib/tastegeo/resources';
import { useEditSession } from '@/components/edit-session';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, inputClass, labelClass } from '@/lib/ui';
import { JsonViewer } from './json-viewer';
import { wmsImageLoader } from '@/lib/map/wms-image';
import { createLatestRequest } from '@/lib/map/latest-request';
import { findCapabilitiesLayer } from '@/lib/tastegeo/layer-detail';
import { DimensionPicker, dimensionParameters } from '@/components/dimension-picker';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import { activeServer, currentActiveId, useServers } from '@/components/servers/server-store';
import { PrintFrameOverlay, PrintPanel, usePrintFrame, usePrintOptions } from './map-print';

export function MapPreview() {
  const t = useT();
  const { owner } = useEditSession();
  const mapElement = useRef<HTMLDivElement>(null);
  const mapRef = useRef<import('ol/Map').default | null>(null);
  const sourceRef = useRef<import('ol/source/ImageWMS').default | null>(null);
  const layerRef = useRef<import('ol/layer/Image').default<import('ol/source/ImageWMS').default> | null>(null);
  // 지도가 만들어진 뒤 레이어 설정 효과를 한 번 더 돌린다(그 전에 고른 레이어도 켜지게).
  const [mapReady, setMapReady] = useState(0);
  const [mapObject, setMapObject] = useState<import('ol/Map').default | null>(null);
  // 지도 인쇄(TASTEGEO 의 /rest/print) — 켜면 지도 위에 인쇄 틀이 나온다.
  const connection = activeServer(useServers());
  const connectionId = connection?.id ?? null;
  const tastegeo = connection?.kind === 'tastegeo';
  const [infoRequests] = useState(createLatestRequest);
  const imageLoader = useRef<ReturnType<typeof wmsImageLoader> | null>(null);
  const replaceLayer = useRef<((opacity: number, visible: boolean) => void) | null>(null);
  const paintQuery = useRef<string | null>(null);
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
  useEffect(() => {
    if (!connectionId) return;
    const controller = new AbortController();
    const current = () => !controller.signal.aborted && currentActiveId() === connectionId;
    fetch('/api/tastegeo/services/wms?view=capabilities', { cache: 'no-store', signal: controller.signal, headers: { 'x-tastegeo-connection': connectionId, 'x-tastegeo-draft-owner': owner } })
      .then((response) => response.ok ? response.text() : '')
      .then((text) => { if (current()) setCapabilities(text); }).catch(() => { if (current()) setCapabilities(''); });
    return () => controller.abort();
  }, [connectionId, owner]);
  const capabilityLayer = useMemo(() => (capabilities && workspace && layer ? findCapabilitiesLayer(capabilities, workspace, layer, new DOMParser()) : null), [capabilities, workspace, layer]);
  const dimensions = useMemo(() => capabilityLayer?.dimensions ?? [], [capabilityLayer]);
  const qualifiedLayer = workspace && layer ? `${workspace}:${layer}` : '';
  // The picker lists styles from this workspace; bind their names to that scope.
  const qualifiedStyle = workspace && style && !style.includes(':') ? `${workspace}:${style}` : style;
  const chosen = useMemo(() => (picked.layer === qualifiedLayer ? picked.values : {}), [picked, qualifiedLayer]);

  useEffect(() => {
    if (!connectionId) return;
    const controller = new AbortController();
    const current = () => !controller.signal.aborted && currentActiveId() === connectionId;
    fetch('/api/tastegeo/workspaces', { cache: 'no-store', signal: controller.signal, headers: { 'x-tastegeo-connection': connectionId, 'x-tastegeo-draft-owner': owner } })
      .then((response) => { if (!response.ok) throw new Error(String(response.status)); return response.json() as Promise<NamedResource[]>; })
      .then((value) => { if (!current()) return; const items = Array.isArray(value) ? value : []; setWorkspaces(items); setWorkspace((selected) => selected && items.some((item) => item.name === selected) ? selected : items[0]?.name ?? ''); })
      .catch(() => { if (current()) setMapError(t('워크스페이스를 불러오지 못했습니다.')); });
    return () => controller.abort();
  }, [connectionId, owner, t, setWorkspace, setWorkspaces]);
  useEffect(() => {
    if (!connectionId || !workspace) return;
    const controller = new AbortController();
    const current = () => !controller.signal.aborted && currentActiveId() === connectionId;
    const options = { cache: 'no-store' as const, signal: controller.signal, headers: { 'x-tastegeo-connection': connectionId, 'x-tastegeo-draft-owner': owner } };
    const read = async (url: string) => { const response = await fetch(url, options); if (!response.ok) throw new Error(String(response.status)); return response.json(); };
    Promise.all([read(`/api/tastegeo/catalog/layers?workspace=${encodeURIComponent(workspace)}`), read(`/api/tastegeo/catalog/styles?workspace=${encodeURIComponent(workspace)}`)])
      .then(([layerPayload, stylePayload]) => {
        if (!current()) return;
        const layerItems = extractResourceList('layers', layerPayload), styleItems = extractResourceList('styles', stylePayload);
        setLayers({ workspace, items: layerItems }); setStyles(styleItems);
        setLayer((selected) => selected && layerItems.some((item) => item.name === selected) ? selected : layerItems[0]?.name ?? '');
        setStyle((selected) => selected && styleItems.some((item) => item.name === selected) ? selected : '');
      }).catch(() => { if (current()) setMapError(t('레이어 정보를 불러오지 못했습니다.')); });
    return () => controller.abort();
  }, [connectionId, owner, workspace, t, setLayer, setStyle, setLayers, setStyles]);

  useEffect(() => {
    if (!connectionId) return;
    let disposed = false;
    let ownedMap: import('ol/Map').default | null = null;
    const current = () => !disposed && currentActiveId() === connectionId;
    const clearInfo = () => { infoRequests.cancel(); if (current()) { setFeatureInfo(null); setRequestUrl(''); } };
    Promise.all([import('ol/Map'), import('ol/View'), import('ol/layer/Image'), import('ol/source/ImageWMS'), import('ol/control')]).then(([MapModule, ViewModule, ImageLayerModule, ImageWMSModule, controlModule]) => {
      if (!current() || !mapElement.current) return;
      const source = new ImageWMSModule.default({ url: '/api/tastegeo/map', params: { LAYERS: '', STYLES: '', FORMAT: 'image/png', TRANSPARENT: true }, ratio: 1, serverType: 'geoserver' });
      const imageLayer = new ImageLayerModule.default({ source, opacity: 1, visible: false }); // 레이어를 고르면 켠다(아래 효과)
      // 그림을 직접 받는다(lib/map/wms-image.ts) — 그림이 아닌 응답은 콘솔 오류 없이 오류 글로.
      const loader = wmsImageLoader((message) => { if (current()) setMapError(message); }, { isCurrent: current, headers: { 'x-tastegeo-connection': connectionId, 'x-tastegeo-draft-owner': owner } });
      imageLoader.current = loader; source.setImageLoadFunction(loader);
      source.on('imageloadstart', () => { if (current()) { setLoading(true); setMapError(''); } });
      source.on('imageloadend', (event) => { if (current() && loader.isCurrent(event.image)) setLoading(false); });
      source.on('imageloaderror', (event) => { if (current() && loader.isCurrent(event.image)) { setLoading(false); setMapError(t('WMS 지도를 불러오지 못했습니다. 서비스 상태와 레이어 CRS를 확인하세요.')); } });
      const map = new MapModule.default({ target: mapElement.current, layers: [imageLayer], view: new ViewModule.default({ center: viewRef.current?.center ?? [14135126, 4518366], zoom: viewRef.current?.zoom ?? 7, projection: 'EPSG:3857' }), controls: controlModule.defaults({ attribution: false, rotate: false }) });
      ownedMap = map;
      // OpenLayers emits an initial move when attaching a restored viewport.
      // Only a changed center/zoom invalidates the saved query, not that first paint.
      let lastView = { center: [...(map.getView().getCenter() ?? [])], zoom: map.getView().getZoom() };
      const invalidateMovedInfo = () => {
        const center = map.getView().getCenter() ?? [], zoom = map.getView().getZoom();
        if (zoom !== lastView.zoom || center.some((value, index) => Math.abs(value - lastView.center[index]) > 1e-6)) clearInfo();
      };
      map.on('movestart', invalidateMovedInfo);
      map.on('moveend', () => { invalidateMovedInfo(); lastView = { center: [...(map.getView().getCenter() ?? [])], zoom: map.getView().getZoom() }; });
      replaceLayer.current = (opacity, visible) => { const next = new ImageLayerModule.default({ source, opacity, visible }); map.getLayers().setAt(0, next); layerRef.current = next; };
      map.on('moveend', () => { if (!current()) return; const center = map.getView().getCenter(); const zoom = map.getView().getZoom(); if (center && zoom !== undefined) setView({ center: [...center], zoom }); });
      map.on('singleclick', async (event) => {
        if (!current() || !layerRef.current?.getVisible() || layerRef.current.getOpacity() === 0 || !source.getParams().LAYERS) return;
        const url = source.getFeatureInfoUrl(event.coordinate, map.getView().getResolution() ?? 1, 'EPSG:3857', { INFO_FORMAT: 'application/json', FEATURE_COUNT: 10 });
        if (!url) return;
        const request = infoRequests.begin();
        const valid = () => current() && request.isCurrent();
        setFeatureInfo(null); setRequestUrl('');
        try { const response = await fetch(url, { cache: 'no-store', signal: request.signal, headers: { 'x-tastegeo-connection': connectionId, 'x-tastegeo-draft-owner': owner } }); const text = await response.text(); if (!valid()) return; setRequestUrl(url); if (!response.ok) throw new Error(text); try { setFeatureInfo(parseFeatureJson(text)); } catch { setFeatureInfo({ response: text }); } }
        catch (caught) { if (valid()) setFeatureInfo({ error: caught instanceof Error ? caught.message : t('GetFeatureInfo 요청 실패') }); }
      });
      mapRef.current = map; sourceRef.current = source; layerRef.current = imageLayer; paintQuery.current = null; setLoading(false); setMapReady((generation) => generation + 1); setMapObject(map);
    });
    return () => { disposed = true; infoRequests.cancel(); imageLoader.current?.cancel(); ownedMap?.setTarget(undefined); ownedMap?.dispose(); mapRef.current = null; sourceRef.current = null; layerRef.current = null; replaceLayer.current = null; setMapObject(null); };
  }, [connectionId, owner, t, setView, setFeatureInfo, setRequestUrl, infoRequests]);

  useEffect(() => {
    const params = { LAYERS: qualifiedLayer, QUERY_LAYERS: qualifiedLayer, STYLES: qualifiedStyle, FORMAT: 'image/png', TRANSPARENT: true, ...dimensionParameters(dimensions, chosen) };
    const query = JSON.stringify([connectionId, params, visible]);
    const shown = visible && layersLoaded && Boolean(qualifiedLayer);
    if (paintQuery.current !== query && sourceRef.current) {
      if (paintQuery.current !== null) { infoRequests.cancel(); setFeatureInfo(null); setRequestUrl(''); }
      imageLoader.current?.cancel(); setLoading(false); setMapError('');
      sourceRef.current.setParams(params);
      // A fresh renderer cannot retain an old layer bitmap while its replacement loads.
      replaceLayer.current?.(opacity / 100, shown); paintQuery.current = query;
    }
    layerRef.current?.setOpacity(opacity / 100); layerRef.current?.setVisible(shown);
  }, [connectionId, qualifiedLayer, qualifiedStyle, opacity, visible, mapReady, layersLoaded, dimensions, chosen, infoRequests, setFeatureInfo, setRequestUrl]);

  const clearInfo = () => { infoRequests.cancel(); setFeatureInfo(null); setRequestUrl(''); };
  const printFrame = usePrintFrame(mapObject, printOptions, printing && tastegeo && Boolean(layer));
  const resetView = () => { mapRef.current?.getView().setCenter([14135126, 4518366]); mapRef.current?.getView().setZoom(7); sourceRef.current?.refresh(); };
  const fitLayer = async () => {
    const map = mapRef.current, bbox = capabilityLayer?.bbox, query = paintQuery.current;
    if (!map || !bbox || !bbox.every(Number.isFinite)) return;
    const { transformExtent } = await import('ol/proj');
    if (map !== mapRef.current || currentActiveId() !== connectionId || paintQuery.current !== query) return;
    const [west, south, east, north] = bbox;
    const extent = transformExtent([west, Math.max(-85.05112878, south), east, Math.min(85.05112878, north)], 'EPSG:4326', 'EPSG:3857');
    if (!extent.every(Number.isFinite) || extent[0] > extent[2] || extent[1] > extent[3]) return;
    clearInfo(); map.getView().fit(extent, { padding: [24, 24, 24, 24], maxZoom: 18 });
  };

  const displayRequestUrl = requestUrl || (workspace && layer ? `/api/tastegeo/map?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=${encodeURIComponent(`${workspace}:${layer}`)}&STYLES=${encodeURIComponent(qualifiedStyle)}&CRS=EPSG%3A3857&FORMAT=image%2Fpng` : '');

  return <div className="flex flex-col gap-8">
    <PageHeader eyebrow={t('운영')} title={t('지도 미리보기')} description={t('OpenLayers 로 실제 WMS 레이어를 보고, 지도를 눌러 피처 정보(GetFeatureInfo)를 조회합니다.')} />
    <div className="grid gap-8 xl:grid-cols-[260px_minmax(0,1fr)]">
      <Section title={t('레이어 설정')}>
        <div className="flex flex-col gap-4">
          <label className={labelClass}>{t('워크스페이스')}<select value={workspace} onChange={(event) => { if (event.target.value === workspace) return; clearInfo(); imageLoader.current?.cancel(); setWorkspace(event.target.value); }} className={inputClass}><option value="">{t('선택')}</option>{workspaces.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          <label className={labelClass}>{t('레이어')}<select value={layer} onChange={(event) => { if (event.target.value === layer) return; clearInfo(); imageLoader.current?.cancel(); setLayer(event.target.value); }} className={inputClass}><option value="">{t('선택')}</option>{layerOptions.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          <label className={labelClass}>{t('스타일')}<select value={style} onChange={(event) => { if (event.target.value === style) return; clearInfo(); imageLoader.current?.cancel(); setStyle(event.target.value); }} className={inputClass}><option value="">{t('기본 스타일')}</option>{styles.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          {dimensions.length ? <div className="flex flex-col gap-1"><DimensionPicker dimensions={dimensions} chosen={chosen} onChange={(name, value) => setPicked({ layer: qualifiedLayer, values: { ...chosen, [name]: value } })} /></div> : null}
          <label className={labelClass}><span className="flex justify-between">{t('투명도')}<span className="num font-mono font-normal text-muted">{opacity}%</span></span><input type="range" min="0" max="100" value={opacity} onChange={(event) => setOpacity(Number(event.target.value))} className="w-full accent-[var(--accent)]" /></label>
          <div className="grid grid-cols-2 gap-2">
            <button type="button" onClick={() => { clearInfo(); setVisible((value) => !value); }} aria-pressed={visible} className={buttonClass}>{visible ? <Eye size={14} aria-hidden="true" /> : <EyeOff size={14} aria-hidden="true" />}{visible ? t('보임') : t('숨김')}</button>
            <button type="button" onClick={resetView} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />{t('처음 보기')}</button>
          </div>
          <p className="flex gap-2 text-xs leading-relaxed text-muted"><Crosshair size={14} className="mt-0.5 shrink-0" aria-hidden="true" />{t('지도를 누르면 GetFeatureInfo 결과가 아래에 나옵니다.')}</p>
        </div>
      </Section>
      <Section title={layer ? `${workspace}:${layer}` : t('레이어를 고르세요')} aside={<span className="inline-flex items-center gap-2">{loading ? <span className="text-accent">{t('불러오는 중…')}</span> : null}EPSG:3857 · PNG · WMS 1.3.0{tastegeo && layer ? <button type="button" onClick={() => setPrinting(!printing)} aria-pressed={printing} className={`${buttonClass} !h-8 ${printing ? '!border-accent text-accent' : ''}`}><Printer size={14} aria-hidden="true" />{t('인쇄')}</button> : null}</span>}>
        <div className="relative h-[min(64vh,680px)] min-h-[440px] overflow-hidden border border-line bg-[var(--bg-deep)]">
          <div ref={mapElement} className="h-full w-full" />
          <button type="button" onClick={() => { void fitLayer(); }} disabled={!capabilityLayer?.bbox} className="absolute right-2 top-2 grid size-8 place-items-center rounded bg-surface text-muted shadow hover:text-ink disabled:opacity-45" title={t('레이어 범위로')} aria-label={t('레이어 범위로')}><Crosshair size={16} aria-hidden="true" /></button>
          <PrintFrameOverlay frame={printFrame} />
          {!layer && layersLoaded ? <div className="pointer-events-none absolute inset-0 grid place-items-center bg-[var(--bg-deep)]/80 text-center"><div><Layers3 className="mx-auto text-muted" aria-hidden="true" /><p className="mt-3 text-sm font-semibold">{t('미리 볼 레이어를 고르세요')}</p></div></div> : null}
          {mapError ? <div className="absolute bottom-4 left-4 right-4"><Notice tone="danger">{t(mapError)}</Notice></div> : null}
        </div>
        {printing && tastegeo && layer ? <PrintPanel layer={qualifiedLayer} style={qualifiedStyle} time={dimensionParameters(dimensions, chosen).TIME} frame={printFrame} options={printOptions} onChange={setPrintOptions} /> : null}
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
