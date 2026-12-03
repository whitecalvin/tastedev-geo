'use client';

import Link from 'next/link';
import { useEffect, useRef, useState } from 'react';
import { useSearchParams } from 'next/navigation';
import { Crosshair, Download, ExternalLink, List, LoaderCircle, Map as MapIcon, Pencil, PencilRuler, RefreshCw } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { parseFeatureJson } from '@/lib/tastegeo/feature-edit';
import { catalogHref } from '@/lib/servers/catalog-links';
import { findCapabilitiesLayer, parseFeatureSample, parseLayerRest, type CapabilitiesLayer, type FeatureSample, type LayerDimension, type LayerRestInfo } from '@/lib/tastegeo/layer-detail';
import { DimensionPicker, dimensionParameters } from '@/components/dimension-picker';
import { wmsImageLoader } from '@/lib/map/wms-image';
import { styleEditorHref } from '@/lib/tastegeo/sld-editor';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, inputClass } from '@/lib/ui';
import { FEATURE_FORMATS, featureDownloadHref, type FeatureFormatKey } from '@/lib/tastegeo/feature-download';
import { JsonViewer } from './json-viewer';
import { VectorTilePreview } from './vector-tile-preview';
import { FeatureEditor } from './feature-editor';
import { LegendPreview } from './legend-preview';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

/**
 * 레이어 상세 — 지도(그 레이어의 범위로) · 속성 표(처음 20개) · 좌표계와 범위 · 스타일과 범례 · Capabilities 항목을 한 화면에.
 * 주소: /admin/catalog/layers/view?workspace=<ws>&name=<이름>. 모으는 곳과 읽는 규칙은 lib/tastegeo/layer-detail.ts.
 */

const SAMPLE = 20;

type Load<T> = { state: 'loading' } | { state: 'ready'; value: T } | { state: 'failed'; message: string };

