'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import { ArrowLeftRight, GitCompare, LoaderCircle } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import {
  compareMapHref, diffDocuments, imageSize, LAYER_NAME, pixelDifference, unionBox,
  type CompareSide, type DiffRow,
} from '@/lib/tastegeo/compare';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

type Result = { left: CompareSide; right: CompareSide; layer: string };

async function side(server: string, layer: string): Promise<CompareSide> {
  const response = await fetch(`/api/compare/layer?${new URLSearchParams({ server, layer })}`, { cache: 'no-store' });
  if (!response.ok) {
    const body = await response.json().catch(() => null) as ApiErrorBody | null;
    throw new Error(body?.message ?? `HTTP ${response.status}`);
  }
  return response.json() as Promise<CompareSide>;
}

/** 그림을 받아 그 서버의 오류(시간 초과 · WMS 예외)를 글로 꺼낸다. 성공이면 화면에 쓸 object URL 과 비트맵. */
async function loadMap(name: string, src: string): Promise<{ url: string; bitmap: ImageBitmap }> {
  const response = await fetch(src, { cache: 'no-store' });
  const type = response.headers.get('content-type') ?? '';
  if (!response.ok || !type.startsWith('image/')) {
    const text = await response.text().catch(() => '');
    let detail = text;
    try { detail = (JSON.parse(text) as ApiErrorBody).message; } catch { detail = text.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim(); }
    const shown = detail.slice(0, 200) || `HTTP ${response.status}`;
    throw new Error(shown.includes(name) ? shown : `${name}: ${shown}`);
  }
  const blob = await response.blob();
  return { url: URL.createObjectURL(blob), bitmap: await createImageBitmap(blob) };
}

/** 두 지도를 같은 범위로 그려 나란히 놓고, 다른 화소를 빨갛게 칠한 차이 그림과 비율을 보인다. */
function MapDiff({ result }: { result: Result }) {
  const t = useT();
  const box = unionBox(result.left.bbox, result.right.bbox);
  const size = box ? imageSize(box) : null;
  const leftSrc = box && size ? compareMapHref(result.left.server.id, result.layer, box, size) : null;
  const rightSrc = box && size ? compareMapHref(result.right.server.id, result.layer, box, size) : null;
  const canvas = useRef<HTMLCanvasElement>(null);
  const [state, setState] = useState<{ ratio: number | null; errors: string[]; urls: [string | null, string | null] }>({ ratio: null, errors: [], urls: [null, null] });

  useEffect(() => {
    if (!leftSrc || !rightSrc || !size) return;
    let alive = true;
    const made: string[] = [];
    Promise.allSettled([loadMap(result.left.server.name, leftSrc), loadMap(result.right.server.name, rightSrc)]).then(([first, second]) => {
      for (const one of [first, second]) if (one.status === 'fulfilled') made.push(one.value.url);
      if (!alive) return;
      const errors = [first, second].flatMap((one) => (one.status === 'rejected' ? [one.reason instanceof Error ? one.reason.message : String(one.reason)] : []));
      const urls: [string | null, string | null] = [first.status === 'fulfilled' ? first.value.url : null, second.status === 'fulfilled' ? second.value.url : null];
      if (first.status !== 'fulfilled' || second.status !== 'fulfilled') { setState({ ratio: null, errors, urls }); return; }
      const a = first.value.bitmap; const b = second.value.bitmap;
      const read = (image: ImageBitmap) => {
        const scratch = document.createElement('canvas');
        scratch.width = size.width; scratch.height = size.height;
        const context = scratch.getContext('2d')!;
        context.drawImage(image, 0, 0, size.width, size.height);
        return context.getImageData(0, 0, size.width, size.height).data;
      };
      const { ratio, mask } = pixelDifference(read(a), read(b));
      const target = canvas.current;
      if (target) {
        target.width = size.width; target.height = size.height;
        const context = target.getContext('2d')!;
        context.globalAlpha = 0.35; context.drawImage(a, 0, 0, size.width, size.height); context.globalAlpha = 1;
        const overlay = document.createElement('canvas');
        overlay.width = size.width; overlay.height = size.height;
        overlay.getContext('2d')!.putImageData(new ImageData(mask, size.width, size.height), 0, 0);
        context.drawImage(overlay, 0, 0);
      }
      setState({ ratio, errors: [], urls });
    });
    return () => { alive = false; made.forEach((url) => URL.revokeObjectURL(url)); };
  }, [leftSrc, rightSrc, size, result.left.server.name, result.right.server.name]);

  if (!box || !size || !leftSrc || !rightSrc) return <EmptyState>{t('두 서버 모두 범위(경위도)를 알려 주지 않아 지도를 그리지 않습니다.')}</EmptyState>;
  return (
    <div className="flex flex-col gap-3">
      <div className="grid gap-3 md:grid-cols-3">
        {([[result.left.server.name, state.urls[0]], [result.right.server.name, state.urls[1]]] as const).map(([name, url], index) => (
          <figure key={index} className="flex flex-col gap-1">
            {url ? (
              // eslint-disable-next-line @next/next/no-img-element -- 대리 API 가 그린 WMS 그림(object URL)
              <img src={url} alt={t('{0} 의 {1}', name, result.layer)} width={size.width} height={size.height} className="w-full rounded-md border border-line bg-[var(--bg-deep)]" />
            ) : <div className="grid w-full place-items-center rounded-md border border-line bg-[var(--bg-deep)] text-xs text-muted" style={{ aspectRatio: `${size.width} / ${size.height}` }}>{state.errors.length || state.ratio !== null ? t('그림 없음') : t('그리는 중…')}</div>}
            <figcaption className="truncate text-xs text-muted">{name}</figcaption>
          </figure>
        ))}
        <figure className="flex flex-col gap-1">
          <canvas ref={canvas} className="w-full rounded-md border border-line bg-[var(--bg-deep)]" style={{ aspectRatio: `${size.width} / ${size.height}` }} aria-label={t('다른 화소')} />
          <figcaption className="text-xs text-muted">{t('다른 화소(빨강)')} {state.ratio === null ? '' : `· ${(state.ratio * 100).toFixed(state.ratio > 0 && state.ratio < 0.01 ? 2 : 1)}%`}</figcaption>
        </figure>
      </div>
      {state.errors.map((one) => <p key={one} className="text-xs text-danger">{one}</p>)}
      <p className="text-xs text-muted">{t('범위')} {box.map((one) => one.toFixed(4)).join(', ')} (EPSG:4326) · {size.width}×{size.height} {t('· 기본 스타일')}</p>
    </div>
  );
}

