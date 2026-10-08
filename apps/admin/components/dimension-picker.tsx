'use client';

import type { LayerDimension } from '@/lib/tastegeo/layer-detail';
import { inputClass } from '@/lib/ui';
import { useT } from '@/lib/i18n/client';

// WMS 차원 고르기 — 시간 · 높이처럼 값이 여럿인 레이어(시간 색인 모자이크 등)에서 그릴 값을 고른다.
// 고른 값은 WMS 매개변수(TIME · ELEVATION · DIM_…)로 지도와 GetFeatureInfo 에 실린다.

/** 차원 이름의 WMS 매개변수 — time · elevation 은 그대로, 나머지는 DIM_ 을 붙인다. */
export function dimensionParameter(name: string): string {
  const upper = name.toUpperCase();
  return upper === 'TIME' || upper === 'ELEVATION' ? upper : `DIM_${upper}`;
}

/** 고른 값(없으면 기본값)을 WMS 매개변수로. */
export function dimensionParameters(dimensions: LayerDimension[], chosen: Record<string, string>): Record<string, string> {
  return Object.fromEntries(dimensions.map((one) => [dimensionParameter(one.name), chosen[one.name] || one.defaultValue || one.values.at(-1) || '']));
}

export function DimensionPicker({ dimensions, chosen, onChange }: { dimensions: LayerDimension[]; chosen: Record<string, string>; onChange: (name: string, value: string) => void }) {
  const t = useT();
  if (dimensions.length === 0) return null;
  const label = (name: string) => (name === 'time' ? t('시간') : name === 'elevation' ? t('높이') : name);
  return (
    <div className="mb-2 flex flex-wrap items-center gap-3 text-sm">
      {dimensions.map((dimension) => {
        const value = chosen[dimension.name] || dimension.defaultValue || dimension.values.at(-1) || '';
        // 시간은 최신이 위로.
        const values = dimension.name === 'time' ? [...dimension.values].reverse() : dimension.values;
        return (
          <label key={dimension.name} className="flex items-center gap-2">
            <span className="text-muted">{label(dimension.name)}</span>
            <select value={value} onChange={(event) => onChange(dimension.name, event.target.value)} className={`${inputClass} !h-8 !w-auto font-mono text-xs`} aria-label={t('{0} 고르기', label(dimension.name))}>
              {values.map((one) => <option key={one} value={one}>{one === dimension.defaultValue ? t('{0} (기본)', one) : one}</option>)}
            </select>
          </label>
        );
      })}
    </div>
  );
}
