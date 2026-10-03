'use client';

import { useEffect, useRef, useState } from 'react';
import { Crosshair, Eye, EyeOff, Layers3, RefreshCw } from 'lucide-react';
import type { NamedResource } from '@/lib/tastegeo/types';
import { extractResourceList } from '@/lib/tastegeo/resources';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, inputClass, labelClass } from '@/lib/ui';
import { JsonViewer } from './json-viewer';

/** 1×1 투명 PNG — 그림이 아닌 WMS 응답 자리에 넣는다. */
const BLANK_PNG = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=';

/** WMS 오류 응답(ServiceException XML · JSON · 글)에서 사람이 읽을 한 줄을 뽑는다. */
function wmsErrorText(text: string): string {
  const exception = text.match(/<(?:ows:)?(?:ServiceException|ExceptionText)[^>]*>([\s\S]*?)<\//i)?.[1];
  let message = exception ?? '';
  if (!message) { try { message = String((JSON.parse(text) as { message?: unknown }).message ?? ''); } catch { message = text.startsWith('<') ? '' : text; } }
  return message.replace(/\s+/g, ' ').trim().slice(0, 200);
}

export function MapPreview() {
  const mapElement = useRef<HTMLDivElement>(null);
  const mapRef = useRef<import('ol/Map').default | null>(null);
  const sourceRef = useRef<import('ol/source/ImageWMS').default | null>(null);
  const layerRef = useRef<import('ol/layer/Image').default<import('ol/source/ImageWMS').default> | null>(null);
  // 지도가 만들어진 뒤 레이어 설정 효과를 한 번 더 돌린다(그 전에 고른 레이어도 켜지게).
  const [mapReady, setMapReady] = useState(false);
  const [workspaces, setWorkspaces] = useState<NamedResource[]>([]);
  const [workspace, setWorkspace] = useState('');
  const [layers, setLayers] = useState<NamedResource[]>([]);
  const [styles, setStyles] = useState<NamedResource[]>([]);
  const [layer, setLayer] = useState(''); const [style, setStyle] = useState(''); const [opacity, setOpacity] = useState(100); const [visible, setVisible] = useState(true); const [loading, setLoading] = useState(true); const [mapError, setMapError] = useState(''); const [featureInfo, setFeatureInfo] = useState<unknown>(null); const [requestUrl, setRequestUrl] = useState('');

  useEffect(() => { fetch('/api/tastegeo/workspaces').then((response) => { if (!response.ok) throw new Error(String(response.status)); return response.json() as Promise<NamedResource[]>; }).then((value) => { const items = Array.isArray(value) ? value : []; setWorkspaces(items); if (items[0]?.name) setWorkspace(items[0].name); }).catch(() => setMapError('워크스페이스를 불러오지 못했습니다.')); }, []);
  useEffect(() => {
    if (!workspace) return;
    Promise.all([
      fetch(`/api/tastegeo/catalog/layers?workspace=${encodeURIComponent(workspace)}`).then((response) => response.json()),
      fetch(`/api/tastegeo/catalog/styles?workspace=${encodeURIComponent(workspace)}`).then((response) => response.json()),
    ]).then(([layerPayload, stylePayload]) => { const layerItems = extractResourceList('layers', layerPayload); setLayer(''); setStyle(''); setFeatureInfo(null); setLayers(layerItems); setStyles(extractResourceList('styles', stylePayload)); if (layerItems[0]?.name) setLayer(layerItems[0].name); }).catch(() => setMapError('레이어 정보를 불러오지 못했습니다.'));
  }, [workspace]);

  useEffect(() => {
    let disposed = false;
    Promise.all([import('ol/Map'), import('ol/View'), import('ol/layer/Image'), import('ol/source/ImageWMS'), import('ol/control')]).then(([MapModule, ViewModule, ImageLayerModule, ImageWMSModule, controlModule]) => {
      if (disposed || !mapElement.current) return;
      const source = new ImageWMSModule.default({ url: '/api/tastegeo/map', params: { LAYERS: '', STYLES: '', FORMAT: 'image/png', TRANSPARENT: true }, ratio: 1, serverType: 'geoserver' });
      const imageLayer = new ImageLayerModule.default({ source, opacity: 1, visible: false }); // 레이어를 고르면 켠다(아래 효과)
      // 그림을 직접 받는다 — 그림이 아닌 응답(레이어 없음 · ServiceException · 서버 꺼짐)을 OpenLayers 가 풀다가
      // 콘솔 오류(EncodingError: The source image cannot be decoded)를 남기지 않게, 빈 그림을 넣고 서버의 오류 글을 알린다.
      source.setImageLoadFunction((wrapper, src) => {
        const image = wrapper.getImage() as HTMLImageElement;
        void fetch(src, { cache: 'no-store' }).then(async (response) => {
          const type = response.headers.get('content-type') ?? '';
          if (response.ok && type.startsWith('image/')) {
            const url = URL.createObjectURL(await response.blob());
            image.addEventListener('load', () => URL.revokeObjectURL(url), { once: true });
            image.src = url;
            return;
          }
          const text = await response.text().catch(() => '');
          const reason = wmsErrorText(text) || (response.ok ? `그림이 아닌 응답(${type.split(';')[0] || '형식 없음'})` : `HTTP ${response.status}`);
          if (!disposed) setMapError(`WMS 지도를 불러오지 못했습니다 — ${reason}`);
          image.src = BLANK_PNG;
        }).catch(() => {
          if (!disposed) setMapError('WMS 지도를 불러오지 못했습니다. 서버 연결을 확인하세요.');
          image.src = BLANK_PNG;
        });
      });
      source.on('imageloadstart', () => { setLoading(true); setMapError(''); });
      source.on('imageloadend', () => setLoading(false));
      source.on('imageloaderror', () => { setLoading(false); setMapError('WMS 지도를 불러오지 못했습니다. 서비스 상태와 레이어 CRS를 확인하세요.'); });
      const map = new MapModule.default({ target: mapElement.current, layers: [imageLayer], view: new ViewModule.default({ center: [14135126, 4518366], zoom: 7, projection: 'EPSG:3857' }), controls: controlModule.defaults({ attribution: false, rotate: false }) });
      map.on('singleclick', async (event) => {
        const url = source.getFeatureInfoUrl(event.coordinate, map.getView().getResolution() ?? 1, 'EPSG:3857', { INFO_FORMAT: 'application/json', FEATURE_COUNT: 10 });
        if (!url) return;
        try { const response = await fetch(url); const text = await response.text(); setRequestUrl(url); if (!response.ok) throw new Error(text); try { setFeatureInfo(JSON.parse(text)); } catch { setFeatureInfo({ response: text }); } }
        catch (caught) { setFeatureInfo({ error: caught instanceof Error ? caught.message : 'GetFeatureInfo 요청 실패' }); }
      });
      mapRef.current = map; sourceRef.current = source; layerRef.current = imageLayer; setLoading(false); setMapReady(true);
    });
    return () => { disposed = true; mapRef.current?.setTarget(undefined); mapRef.current = null; };
  }, []);

  useEffect(() => {
    const qualified = workspace && layer ? `${workspace}:${layer}` : '';
    sourceRef.current?.updateParams({ LAYERS: qualified, QUERY_LAYERS: qualified, STYLES: style, FORMAT: 'image/png', TRANSPARENT: true });
    // 레이어를 고르기 전에는 묻지 않는다(빈 LAYERS 는 늘 오류 응답).
    layerRef.current?.setOpacity(opacity / 100); layerRef.current?.setVisible(visible && qualified !== '');
  }, [workspace, layer, style, opacity, visible, mapReady]);

  const resetView = () => { mapRef.current?.getView().setCenter([14135126, 4518366]); mapRef.current?.getView().setZoom(7); sourceRef.current?.refresh(); };

  const displayRequestUrl = requestUrl || (workspace && layer ? `/api/tastegeo/map?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=${encodeURIComponent(`${workspace}:${layer}`)}&STYLES=${encodeURIComponent(style)}&CRS=EPSG%3A3857&FORMAT=image%2Fpng` : '');

  return <div className="flex flex-col gap-8">
    <PageHeader eyebrow="운영" title="지도 미리보기" description="OpenLayers 로 실제 WMS 레이어를 보고, 지도를 눌러 피처 정보(GetFeatureInfo)를 조회합니다." />
    <div className="grid gap-8 xl:grid-cols-[260px_minmax(0,1fr)]">
      <Section title="레이어 설정">
        <div className="flex flex-col gap-4">
          <label className={labelClass}>워크스페이스<select value={workspace} onChange={(event) => setWorkspace(event.target.value)} className={inputClass}><option value="">선택</option>{workspaces.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          <label className={labelClass}>레이어<select value={layer} onChange={(event) => setLayer(event.target.value)} className={inputClass}><option value="">선택</option>{layers.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          <label className={labelClass}>스타일<select value={style} onChange={(event) => setStyle(event.target.value)} className={inputClass}><option value="">기본 스타일</option>{styles.map((item) => <option key={item.name}>{item.name}</option>)}</select></label>
          <label className={labelClass}><span className="flex justify-between">투명도<span className="num font-mono font-normal text-muted">{opacity}%</span></span><input type="range" min="0" max="100" value={opacity} onChange={(event) => setOpacity(Number(event.target.value))} className="w-full accent-[var(--accent)]" /></label>
          <div className="grid grid-cols-2 gap-2">
            <button type="button" onClick={() => setVisible((value) => !value)} aria-pressed={visible} className={buttonClass}>{visible ? <Eye size={14} aria-hidden="true" /> : <EyeOff size={14} aria-hidden="true" />}{visible ? '보임' : '숨김'}</button>
            <button type="button" onClick={resetView} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />처음 보기</button>
          </div>
          <p className="flex gap-2 text-xs leading-relaxed text-muted"><Crosshair size={14} className="mt-0.5 shrink-0" aria-hidden="true" />지도를 누르면 GetFeatureInfo 결과가 아래에 나옵니다.</p>
        </div>
      </Section>
      <Section title={layer ? `${workspace}:${layer}` : '레이어를 고르세요'} aside={<span className="inline-flex items-center gap-2">{loading ? <span className="text-accent">불러오는 중…</span> : null}EPSG:3857 · PNG · WMS 1.3.0</span>}>
        <div className="relative h-[min(64vh,680px)] min-h-[440px] border border-line bg-[var(--bg-deep)]">
          <div ref={mapElement} className="h-full w-full" />
          {!layer ? <div className="pointer-events-none absolute inset-0 grid place-items-center bg-[var(--bg-deep)]/80 text-center"><div><Layers3 className="mx-auto text-muted" aria-hidden="true" /><p className="mt-3 text-sm font-semibold">미리 볼 레이어를 고르세요</p></div></div> : null}
          {mapError ? <div className="absolute bottom-4 left-4 right-4"><Notice tone="danger">{mapError}</Notice></div> : null}
        </div>
      </Section>
    </div>
    <div className="grid gap-8 xl:grid-cols-2">
      <Section title="GetFeatureInfo"><JsonViewer value={featureInfo ?? { message: '지도를 누르면 결과가 나옵니다.' }} className="h-72" /></Section>
      <Section title="요청 정보">
        <p className="break-all border border-line bg-[var(--bg-deep)] p-3 font-mono text-[11px] leading-5 text-[var(--ink-soft)]">{displayRequestUrl || 'WMS 요청 URL 이 아직 없습니다.'}</p>
        <p className="mt-2 text-xs text-muted">브라우저에는 TASTEGEO 서버 주소나 관리자 Authorization 헤더가 드러나지 않습니다.</p>
      </Section>
    </div>
  </div>;
}
