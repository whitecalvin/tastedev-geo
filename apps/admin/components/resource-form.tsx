'use client';

import { useEffect, useId, useState } from 'react';
import { LoaderCircle, Play } from 'lucide-react';
import { useT } from '@/lib/i18n/client';
import { RESOURCE_FORMS, sqlViewOf, supportsFileDecoding, supportsPrimaryKeyVisibility, type FieldSpec, type FormValues } from '@/lib/tastegeo/resource-forms';
import { extractResourceList, type ResourceId } from '@/lib/tastegeo/resources';
import { buttonClass, inputClass, labelClass } from '@/lib/ui';

type Preview = { columns: Array<{ name: string; type: string }>; rows: Array<Array<string | null>> };

/** SQL 미리 실행 — 저장 전에 SQL 뷰를 기본값으로 실행해 컬럼과 처음 10행을 본다(PostGIS 저장소). */
function SqlViewPreview({ values, workspace, store }: { values: FormValues; workspace?: string; store?: string }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Preview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const view = sqlViewOf(values);
  if (!view) return null;
  const run = async () => {
    setBusy(true); setError(null); setResult(null);
    try {
      const response = await fetch('/api/tastegeo/catalog/sqlview-preview', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ workspace, store, virtualTable: view }) });
      const payload = await response.json().catch(() => null) as (Preview & { message?: string }) | null;
      if (!response.ok || !payload) setError(payload?.message ?? `HTTP ${response.status}`);
      else setResult(payload);
    } catch { setError(t('서버에 연결할 수 없습니다.')); } finally { setBusy(false); }
  };
  return (
    <div className="flex flex-col gap-2 sm:col-span-2">
      <div>
        <button type="button" onClick={() => void run()} disabled={busy || !workspace || !store} className={`${buttonClass} !h-9`}>
          {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Play size={14} aria-hidden="true" />}{t('SQL 미리 실행')}
        </button>
        <span className="ml-2 text-xs text-muted">{t('매개변수 기본값으로 실행해 컬럼과 처음 10행을 봅니다. 저장하지 않습니다.')}</span>
      </div>
      {error ? <p role="alert" className="text-sm text-danger">{error}</p> : null}
      {result ? (
        <div className="max-h-72 overflow-auto rounded border border-line">
          <table className="w-full text-xs" aria-label={t('SQL 미리 실행 결과')}>
            <thead className="sticky top-0 bg-head"><tr>{result.columns.map((column) => <th key={column.name} className="px-2 py-1 text-left font-semibold">{column.name}<span className="ml-1 font-normal text-muted">{column.type}</span></th>)}</tr></thead>
            <tbody>
              {result.rows.length === 0 ? <tr><td colSpan={result.columns.length} className="px-2 py-1 text-muted">{t('행이 없습니다.')}</td></tr> : null}
              {result.rows.map((row, index) => <tr key={index} className="border-t border-line">{row.map((cell, at) => <td key={at} className="max-w-[14rem] truncate px-2 py-1 font-mono">{cell ?? ''}</td>)}</tr>)}
            </tbody>
          </table>
        </div>
      ) : null}
    </div>
  );
}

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

/** 외부 WMS 저장소에서 아직 게시하지 않은 레이어 이름(직접 써도 된다). */
function useRemoteLayers(enabled: boolean, workspace: string | undefined, store: string | undefined): string[] {
  const [choices, setChoices] = useState<string[]>([]);
  useEffect(() => {
    if (!enabled || !workspace || !store) return;
    let alive = true;
    fetch(`/api/tastegeo/catalog/wms-layers?${new URLSearchParams({ workspace, store, list: 'available' })}`, { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : null))
      .then((payload: { list?: { string?: unknown } } | null) => { const names = payload?.list?.string; if (alive) setChoices(Array.isArray(names) ? names.map(String) : typeof names === 'string' ? [names] : []); })
      .catch(() => undefined);
    return () => { alive = false; };
  }, [enabled, workspace, store]);
  return choices;
}

/**
 * 카탈로그 양식 — lib/tastegeo/resource-forms.ts 의 칸을 그린다. 만들기 전용 칸은 고칠 때 잠긴다. 틀린 칸 아래에 까닭을 보인다.
 */
export function ResourceForm({ resource, values, onChange, mode, workspace, store, problems }: {
  resource: ResourceId;
  values: FormValues;
  onChange: (values: FormValues) => void;
  mode: 'create' | 'edit';
  workspace?: string;
  /** 피처 타입의 저장소 — SQL 미리 실행에 쓴다. */
  store?: string;
  problems: Array<{ field: string; message: string }>;
}) {
  const t = useT();
  const fields = RESOURCE_FORMS[resource] ?? [];
  const styles = useStyleChoices(fields.some((one) => one.kind === 'style'), workspace);
  const remoteLayers = useRemoteLayers(fields.some((one) => one.kind === 'remote-layer'), workspace, store);
  const listId = useId();
  const set = (field: FieldSpec, value: string | boolean) => onChange({ ...values, [field.id]: value });

  return (
    <div className="grid gap-3 sm:grid-cols-2">
      {fields.map((field) => {
        const locked = field.createOnly && mode === 'edit';
        if (field.editOnly && mode === 'create') return null;
        if (resource === 'datastores' && field.id === 'exposePrimaryKeys' && !supportsPrimaryKeyVisibility(values.type)) return null;
        if (resource === 'datastores' && field.id === 'writable' && typeof values.writable !== 'boolean') return null;
        if (resource === 'datastores' && ['charset', 'timezone'].includes(field.id) && ((typeof values.writable === 'boolean' && !('charset' in values || 'timezone' in values)) || !supportsFileDecoding(values.type))) return null;
        const problem = problems.find((one) => one.field === field.id);
        const label = <>{t(field.label)}{field.required && !locked && !(field.keptWhenBlank && mode === 'edit') ? <span className="ml-0.5 text-danger" aria-hidden="true">*</span> : null}</>;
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
        const wide = field.kind === 'textarea' || field.kind === 'list' || field.kind === 'sql' || field.kind === 'viewparams' || field.id === 'url' || field.id === 'uri' || field.id === 'regex';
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
                list={field.kind === 'style' || field.kind === 'remote-layer' ? listId : undefined}
                onChange={(event) => set(field, event.target.value)}
                className={`${inputClass} ${field.kind === 'srs' || field.kind === 'style' || field.id === 'name' || field.id === 'nativeName' || field.id === 'regex' || field.id === 'credentialReference' ? 'font-mono' : ''} disabled:opacity-60`}
              />
            )}
            {field.kind === 'style' || field.kind === 'remote-layer' ? <datalist id={listId}>{(field.kind === 'style' ? styles : remoteLayers).map((one) => <option key={one} value={one} />)}</datalist> : null}
            {help}
          </label>
        );
      })}
      {resource === 'feature-types' ? <SqlViewPreview values={values} workspace={workspace} store={store} /> : null}
    </div>
  );
}
