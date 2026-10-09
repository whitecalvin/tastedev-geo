'use client';

import { useEffect, useId, useState } from 'react';
import { useT } from '@/lib/i18n/client';
import { RESOURCE_FORMS, type FieldSpec, type FormValues } from '@/lib/tastegeo/resource-forms';
import { extractResourceList, type ResourceId } from '@/lib/tastegeo/resources';
import { inputClass, labelClass } from '@/lib/ui';

/** 레이어 기본 스타일 고르기 — 워크스페이스 스타일(ws:이름)과 전역 스타일을 제안한다(직접 써도 된다). */
function useStyleChoices(enabled: boolean, workspace: string | undefined): string[] {
  const [choices, setChoices] = useState<string[]>([]);
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    const get = (url: string, id: ResourceId) => fetch(url, { cache: 'no-store' }).then((response) => (response.ok ? response.json() : null)).then((payload) => (payload ? extractResourceList(id, payload).map((one) => one.name) : [])).catch(() => [] as string[]);
    Promise.all([
      workspace ? get(`/api/tastegeo/catalog/styles?${new URLSearchParams({ workspace })}`, 'styles').then((names) => names.map((one) => (one.includes(':') ? one : `${workspace}:${one}`))) : Promise.resolve([] as string[]),
      get('/api/tastegeo/catalog/global-styles', 'global-styles'),
    ]).then(([local, global]) => { if (alive) setChoices([...local, ...global]); });
    return () => { alive = false; };
  }, [enabled, workspace]);
  return choices;
}

/**
 * 카탈로그 양식 — lib/tastegeo/resource-forms.ts 의 칸을 그린다. 만들기 전용 칸은 고칠 때 잠긴다. 틀린 칸 아래에 까닭을 보인다.
 */
export function ResourceForm({ resource, values, onChange, mode, workspace, problems }: {
  resource: ResourceId;
  values: FormValues;
  onChange: (values: FormValues) => void;
  mode: 'create' | 'edit';
  workspace?: string;
  problems: Array<{ field: string; message: string }>;
}) {
  const t = useT();
  const fields = RESOURCE_FORMS[resource] ?? [];
  const styles = useStyleChoices(fields.some((one) => one.kind === 'style'), workspace);
  const listId = useId();
  const set = (field: FieldSpec, value: string | boolean) => onChange({ ...values, [field.id]: value });

  return (
    <div className="grid gap-3 sm:grid-cols-2">
      {fields.map((field) => {
        const locked = field.createOnly && mode === 'edit';
        const problem = problems.find((one) => one.field === field.id);
        const label = <>{t(field.label)}{field.required && !locked ? <span className="ml-0.5 text-danger" aria-hidden="true">*</span> : null}</>;
        const help = problem ? <span className="text-xs font-normal text-danger">{t(problem.message)}</span> : field.help ? <span className="text-xs font-normal text-muted">{t(field.help)}</span> : null;
        const value = values[field.id];
        if (field.kind === 'boolean') {
          return (
            <label key={field.id} className="inline-flex items-start gap-2 text-[13px] font-semibold sm:col-span-2">
              <input type="checkbox" checked={value === true} onChange={(event) => set(field, event.target.checked)} className="mt-0.5" />
              <span>{label}{help ? <span className="block">{help}</span> : null}</span>
            </label>
          );
        }
        const common = { value: String(value ?? ''), disabled: locked, 'aria-invalid': Boolean(problem) || undefined };
        const wide = field.kind === 'textarea' || field.kind === 'list' || field.kind === 'sql' || field.kind === 'viewparams' || field.id === 'url' || field.id === 'uri';
        return (
          <label key={field.id} className={`${labelClass} ${wide ? 'sm:col-span-2' : ''}`}>
            {label}
            {field.kind === 'textarea' ? (
              <textarea {...common} rows={3} onChange={(event) => set(field, event.target.value)} className={`${inputClass} h-auto py-2`} />
            ) : field.kind === 'sql' || field.kind === 'viewparams' ? (
              <textarea {...common} rows={field.kind === 'sql' ? 6 : 3} spellCheck={false} placeholder={field.kind === 'sql' ? 'select id, name, geom from cities where population > %low%' : 'low | 1000 | ^\\d+$'} onChange={(event) => set(field, event.target.value)} className={`${inputClass} h-auto py-2 font-mono text-xs`} />
            ) : field.kind === 'select' ? (
              <select {...common} onChange={(event) => set(field, event.target.value)} className={inputClass}>
                {String(value ?? '') && !field.options?.includes(String(value)) ? <option value={String(value)}>{String(value)}</option> : null}
                {!value ? <option value="">{t('고르세요')}</option> : null}
                {field.options?.map((one) => <option key={one} value={one}>{one}</option>)}
              </select>
            ) : (
              <input
                {...common}
                type={field.kind === 'url' ? 'url' : 'text'}
                list={field.kind === 'style' ? listId : undefined}
                onChange={(event) => set(field, event.target.value)}
                className={`${inputClass} ${field.kind === 'srs' || field.kind === 'style' || field.id === 'name' || field.id === 'nativeName' ? 'font-mono' : ''} disabled:opacity-60`}
              />
            )}
            {field.kind === 'style' ? <datalist id={listId}>{styles.map((one) => <option key={one} value={one} />)}</datalist> : null}
            {help}
          </label>
        );
      })}
    </div>
  );
}
