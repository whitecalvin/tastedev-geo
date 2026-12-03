'use client';

import Link from 'next/link';
import { useEffect, useState, type DragEvent } from 'react';
import { FileUp, LoaderCircle, Upload } from 'lucide-react';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import type { ApiErrorBody, NamedResource } from '@/lib/tastegeo/types';
import { catalogHref } from '@/lib/servers/catalog-links';
import { suggestStoreName, uploadApiUrl, uploadKindOf, validName } from '@/lib/tastegeo/data-upload';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

// 데이터 올리기 — Shapefile(zip) · GeoPackage · GeoParquet · GeoTIFF 파일을 끌어 놓거나 골라 올리면, 서버가 데이터 폴더에 저장하고
// 저장소와 레이어를 만든다(GeoServer REST 의 file.shp · file.gpkg · file.geotiff).

const KIND_LABEL = { shapefile: 'Shapefile (zip)', geopackage: 'GeoPackage', geoparquet: 'GeoParquet', geotiff: 'GeoTIFF' } as const;

export function DataUpload() {
  const t = useT();
  const [workspaces, setWorkspaces] = useState<NamedResource[]>([]);
  // 워크스페이스 · 저장소 이름 · 레이어 만들기 선택 · 올린 결과는 탭에 남는다. 고른 파일(File)은 남길 수 없어 다시 고른다.
  const [workspace, setWorkspace] = useTabState('dataUpload.workspace', '');
  const [file, setFile] = useState<File | null>(null);
  const [store, setStore] = useTabState('dataUpload.store', '');
  const [publish, setPublish] = useTabState('dataUpload.publish', true);
  const [busy, setBusy] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [result, setResult] = useTabState<{ store: string; layers: string[] } | null>('dataUpload.result', null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    void fetch('/api/tastegeo/workspaces', { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() as Promise<NamedResource[]> : []))
      .then((list) => { if (alive) { setWorkspaces(list); setWorkspace((current) => (current && list.some((one) => one.name === current) ? current : list[0]?.name || '')); } })
      .catch(() => undefined);
    return () => { alive = false; };
  }, [setWorkspace]);

  const kind = file ? uploadKindOf(file.name) : null;
  const choose = (picked: File | null | undefined) => {
    if (!picked) return;
    setFile(picked); setResult(null); setError(null);
    setStore(suggestStoreName(picked.name));
  };
  const drop = (event: DragEvent<HTMLLabelElement>) => { event.preventDefault(); setDragging(false); choose(event.dataTransfer.files[0]); };

  const problem = !file ? null : !kind ? t('.zip(Shapefile) · .gpkg · .parquet · .tif 파일만 올릴 수 있습니다.') : !validName(store) ? t('저장소 이름은 한글 · 영문 · 숫자 · _ · - · . 만 씁니다.') : null;
  const upload = async () => {
    if (!file || !kind || problem) return;
    setBusy(true); setError(null); setResult(null);
    try {
      const response = await fetch(uploadApiUrl(workspace, store, kind, publish), { method: 'PUT', headers: { 'content-type': file.type || 'application/octet-stream' }, body: file });
      const text = await response.text();
      if (!response.ok) {
        let message = text;
        try { message = (JSON.parse(text) as ApiErrorBody).message || text; } catch { /* 글자 그대로 */ }
        setError(message || `HTTP ${response.status}`);
        return;
      }
      const payload = JSON.parse(text) as { store: string; featureTypes?: string[]; coverages?: string[] };
      setResult({ store: payload.store, layers: payload.featureTypes ?? payload.coverages ?? [] });
    } catch { setError(t('서버에 연결할 수 없습니다.')); } finally { setBusy(false); }
  };

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow={t('카탈로그')} title={t('데이터 올리기')} description={t('Shapefile(zip) · GeoPackage · GeoParquet · GeoTIFF 파일을 올리면 서버 데이터 폴더에 저장하고 저장소와 레이어를 만듭니다. GeoParquet은 GeoPackage로 바꿔 저장합니다.')} />
      <Section title={t('파일')}>
        <div className="flex flex-col gap-4">
          <label
            onDragOver={(event) => { event.preventDefault(); setDragging(true); }}
            onDragLeave={() => setDragging(false)}
            onDrop={drop}
            className={`flex cursor-pointer flex-col items-center gap-2 rounded-md border-2 border-dashed px-4 py-8 text-sm ${dragging ? 'border-accent bg-head' : 'border-line'}`}
          >
            <FileUp size={22} aria-hidden="true" className="text-muted" />
            <span>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} MB${kind ? ` · ${KIND_LABEL[kind]}` : ''}` : t('여기에 파일을 끌어 놓거나 눌러서 고릅니다.')}</span>
            <input type="file" accept=".zip,.gpkg,.parquet,.geoparquet,.tif,.tiff" className="sr-only" aria-label={t('올릴 파일')} onChange={(event) => choose(event.target.files?.[0])} />
          </label>
          <div className="grid gap-3 sm:grid-cols-2">
            <label className={labelClass}>{t('워크스페이스')}
              <select value={workspace} onChange={(event) => setWorkspace(event.target.value)} className={inputClass}>
                {workspaces.map((one) => <option key={one.name} value={one.name}>{one.name}</option>)}
              </select>
            </label>
            <label className={labelClass}>{t('저장소 이름')}
              <input value={store} onChange={(event) => setStore(event.target.value)} className={`${inputClass} font-mono`} />
            </label>
          </div>
          <label className="inline-flex items-center gap-2 text-sm">
            <input type="checkbox" checked={publish} onChange={(event) => setPublish(event.target.checked)} />
            {t('레이어도 바로 만들기')}
          </label>
          {problem ? <p role="alert" className="text-sm text-danger">{problem}</p> : null}
          <div>
            <button type="button" onClick={() => void upload()} disabled={busy || !file || Boolean(problem) || !workspace} className={primaryButtonClass}>
              {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Upload size={14} aria-hidden="true" />}{t('올리기')}
            </button>
          </div>
        </div>
      </Section>
      {error ? <Notice tone="danger" onClose={() => setError(null)}>{error}</Notice> : null}
      {result ? (
        <Notice tone="ok">
          {t('저장소 {0} 을(를) 만들었습니다.', result.store)}{' '}
          {result.layers.map((layer) => <Link key={layer} href={catalogHref('layers', { workspace, name: layer })} className="ml-1 font-mono text-accent">{workspace}:{layer}</Link>)}
        </Notice>
      ) : null}
    </div>
  );
}