async function readError(response: Response): Promise<string> {
  const body = await response.text().catch(() => '');
  try { return (JSON.parse(body) as ApiErrorBody).message || `HTTP ${response.status}`; } catch {
    const exception = body.match(/<(?:ows:)?(?:ServiceException|ExceptionText)[^>]*>([\s\S]*?)<\//i)?.[1];
    return (exception ?? body).replace(/\s+/g, ' ').trim().slice(0, 200) || `HTTP ${response.status}`;
  }
}

/** 스타일 편집기 주소 — ws:이름 은 워크스페이스 스타일, 이름만이면 전역 스타일. */
function styleHref(_workspace: string, style: string): string {
  const bar = style.indexOf(':');
  return bar > 0 ? styleEditorHref({ workspace: style.slice(0, bar), name: style.slice(bar + 1) }) : styleEditorHref({ name: style });
}

export function LayerDetail() {
  const t = useT();
  const params = useSearchParams();
  const workspace = params.get('workspace')?.slice(0, 160) ?? '';
  const name = params.get('name')?.slice(0, 160) ?? '';
  const qualified = `${workspace}:${name}`;

  const [rest, setRest] = useState<Load<LayerRestInfo>>({ state: 'loading' });
  const [caps, setCaps] = useState<Load<CapabilitiesLayer | null>>({ state: 'loading' });
  const [sample, setSample] = useState<Load<FeatureSample>>({ state: 'loading' });
  const [sampleRevision, setSampleRevision] = useState(0);
  const [capsRevision, setCapsRevision] = useState(0);
  const [bounds, setBounds] = useState<{ busy: boolean; error?: string }>({ busy: false });

  const recalculate = async () => {
    setBounds({ busy: true });
    try {
      const response = await fetch('/api/tastegeo/catalog/layer-bounds', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ workspace, name }) });
      if (!response.ok) throw new Error(await readError(response));
      setBounds({ busy: false });
      setCapsRevision((revision) => revision + 1);
    } catch (error) { setBounds({ busy: false, error: error instanceof Error ? error.message : t('서버에 연결할 수 없습니다.') }); }
  };

  useEffect(() => {
    if (!workspace || !name) return;
    let alive = true;
    const scope = new URLSearchParams({ workspace });
    fetch(`/api/tastegeo/catalog/layers/${encodeURIComponent(name)}?${scope}`, { cache: 'no-store' })
      .then(async (response) => {
        if (!response.ok) throw new Error(await readError(response));
        const parsed = parseLayerRest(await response.json());
        if (!parsed) throw new Error(t('레이어 문서를 읽지 못했습니다.'));
        if (alive) setRest({ state: 'ready', value: parsed });
      })
      .catch((error: unknown) => { if (alive) setRest({ state: 'failed', message: error instanceof Error ? error.message : t('레이어를 불러오지 못했습니다.') }); });
    fetch('/api/tastegeo/services/wms?view=capabilities', { cache: 'no-store' })
      .then(async (response) => {
        if (!response.ok) throw new Error(await readError(response));
        const found = findCapabilitiesLayer(await response.text(), workspace, name, new DOMParser());
        if (alive) setCaps({ state: 'ready', value: found });
      })
      .catch((error: unknown) => { if (alive) setCaps({ state: 'failed', message: error instanceof Error ? error.message : t('Capabilities 를 불러오지 못했습니다.') }); });
    return () => { alive = false; };
  }, [workspace, name, qualified, t, capsRevision]);

  useEffect(() => {
    if (!workspace || !name) return;
    let alive = true;
    fetch(`/api/tastegeo/features?${new URLSearchParams({ layer: qualified, count: String(SAMPLE) })}`, { cache: 'no-store' })
      .then(async (response) => {
        const type = response.headers.get('content-type') ?? '';
        if (!response.ok || !type.includes('json')) throw new Error(await readError(response));
        const value = parseFeatureJson(await response.text());
        if ((value as { status?: unknown })?.status && !(value as { features?: unknown }).features) throw new Error((value as ApiErrorBody).message ?? t('속성을 받지 못했습니다.'));
        if (alive) setSample({ state: 'ready', value: parseFeatureSample(value) });
      })
      .catch((error: unknown) => { if (alive) setSample({ state: 'failed', message: error instanceof Error ? error.message : t('속성을 받지 못했습니다.') }); });
    return () => { alive = false; };
  }, [workspace, name, qualified, t, sampleRevision]);

  if (!workspace || !name) {
    return <Notice tone="danger" title={t('레이어를 고르세요')}>{t('주소에 workspace 와 name 이 필요합니다. 왼쪽 트리에서 레이어를 누르세요.')}</Notice>;
  }

  const info = rest.state === 'ready' ? rest.value : null;
  const layerCaps = caps.state === 'ready' ? caps.value : null;
  const vector = info?.type ? info.type.toUpperCase() === 'VECTOR' : sample.state === 'ready' ? true : sample.state === 'failed' ? false : null;
  // 종류 — GeoServer 는 REST 가 알려 주고, TASTEGEO 는 속성(WFS)을 받을 수 있으면 벡터로 본다. 레이어부터 못 읽었으면 모른다.
  const kind = info?.type ? (info.type.toUpperCase() === 'RASTER' ? t('래스터') : info.type.toUpperCase() === 'VECTOR' ? t('벡터') : info.type)
    : rest.state === 'failed' ? '—' : vector === null ? t('확인 중') : vector ? t('벡터') : t('래스터이거나 WFS 로 내지 않음');
  const geometry = sample.state === 'ready' && sample.value.geometryTypes.length ? sample.value.geometryTypes.join(', ') : null;
  const styles = [...new Set([...(info?.styles ?? []), ...(layerCaps?.styles.map((one) => one.name) ?? [])])].filter((one) => one !== info?.defaultStyle);
  const legendStyle = info?.defaultStyle ?? '';

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('카탈로그 › 레이어 · {0}', workspace)} title={layerCaps?.title ?? name} description={qualified}>
        <Link href={`${catalogHref('layers', { workspace, name })}&action=edit`} className={buttonClass}><Pencil size={14} aria-hidden="true" />{t('수정')}</Link>
        <Link href={catalogHref('layers', { workspace })} className={buttonClass}><List size={14} aria-hidden="true" />{t('레이어 목록')}</Link>
        <Link href="/admin/map-preview" className={buttonClass}><MapIcon size={14} aria-hidden="true" />{t('지도 미리보기')}</Link>
      </PageHeader>

      {rest.state === 'failed' ? <Notice tone="danger" title={t('레이어를 불러오지 못했습니다')}>{t(rest.message)}</Notice> : null}

      <div className="grid gap-6 xl:grid-cols-[minmax(0,2fr)_minmax(18rem,1fr)]">
        <div className="flex min-w-0 flex-col gap-6">
          <LayerMap layer={qualified} bbox={layerCaps?.bbox ?? null} dimensions={layerCaps?.dimensions ?? NO_DIMENSIONS} editable={vector === true} onSaved={() => setSampleRevision((revision) => revision + 1)} />
          <VectorTilePreview layer={qualified} bbox={layerCaps?.bbox ?? null} />

          <Section
            title={t('속성')}
            aside={sample.state === 'ready' ? (sample.value.total !== null ? t('전체 {0}개 중 {1}개', sample.value.total.toLocaleString(currentTag()), sample.value.rows.length) : t('처음 {0}개', sample.value.rows.length)) : undefined}
            description={geometry ? t('도형: {0}', geometry) : undefined}
          >
            {sample.state === 'loading' ? <p className="flex items-center gap-2 text-sm text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('받는 중…')}</p> : null}
            {sample.state === 'failed' ? <p className="text-sm text-muted">{t('속성 표를 볼 수 없습니다')}{vector === false ? t('(래스터 레이어이거나 WFS 로 내지 않는 레이어)') : ''} — {t(sample.message)}</p> : null}
            {sample.state === 'ready' && sample.value.rows.length === 0 ? <p className="text-sm text-muted">{t('피처가 없습니다.')}</p> : null}
            {sample.state === 'ready' && sample.value.rows.length ? (
              <TableWrap label={t('{0} 속성 표', name)}>
                <thead><tr>{sample.value.columns.map((column) => <Th key={column}>{column}</Th>)}</tr></thead>
                <tbody>
                  {sample.value.rows.map((row, index) => (
                    <tr key={index}>
                      {sample.value.columns.map((column) => <Td key={column} label={column} className="max-w-[16rem] truncate text-xs tabular-nums">{row[column] ?? ''}</Td>)}
                    </tr>
                  ))}
                </tbody>
              </TableWrap>
            ) : null}
          </Section>
        </div>

        <div className="flex min-w-0 flex-col gap-6">
          <Section title={t('정보')}>
            <dl className="grid grid-cols-[6.5rem_minmax(0,1fr)] gap-x-3 gap-y-2 text-sm">
              <dt className="text-muted">{t('이름')}</dt><dd className="break-all font-mono">{qualified}</dd>
              <dt className="text-muted">{t('종류')}</dt><dd>{kind}{geometry ? ` · ${geometry}` : ''}</dd>
              <dt className="text-muted">{t('원본')}</dt><dd className="break-all font-mono">{info?.resource ?? (rest.state === 'loading' ? '…' : '—')}</dd>
              <dt className="text-muted">{t('기본 스타일')}</dt>
              <dd className="break-all">{info?.defaultStyle ? <Link href={styleHref(workspace, info.defaultStyle)} className="font-mono text-accent">{info.defaultStyle}</Link> : rest.state === 'loading' ? '…' : '—'}</dd>
              {styles.length ? <><dt className="text-muted">{t('다른 스타일')}</dt><dd className="flex flex-wrap gap-x-2 font-mono">{styles.map((one) => <Link key={one} href={styleHref(workspace, one)} className="text-accent">{one}</Link>)}</dd></> : null}
              <dt className="text-muted">{t('조회')}</dt><dd>{(info?.queryable ?? layerCaps?.queryable) ? t('GetFeatureInfo 가능') : info || layerCaps ? t('조회 안 됨') : '…'}</dd>
              <dt className="text-muted">{t('경위도 범위')}</dt>
              <dd className="font-mono text-xs">{layerCaps?.bbox ? `${layerCaps.bbox.map((one) => one.toFixed(5)).join(', ')}` : caps.state === 'loading' ? '…' : '—'}
                {/* 원본은 레이어와 이름이 같을 때만 찾는다. */}
                {info?.resource && info.resource.split(':').pop() === name ? (
                  <button type="button" onClick={() => void recalculate()} disabled={bounds.busy} title={t('원본 데이터를 읽어 레이어 범위를 다시 계산합니다.')} className={`${buttonClass} !h-7 mt-1 flex font-sans`}>
                    <RefreshCw size={12} className={bounds.busy ? 'animate-spin' : ''} aria-hidden="true" />{t('범위 다시 계산')}
                  </button>
                ) : null}
                {bounds.error ? <span role="alert" className="mt-1 block font-sans text-danger">{bounds.error}</span> : null}
              </dd>
              <dt className="text-muted">{t('좌표계')}</dt>
              <dd className="font-mono text-xs">{layerCaps?.crs.length ? <span title={layerCaps.crs.join('\n')}>{layerCaps.crs.slice(0, 6).join(', ')}{layerCaps.crs.length > 6 ? t(' 외 {0}개', layerCaps.crs.length - 6) : ''}</span> : caps.state === 'loading' ? '…' : '—'}</dd>
            </dl>
          </Section>

          {vector !== false ? <FeatureDownload layer={qualified} /> : null}

          <Section title={t('범례')}>
            <LegendPreview url={`/api/tastegeo/map?${new URLSearchParams({ SERVICE: 'WMS', VERSION: '1.3.0', REQUEST: 'GetLegendGraphic', FORMAT: 'image/png', LAYER: qualified, ...(legendStyle ? { STYLE: legendStyle } : {}) })}`} name={name} />
          </Section>

          <Section title="Capabilities" description={t('WMS GetCapabilities 의 이 레이어 항목')}>
            {caps.state === 'loading' ? <p className="text-sm text-muted">{t('받는 중…')}</p> : null}
            {caps.state === 'failed' ? <p className="text-sm text-danger">{t(caps.message)}</p> : null}
            {caps.state === 'ready' && !layerCaps ? <p className="text-sm text-muted">{t('WMS Capabilities 에 이 레이어가 없습니다(꺼져 있거나 WMS 로 내지 않는 레이어).')}</p> : null}
            {layerCaps ? (
              <dl className="grid grid-cols-[6.5rem_minmax(0,1fr)] gap-x-3 gap-y-2 text-sm">
                <dt className="text-muted">{t('이름')}</dt><dd className="break-all font-mono">{layerCaps.name}</dd>
                <dt className="text-muted">{t('제목')}</dt><dd>{layerCaps.title ?? '—'}</dd>
                <dt className="text-muted">{t('요약')}</dt><dd className="whitespace-pre-line">{layerCaps.abstract ?? '—'}</dd>
                <dt className="text-muted">{t('키워드')}</dt><dd>{layerCaps.keywords.length ? layerCaps.keywords.join(', ') : '—'}</dd>
              </dl>
            ) : null}
            <Link href="/admin/services/wms" className="mt-3 inline-flex items-center gap-1 text-xs text-accent"><ExternalLink size={12} aria-hidden="true" />{t('WMS 서비스 화면')}</Link>
          </Section>
        </div>
      </div>
    </div>
  );
}

