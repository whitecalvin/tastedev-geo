'use client';

import { useCallback, useEffect, useState } from 'react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import {
  EMPTY_GRID_INPUT, GRID_CRS, finestResolution, gridInputOf, gridSetBody, gridSetProblem, parseGridSet, parseGridSetNames,
  type GridSet, type GridSetInput,
} from '@/lib/tastegeo/gridsets';
import { EmptyState, Section } from '@/components/ui/section';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, iconButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { currentTag, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

const MAX_SHOWN = 30;

async function messageOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.trim().slice(0, 200) || `HTTP ${response.status}`; }
}

const gwc = (path: string, init?: RequestInit) => fetch(`/api/tastegeo/gwc/${path}`, { cache: 'no-store', ...init });

/**
 * 타일 격자 — 타일 캐시 화면 아래. 기본 격자는 읽기만, TASTEGEO 연결에서는 사용자 격자를 더하고 고치고 지운다
 * (GWC REST /gwc/rest/gridsets/<이름>, 카탈로그에 남는다). 클라이언트는 Capabilities 에서 배치를 읽는다.
 */
export function GridSets({ editable, onNotice }: { editable: boolean; onNotice: (notice: { tone: 'ok' | 'danger'; text: string }) => void }) {
  const t = useT();
  const [grids, setGrids] = useState<GridSet[] | null>(null);
  // 더하거나 고치던 격자 입력은 탭에 남는다.
  const [form, setForm] = useTabState<{ mode: 'create' | 'edit'; input: GridSetInput } | null>('gridsets.form', null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    const response = await gwc('gridsets.json').catch(() => null);
    if (!response?.ok) { setGrids([]); return; }
    const names = parseGridSetNames(await response.json().catch(() => null)).slice(0, MAX_SHOWN);
    const details = await Promise.all(names.map(async (name) => {
      const one = await gwc(`gridsets/${encodeURIComponent(name)}.json`).catch(() => null);
      return one?.ok ? parseGridSet(await one.json().catch(() => null)) : null;
    }));
    setGrids(details.filter((one): one is GridSet => one !== null));
  }, []);
  useEffect(() => { queueMicrotask(() => void load()); }, [load]);

  const save = async () => {
    if (!form) return;
    const found = gridSetProblem(form.input);
    setProblem(found);
    if (found) return;
    setBusy(true);
    const name = form.input.name.trim();
    const response = await gwc(`gridsets/${encodeURIComponent(name)}.json`, { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify(gridSetBody(form.input)) });
    setBusy(false);
    if (!response.ok) { setProblem(await messageOf(response)); return; }
    setForm(null);
    onNotice({ tone: 'ok', text: t('격자 {0} 을(를) 저장했습니다.', name) });
    await load();
  };
  const remove = async (name: string) => {
    if (!window.confirm(t('격자 {0} 을(를) 지울까요? 이 격자로 캐시한 타일은 더 쓰이지 않습니다.', name))) return;
    const response = await gwc(`gridsets/${encodeURIComponent(name)}.json`, { method: 'DELETE' });
    onNotice(response.ok ? { tone: 'ok', text: t('격자 {0} 을(를) 지웠습니다.', name) } : { tone: 'danger', text: t('지우지 못했습니다 — {0}', await messageOf(response)) });
    await load();
  };
  const number = (value: number) => value.toLocaleString(currentTag(), { maximumFractionDigits: 6 });
  const field = (key: keyof GridSetInput, label: string, extra: React.InputHTMLAttributes<HTMLInputElement> = {}) => (
    <label className={labelClass}>{label}
      <input value={form?.input[key] ?? ''} onChange={(event) => form && setForm({ ...form, input: { ...form.input, [key]: event.target.value } })} className={`${inputClass} w-36`} {...extra} />
    </label>
  );

  return (
    <Section title={t('타일 격자')} aside={editable ? undefined : t('기본 격자만 — 사용자 격자는 TASTEGEO 연결에서')}>
      {grids === null ? <p className="text-sm text-muted">{t('불러오는 중…')}</p> : grids.length === 0 ? <EmptyState>{t('격자 목록을 읽지 못했습니다.')}</EmptyState> : (
        <TableWrap label={t('타일 격자')}>
          <thead><tr><Th>{t('이름')}</Th><Th>EPSG</Th><Th className="text-right">{t('원점')}</Th><Th className="text-right">{t('0단계 타일')}</Th><Th className="text-right">{t('해상도(0단계 → 최대)')}</Th><Th className="text-right">{t('단계')}</Th><Th className="w-20" /></tr></thead>
          <tbody>
            {grids.map((grid) => (
              <tr key={grid.name}>
                <Td label={t('이름')} className="font-mono text-xs">{grid.name}{grid.builtin ? <span className="ml-1.5 text-[10.5px] text-muted">({t('기본')})</span> : null}</Td>
                <Td label="EPSG" className="tabular-nums">{grid.epsg}</Td>
                <Td label={t('원점')} className="text-right tabular-nums text-xs">{number(grid.originX)}, {number(grid.originY)}</Td>
                <Td label={t('0단계 타일')} className="text-right tabular-nums">{grid.tilesWide} × {grid.tilesHigh}</Td>
                <Td label={t('해상도(0단계 → 최대)')} className="text-right tabular-nums text-xs">{number(grid.resolution)} → {number(finestResolution(grid))}</Td>
                <Td label={t('단계')} className="text-right tabular-nums">0 ~ {grid.maxLevel}</Td>
                <Td className="text-right">
                  {editable && !grid.builtin ? (
                    <span className="inline-flex gap-1">
                      <button type="button" onClick={() => { setProblem(null); setForm({ mode: 'edit', input: gridInputOf(grid) }); }} className={iconButtonClass} aria-label={t('{0} 고치기', grid.name)}><Pencil size={14} /></button>
                      <button type="button" onClick={() => void remove(grid.name)} className={`${iconButtonClass} hover:text-danger`} aria-label={t('{0} 지우기', grid.name)}><Trash2 size={14} /></button>
                    </span>
                  ) : null}
                </Td>
              </tr>
            ))}
          </tbody>
        </TableWrap>
      )}
      {editable && !form ? (
        <button type="button" onClick={() => { setProblem(null); setForm({ mode: 'create', input: EMPTY_GRID_INPUT }); }} className={`${buttonClass} mt-3`}><Plus size={14} aria-hidden="true" />{t('격자 더하기')}</button>
      ) : null}
      {form ? (
        <form onSubmit={(event) => { event.preventDefault(); void save(); }} className="mt-4 flex flex-col gap-3 rounded-md border border-line p-4">
          <div className="flex flex-wrap items-end gap-3">
            {field('name', t('이름'), { readOnly: form.mode === 'edit', className: `${inputClass} w-48 font-mono` })}
            <label className={labelClass}>{t('좌표계')}
              <select value={form.input.epsg} onChange={(event) => setForm({ ...form, input: { ...form.input, epsg: event.target.value } })} className={inputClass}>
                {GRID_CRS.map((code) => <option key={code} value={String(code)}>EPSG:{code}</option>)}
              </select>
            </label>
            {field('originX', t('원점 X(왼쪽)'), { inputMode: 'decimal' })}
            {field('originY', t('원점 Y(아래)'), { inputMode: 'decimal' })}
          </div>
          <div className="flex flex-wrap items-end gap-3">
            {field('tilesWide', t('0단계 가로 타일'), { inputMode: 'numeric' })}
            {field('tilesHigh', t('0단계 세로 타일'), { inputMode: 'numeric' })}
            {field('resolution', t('0단계 해상도(단위/화소)'), { inputMode: 'decimal' })}
            {field('maxLevel', t('최대 단계'), { inputMode: 'numeric' })}
          </div>
          <p className="text-xs text-muted">{problem ? <span className="text-danger">{t(problem)}</span> : t('타일은 256 화소, 단계마다 해상도가 반이 됩니다. 원점은 0단계 행렬의 왼쪽 아래 모서리입니다.')}</p>
          <div className="flex gap-2">
            <button type="submit" disabled={busy} className={primaryButtonClass}>{t('저장')}</button>
            <button type="button" onClick={() => setForm(null)} className={buttonClass}>{t('취소')}</button>
          </div>
        </form>
      ) : null}
    </Section>
  );
}