function DiffTable({ name, title, rows }: { name: string; title: string; rows: DiffRow[] }) {
  const t = useT();
  const [all, setAll] = useTabState(`compare.${name}.all`, false);
  const differing = rows.filter((row) => !row.same);
  const shown = all ? rows : differing;
  return (
    <Section title={title} aside={<label className="inline-flex items-center gap-1.5 text-xs font-normal text-muted"><input type="checkbox" checked={all} onChange={(event) => setAll(event.target.checked)} />{t('같은 줄도 보기 · 다른 줄')} {differing.length}{t('개')}</label>}>
      {shown.length === 0 ? <EmptyState>{rows.length ? t('다른 설정이 없습니다.') : t('비교할 문서가 없습니다.')}</EmptyState> : (
        <TableWrap label={title}>
          <thead><tr><Th>{t('항목')}</Th><Th>{t('왼쪽')}</Th><Th>{t('오른쪽')}</Th></tr></thead>
          <tbody>
            {shown.map((row) => (
              <tr key={row.path} className={row.same ? '' : 'bg-warning-soft/40'}>
                <Td label={t('항목')} className="font-mono text-xs">{row.path}</Td>
                <Td label={t('왼쪽')} className={`break-all font-mono text-xs ${row.left === null ? 'text-muted' : ''}`}>{row.left ?? t('없음')}</Td>
                <Td label={t('오른쪽')} className={`break-all font-mono text-xs ${row.right === null ? 'text-muted' : ''}`}>{row.right ?? t('없음')}</Td>
              </tr>
            ))}
          </tbody>
        </TableWrap>
      )}
    </Section>
  );
}

/**
 * 서버 비교 — 두 연결에서 같은 레이어를 읽어 설정(REST 레이어 · 원본 문서)의 차이, WFS 피처 수, 같은 범위로 그린 지도를 맞댄다.
 * 옮겨 온 GeoServer 와 TASTEGEO 가 같게 내는지 확인할 때 쓴다. 읽기만 한다(대리: /api/compare/*).
 */