const NO_DIMENSIONS: LayerDimension[] = [];

/** 피처 내려받기 — 형식을 골라 레이어의 피처를 파일로 받는다(서버의 개수 · 크기 한도 안에서). */
function FeatureDownload({ layer }: { layer: string }) {
  const t = useT();
  const [format, setFormat] = useTabState<FeatureFormatKey>('layerDetail.format', 'shape-zip');
  return (
    <Section title={t('피처 내려받기')} description={t('레이어의 피처를 파일로 받습니다. 서버의 피처 개수 · 응답 크기 한도가 걸립니다.')}>
      <div className="flex flex-wrap items-center gap-2">
        <select value={format} onChange={(event) => setFormat(event.target.value as FeatureFormatKey)} className={`${inputClass} !h-9 min-w-0 flex-1`} aria-label={t('내려받을 형식')}>
          {FEATURE_FORMATS.map((one) => <option key={one.key} value={one.key}>{one.label}</option>)}
        </select>
        <a href={featureDownloadHref(layer, format)} download className={`${buttonClass} !h-9`}><Download size={14} aria-hidden="true" />{t('내려받기')}</a>
      </div>
    </Section>
  );
}

/** 그 레이어만 그리는 지도 — 경위도 범위가 있으면 거기로 맞추고, 누르면 GetFeatureInfo. 시간 · 높이가 있으면 고른다. 벡터 레이어는 피처를 편집한다. */
function LayerMap({ layer, bbox, dimensions, editable, onSaved }: { layer: string; bbox: [number, number, number, number] | null; dimensions: LayerDimension[]; editable: boolean; onSaved: () => void }) {
  const t = useT();
  const element = useRef<HTMLDivElement>(null);
  const mapRef = useRef<import('ol/Map').default | null>(null);
  const fitRef = useRef<((box: [number, number, number, number]) => void) | null>(null);
  const sourceRef = useRef<import('ol/source/ImageWMS').default | null>(null);
  // 고른 시간 · 높이, 피처 정보 결과, 지도 위치는 탭에 남는다(다른 탭에 갔다 와도 그대로).
  const [chosen, setChosen] = useTabState<Record<string, string>>('layerDetail.dimensions', {});
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(true);
  const [info, setInfo] = useTabState<unknown>('layerDetail.info', null);
  const [ready, setReady] = useState(false);
  const [mapObject, setMapObject] = useState<import('ol/Map').default | null>(null);
  const [editing, setEditing] = useTabState('layerDetail.editing', false);
  const editingRef = useRef(editing);
  useEffect(() => { editingRef.current = editing; }, [editing]);
  const [view, setView] = useTabState<{ center: number[]; zoom: number } | null>('layerDetail.view', null);
  const viewRef = useRef(view);
  useEffect(() => { viewRef.current = view; }, [view]);
  // 남은 지도 위치로 다시 열었으면 레이어 범위로 맞추지 않는다(범위 단추로는 맞출 수 있다).
  const restoredRef = useRef(false);

  useEffect(() => {
    let disposed = false;
    Promise.all([import('ol/Map'), import('ol/View'), import('ol/layer/Image'), import('ol/source/ImageWMS'), import('ol/control'), import('ol/proj')]).then(([MapModule, ViewModule, ImageLayerModule, ImageWMSModule, controlModule, projModule]) => {
      if (disposed || !element.current) return;
      const source = new ImageWMSModule.default({ url: '/api/tastegeo/map', params: { LAYERS: layer, QUERY_LAYERS: layer, STYLES: '', FORMAT: 'image/png', TRANSPARENT: true }, ratio: 1, serverType: 'geoserver' });
      source.setImageLoadFunction(wmsImageLoader((message) => { if (!disposed) setError(message); }));
      sourceRef.current = source;
      source.on('imageloadstart', () => { setLoading(true); setError(''); });
      source.on('imageloadend', () => setLoading(false));
      source.on('imageloaderror', () => setLoading(false));
      restoredRef.current = viewRef.current !== null;
      const view = new ViewModule.default({ center: viewRef.current?.center ?? [14135126, 4518366], zoom: viewRef.current?.zoom ?? 7, projection: 'EPSG:3857' });
      const map = new MapModule.default({ target: element.current, layers: [new ImageLayerModule.default({ source })], view, controls: controlModule.defaults({ attribution: false, rotate: false }) });
      map.on('moveend', () => { const center = view.getCenter(); const zoom = view.getZoom(); if (center && zoom !== undefined) setView({ center: [...center], zoom }); });
      map.on('singleclick', async (event) => {
        if (editingRef.current) return;
        const url = source.getFeatureInfoUrl(event.coordinate, view.getResolution() ?? 1, 'EPSG:3857', { INFO_FORMAT: 'application/json', FEATURE_COUNT: 5 });
        if (!url) return;
        try { const response = await fetch(url); const text = await response.text(); if (!response.ok) throw new Error(text); try { setInfo(parseFeatureJson(text)); } catch { setInfo({ response: text }); } }
        catch (caught) { setInfo({ error: caught instanceof Error ? caught.message.slice(0, 300) : t('GetFeatureInfo 요청 실패') }); }
      });
      fitRef.current = (box) => {
        const extent = projModule.transformExtent(box, 'EPSG:4326', 'EPSG:3857');
        if (extent.every(Number.isFinite) && extent[2] > extent[0] && extent[3] > extent[1]) view.fit(extent, { padding: [24, 24, 24, 24], maxZoom: 18 });
      };
      mapRef.current = map;
      setMapObject(map);
      setReady(true);
    });
    return () => { disposed = true; mapRef.current?.setTarget(undefined); mapRef.current = null; setMapObject(null); };
  }, [layer, t, setInfo, setView]);

  useEffect(() => { if (ready && bbox && !restoredRef.current) fitRef.current?.(bbox); }, [ready, bbox]);
  // 고른 시간 · 높이(없으면 기본값)를 지도와 GetFeatureInfo 요청에 싣는다.
  useEffect(() => { if (ready && dimensions.length) sourceRef.current?.updateParams(dimensionParameters(dimensions, chosen)); }, [ready, dimensions, chosen]);

  return (
    <Section
      title={t('지도')}
      aside={(
        <span className="flex items-center gap-3">
          {loading ? <span>{t('그리는 중…')}</span> : null}
          {editable ? <button type="button" onClick={() => setEditing(!editing)} aria-pressed={editing} className={`${buttonClass} !h-8 ${editing ? '!border-accent text-accent' : ''}`}><PencilRuler size={14} aria-hidden="true" />{editing ? t('편집 끝내기') : t('피처 편집')}</button> : null}
        </span>
      )}
    >
      <DimensionPicker dimensions={dimensions} chosen={chosen} onChange={(name, value) => setChosen((current) => ({ ...current, [name]: value }))} />
      <div className="relative">
        <div ref={element} className="h-[24rem] w-full overflow-hidden rounded border border-line bg-[var(--bg-deep)]" aria-label={t('{0} 지도', layer)} />
        {bbox ? (
          <button type="button" onClick={() => fitRef.current?.(bbox)} className="absolute right-2 top-2 grid size-8 place-items-center rounded bg-surface text-muted shadow hover:text-ink" title={t('레이어 범위로')} aria-label={t('레이어 범위로')}>
            <Crosshair size={15} aria-hidden="true" />
          </button>
        ) : null}
      </div>
      {error ? <Notice tone="danger">{t(error)}</Notice> : null}
      {editing && editable && mapObject ? <FeatureEditor map={mapObject} layer={layer} onSaved={() => { sourceRef.current?.updateParams({ _: Date.now() }); setInfo(null); onSaved(); }} /> : (
        <>
          <p className="mt-2 text-xs text-muted">{t('지도를 누르면 그 자리의 피처 정보(GetFeatureInfo)가 아래에 나옵니다.')}</p>
          {info ? <JsonViewer value={info} className="mt-2 max-h-64" /> : null}
        </>
      )}
    </Section>
  );
}
