'use client';

import { useEffect, useState } from 'react';
import { FileDown, LoaderCircle } from 'lucide-react';
import type OlMap from 'ol/Map';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { Notice } from '@/components/ui/notice';
import { inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';
import {
  DEFAULT_PRINT_OPTIONS, PRINT_DPIS, PRINT_SCALES, printFrame, printOptionsProblem, printRequestBody, scaleText,
  type PrintFrame, type PrintOptions,
} from '@/lib/tastegeo/print';

/**
 * 지도 인쇄(TASTEGEO) — 지도 위에 인쇄될 범위를 틀로 보이고, 용지 · 방향 · 축척 · 해상도 · 제목과 범례 · 축척 막대 · 방위표를
 * 골라 PDF 를 받는다. 축척을 고르지 않으면 틀이 지도 화면에 맞춰지고, 그때의 축척을 보인다. 고른 값은 탭에 남는다.
 */

/** 지도가 움직이거나 크기가 바뀔 때마다 인쇄 틀을 다시 셈한다. */
export function usePrintFrame(map: OlMap | null, options: PrintOptions, active: boolean): PrintFrame | null {
  const [frame, setFrame] = useState<PrintFrame | null>(null);
  useEffect(() => {
    if (!map || !active) return;
    const update = () => {
      const size = map.getSize();
      const view = map.getView();
      const center = view.getCenter();
      const resolution = view.getResolution();
      if (!size || !center || !resolution) return;
      const next = printFrame([size[0], size[1]], resolution, [center[0], center[1]], options);
      setFrame((current) => (current && next && JSON.stringify(current) === JSON.stringify(next) ? current : next));
    };
    const key = map.on('postrender', update);
    map.render();
    return () => { map.un('postrender', key.listener); };
  }, [map, options, active]);
  return active ? frame : null;
}

/** 지도 위 인쇄 틀(바깥은 어둡게). */
export function PrintFrameOverlay({ frame }: { frame: PrintFrame | null }) {
  const t = useT();
  if (!frame) return null;
  return (
    <div
      aria-label={t('인쇄 범위')}
      role="img"
      className="pointer-events-none absolute border-2 border-accent"
      style={{ left: frame.left, top: frame.top, width: frame.width, height: frame.height, boxShadow: '0 0 0 9999px rgb(0 0 0 / 0.32)' }}
    >
      <span className="absolute left-1 top-1 rounded bg-surface/90 px-1.5 py-0.5 font-mono text-[11px] text-ink">{scaleText(frame.scale)}</span>
    </div>
  );
}

async function readError(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.replace(/\s+/g, ' ').trim().slice(0, 300) || `HTTP ${response.status}`; }
}

export function usePrintOptions() {
  return useTabState<PrintOptions>('mapPreview.printOptions', DEFAULT_PRINT_OPTIONS);
}

/** 인쇄 설정과 「PDF 만들기」. */
export function PrintPanel({ layer, style, time, frame, options, onChange }: { layer: string; style: string; time?: string; frame: PrintFrame | null; options: PrintOptions; onChange: (options: PrintOptions) => void }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [done, setDone] = useState('');
  const change = (patch: Partial<PrintOptions>) => onChange({ ...options, ...patch });

  const print = async () => {
    const problem = printOptionsProblem(options);
    if (problem) { setError(t(problem)); return; }
    if (!frame || !layer) return;
    setBusy(true); setError(''); setDone('');
    try {
      const body = printRequestBody({ layers: [layer], styles: [style], frame, options, time, legendTitle: t('범례') });
      const response = await fetch('/api/tastegeo/print', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });
      if (!response.ok) { setError(await readError(response)); return; }
      const blob = await response.blob();
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = `${(options.title.trim() || layer).replace(/[\\/:*?"<>|]+/g, '_').slice(0, 80)}.pdf`;
      document.body.append(link);
      link.click();
      link.remove();
      setTimeout(() => URL.revokeObjectURL(url), 10_000);
      const scale = Number(response.headers.get('x-print-scale') ?? frame.scale);
      setDone(t('PDF 를 만들었습니다 — {0}, {1} DPI', scaleText(scale), response.headers.get('x-print-dpi') ?? String(options.dpi)));
    } catch (caught) { setError(caught instanceof Error ? caught.message : t('인쇄하지 못했습니다.')); }
    finally { setBusy(false); }
  };

  return (
    <div className="mt-3 flex flex-col gap-3 border-t border-line pt-3">
      {error ? <Notice tone="danger" onClose={() => setError('')}>{t(error)}</Notice> : null}
      {done ? <Notice tone="ok" onClose={() => setDone('')}>{done}</Notice> : null}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <label className={labelClass}>{t('용지')}
          <select value={options.paper} onChange={(event) => change({ paper: event.target.value as PrintOptions['paper'] })} className={`${inputClass} !h-9`}>
            <option value="A4">A4</option><option value="A3">A3</option>
          </select>
        </label>
        <label className={labelClass}>{t('방향')}
          <select value={options.orientation} onChange={(event) => change({ orientation: event.target.value as PrintOptions['orientation'] })} className={`${inputClass} !h-9`}>
            <option value="landscape">{t('가로')}</option><option value="portrait">{t('세로')}</option>
          </select>
        </label>
        <label className={labelClass}>{t('축척')}
          <select value={options.scale} onChange={(event) => change({ scale: Number(event.target.value) })} className={`${inputClass} !h-9`}>
            <option value={0}>{t('지도 화면에 맞춤')}{frame && options.scale === 0 ? ` (${scaleText(frame.scale)})` : ''}</option>
            {PRINT_SCALES.map((scale) => <option key={scale} value={scale}>{scaleText(scale)}</option>)}
          </select>
        </label>
        <label className={labelClass}>{t('해상도')}
          <select value={options.dpi} onChange={(event) => change({ dpi: Number(event.target.value) })} className={`${inputClass} !h-9`}>
            {PRINT_DPIS.map((dpi) => <option key={dpi} value={dpi}>{dpi} DPI</option>)}
          </select>
        </label>
        <label className={`${labelClass} sm:col-span-2`}>{t('제목')}<input value={options.title} maxLength={120} onChange={(event) => change({ title: event.target.value })} className={`${inputClass} !h-9`} /></label>
        <label className={`${labelClass} sm:col-span-2`}>{t('설명(제목 아래)')}<input value={options.comment} maxLength={300} onChange={(event) => change({ comment: event.target.value })} className={`${inputClass} !h-9`} /></label>
      </div>
      <div className="flex flex-wrap items-center gap-4 text-sm">
        <label className="flex items-center gap-2"><input type="checkbox" checked={options.legend} onChange={(event) => change({ legend: event.target.checked })} />{t('범례')}</label>
        <label className="flex items-center gap-2"><input type="checkbox" checked={options.scaleBar} onChange={(event) => change({ scaleBar: event.target.checked })} />{t('축척 막대')}</label>
        <label className="flex items-center gap-2"><input type="checkbox" checked={options.northArrow} onChange={(event) => change({ northArrow: event.target.checked })} />{t('방위표')}</label>
        <button type="button" onClick={() => void print()} disabled={busy || !frame || !layer} className={`${primaryButtonClass} !h-9 ml-auto`}>{busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <FileDown size={14} aria-hidden="true" />}{t('PDF 만들기')}</button>
      </div>
      <p className="text-xs text-muted">{t('지도 위의 틀 안이 인쇄됩니다. 지도를 옮기거나 확대해 범위를 맞추세요. 한글 제목은 서버에 한글 글꼴이 있어야 바르게 나옵니다.')}</p>
    </div>
  );
}