export function ServerCompare() {
  const t = useT();
  const servers = useServers();
  const current = activeServer(servers);
  const [left, setLeft] = useTabState('compare.left', current?.id ?? servers.servers[0]?.id ?? '');
  const [right, setRight] = useTabState('compare.right', servers.servers.find((one) => one.id !== (current?.id ?? servers.servers[0]?.id))?.id ?? '');
  const [layer, setLayer] = useTabState('compare.layer', '');
  const [names, setNames] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useTabState<Result | null>('compare.result', null);

  useEffect(() => {
    if (!left) return;
    let alive = true;
    fetch(`/api/compare/layers?server=${encodeURIComponent(left)}`, { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : { layers: [] }))
      .then((body: { layers?: string[] }) => { if (alive) setNames(body.layers ?? []); })
      .catch(() => { if (alive) setNames([]); });
    return () => { alive = false; };
  }, [left]);

  const run = async () => {
    setError(null);
    if (!left || !right) { setError(t('두 연결을 고르세요.')); return; }
    if (left === right) { setError(t('서로 다른 연결을 고르세요.')); return; }
    if (!LAYER_NAME.test(layer.trim())) { setError(t('레이어 이름은 워크스페이스:이름 꼴이어야 합니다.')); return; }
    setBusy(true); setResult(null);
    try {
      const [a, b] = await Promise.all([side(left, layer.trim()), side(right, layer.trim())]);
      setResult({ left: a, right: b, layer: layer.trim() });
    } catch (failure) { setError(failure instanceof Error ? failure.message : t('비교하지 못했습니다.')); }
    finally { setBusy(false); }
  };

  const layerRows = useMemo(() => (result ? diffDocuments(result.left.layer ?? undefined, result.right.layer ?? undefined) : []), [result]);
  const resourceRows = useMemo(() => (result ? diffDocuments(result.left.resource ?? undefined, result.right.resource ?? undefined) : []), [result]);
  const label = (id: string) => servers.servers.find((one) => one.id === id)?.name ?? id;

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('연결')} title={t('서버 비교')} description={t('두 연결에서 같은 레이어의 설정 · 피처 수 · 그린 지도를 맞댑니다. 옮긴 뒤 같은 결과를 내는지 확인할 때 씁니다(읽기만).')} />

      <div className="grid items-end gap-3 md:grid-cols-[1fr_auto_1fr_1.2fr_auto]">
        <label className={labelClass}>{t('왼쪽')}<select value={left} onChange={(event) => setLeft(event.target.value)} className={inputClass}>
            {servers.servers.map((one) => <option key={one.id} value={one.id}>{one.name}</option>)}
          </select>
        </label>
        <button type="button" onClick={() => { setLeft(right); setRight(left); }} title={t('왼쪽 · 오른쪽 바꾸기')} aria-label={t('왼쪽 · 오른쪽 바꾸기')} className={`${buttonClass} !px-2.5`}><ArrowLeftRight size={14} aria-hidden="true" /></button>
        <label className={labelClass}>{t('오른쪽')}<select value={right} onChange={(event) => setRight(event.target.value)} className={inputClass}>
            <option value="">{t('고르세요')}</option>
            {servers.servers.map((one) => <option key={one.id} value={one.id}>{one.name}</option>)}
          </select>
        </label>
        <label className={labelClass}>{t('레이어')}<input value={layer} onChange={(event) => setLayer(event.target.value)} onKeyDown={(event) => { if (event.key === 'Enter') void run(); }} list="compare-layer-names" placeholder={t('워크스페이스:이름')} className={`${inputClass} font-mono`} />
          <datalist id="compare-layer-names">{names.map((one) => <option key={one} value={one} />)}</datalist>
        </label>
        <button type="button" onClick={() => void run()} disabled={busy} className={primaryButtonClass}>
          {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <GitCompare size={14} aria-hidden="true" />}{t('비교')}</button>
      </div>

      {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}

      {result ? (
        <>
          <Section title={t('요약')}>
            <TableWrap label={t('비교 요약')}>
              <thead><tr><Th>{t('항목')}</Th><Th>{label(result.left.server.id)}</Th><Th>{label(result.right.server.id)}</Th></tr></thead>
              <tbody>
                <tr><Td label={t('항목')}>{t('종류')}</Td><Td label={t('왼쪽')}>{result.left.server.kind === 'geoserver' ? 'GeoServer' : 'TASTEGEO'}</Td><Td label={t('오른쪽')}>{result.right.server.kind === 'geoserver' ? 'GeoServer' : 'TASTEGEO'}</Td></tr>
                <tr><Td label={t('항목')}>{t('원본')}</Td><Td label={t('왼쪽')}>{result.left.resourceKind === 'featuretype' ? t('피처 타입') : result.left.resourceKind === 'coverage' ? t('커버리지') : '—'}</Td><Td label={t('오른쪽')}>{result.right.resourceKind === 'featuretype' ? t('피처 타입') : result.right.resourceKind === 'coverage' ? t('커버리지') : '—'}</Td></tr>
                <tr className={result.left.hits !== result.right.hits ? 'bg-warning-soft/40' : ''}><Td label={t('항목')}>{t('피처 수')}</Td><Td label={t('왼쪽')} className="tabular-nums">{result.left.hits?.toLocaleString(currentTag()) ?? '—'}</Td><Td label={t('오른쪽')} className="tabular-nums">{result.right.hits?.toLocaleString(currentTag()) ?? '—'}</Td></tr>
                <tr><Td label={t('항목')}>{t('설정 차이')}</Td><Td label={t('왼쪽')} className="tabular-nums" colSpan={2}>{t('레이어')} {layerRows.filter((row) => !row.same).length}{t('줄 · 원본')} {resourceRows.filter((row) => !row.same).length}{t('줄')}</Td></tr>
                {[...result.left.errors.map((one) => [t('왼쪽'), one]), ...result.right.errors.map((one) => [t('오른쪽'), one])].map(([where, text]) => (
                  <tr key={where + text}><Td label={t('항목')} className="text-danger">{t('문제')}</Td><Td label={t('내용')} colSpan={2} className="text-danger">{where}: {text}</Td></tr>
                ))}
              </tbody>
            </TableWrap>
          </Section>
          <Section title={t('그린 지도')}><MapDiff result={result} /></Section>
          <DiffTable name="layer" title={t('레이어 설정')} rows={layerRows} />
          <DiffTable name="resource" title={t('원본 설정(피처 타입 · 커버리지)')} rows={resourceRows} />
        </>
      ) : !busy ? <EmptyState>{t('두 연결과 레이어를 고르고 「비교」를 누르세요.')}</EmptyState> : null}
    </div>
  );
}
