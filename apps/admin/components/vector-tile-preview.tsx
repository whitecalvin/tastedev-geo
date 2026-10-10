'use client';

import { useEffect, useRef, useState } from 'react';
import { parseLayerConfig } from '@/lib/tastegeo/tile-cache';
import { hasVectorTiles, vectorTileTemplate } from '@/lib/tastegeo/vector-tile';
import { Section } from '@/components/ui/section';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

/**
 * 벡터 타일 미리보기 — 서버가 이 레이어를 Mapbox 벡터 타일(MVT)로 줄 때만(타일 캐시의 형식 목록) 보인다.
 * OpenLayers 가 /api/tastegeo/vector-tile 로 타일을 받아 기본 꼴로 그리고, 누른 피처의 속성을 아래 표에 보인다.
 */
export function VectorTilePreview({ layer, bbox }: { layer: string; bbox: [number, number, number, number] | null }) {
  const t = useT();
  const [available, setAvailable] = useState(false);
  // 누른 피처의 속성은 레이어마다 탭에 남는다.
  const [picked, setPicked] = useTabState<Array<[string, string]> | null>(`vectorTile.picked.${layer}`, null);
  const [failed, setFailed] = useState(false);
  const target = useRef<HTMLDivElement>(null);
  // 배열은 그릴 때마다 새로 오므로 값으로 비교한다.
  const bboxKey = bbox ? bbox.join(',') : '';

  useEffect(() => {
    let cancelled = false;
    fetch(`/api/tastegeo/gwc/layers/${encodeURIComponent(layer)}.json`, { cache: 'no-store' })
      .then(async (response) => (response.ok ? parseLayerConfig(await response.json()) : null))
      .then((config) => { if (!cancelled) setAvailable(Boolean(config && hasVectorTiles(config.formats))); })
      .catch(() => undefined);
    return () => { cancelled = true; };
  }, [layer]);

  useEffect(() => {
    if (!available || !target.current) return;
    let map: import('ol/Map').default | null = null;
    let disposed = false;
    Promise.all([import('ol/Map'), import('ol/View'), import('ol/layer/VectorTile'), import('ol/source/VectorTile'), import('ol/format/MVT'), import('ol/proj')]).then(
      ([MapModule, ViewModule, LayerModule, SourceModule, FormatModule, projModule]) => {
        if (disposed || !target.current) return;
        const source = new SourceModule.default({ format: new FormatModule.default(), url: vectorTileTemplate(layer), maxZoom: 22 });
        source.on('tileloaderror', () => setFailed(true));
        const view = new ViewModule.default({ center: [0, 0], zoom: 1 });
        map = new MapModule.default({ target: target.current, layers: [new LayerModule.default({ source })], view });
        const box = bboxKey ? bboxKey.split(',').map(Number) : null;
        if (box?.length === 4) {
          const extent = projModule.transformExtent(box, 'EPSG:4326', 'EPSG:3857');
          if (extent.every(Number.isFinite) && extent[2] > extent[0] && extent[3] > extent[1]) view.fit(extent, { padding: [24, 24, 24, 24], maxZoom: 18 });
        }
        map.on('singleclick', (event) => {
          const feature = map?.getFeaturesAtPixel(event.pixel, { hitTolerance: 4 })[0];
          if (!feature) { setPicked(null); return; }
          const properties = Object.entries(feature.getProperties()).filter(([key]) => key !== 'geometry' && key !== 'layer');
          setPicked(properties.map(([key, value]) => [key, typeof value === 'object' ? JSON.stringify(value) : String(value)]));
        });
      },
    );
    return () => { disposed = true; map?.setTarget(undefined); };
  }, [available, layer, bboxKey, setPicked]);

  if (!available) return null;
  return (
    <Section title={t('벡터 타일')} description={t('이 레이어를 Mapbox 벡터 타일(MVT)로 그립니다 — 지도에서 피처를 누르면 속성을 봅니다.')}>
      <div ref={target} className="h-72 w-full overflow-hidden rounded-md border border-line bg-[var(--bg-row)]" />
      {failed ? <p className="mt-2 text-xs text-danger">{t('타일을 받지 못했습니다.')}</p> : null}
      {picked ? (
        picked.length ? (
          <div className="mt-3">
            <TableWrap label={t('누른 피처')}>
              <thead><tr><Th>{t('속성')}</Th><Th>{t('값')}</Th></tr></thead>
              <tbody>{picked.map(([key, value]) => <tr key={key}><Td label={t('속성')} className="font-mono text-xs">{key}</Td><Td label={t('값')} className="text-xs">{value}</Td></tr>)}</tbody>
            </TableWrap>
          </div>
        ) : <p className="mt-2 text-xs text-muted">{t('속성이 없습니다.')}</p>
      ) : null}
    </Section>
  );
}
