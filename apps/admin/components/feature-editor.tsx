'use client';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { LoaderCircle, MousePointer2, PenLine, RotateCcw, Save, Trash2, Undo2, X } from 'lucide-react';
import type OlMap from 'ol/Map';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import { RecoveryMaintenance } from '@/components/recovery-maintenance';
import { BlockedDraftComparison } from '@/components/blocked-draft-comparison';
import { FeatureOperations } from '@/components/feature-operations';
import { Notice } from '@/components/ui/notice';
import { buttonClass, dangerButtonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { useT } from '@/lib/i18n/client';
import { discardEditFields, useTabState } from '@/lib/tab-state';
import { useEditSession } from '@/components/edit-session';
import { roleAtLeast } from '@/lib/auth/roles';
import { useServers } from '@/components/servers/server-store';
import {
  EDIT_FEATURE_LIMIT, EDIT_SRS, EMPTY_EDIT_STATE, applyChanges, fieldProblem, fieldValue, newFeatureId, parseEditFeatures,
  revertChange, undoChange, withChange, transactionResultProblem, type Change, type EditFeature, type EditState, type FeatureSchema, type Geometry, type GeometryKind,
} from '@/lib/tastegeo/feature-edit';
import { k } from '@/lib/i18n/format';

/**
 * 피처 편집(WFS-T) — 레이어 상세 지도에서 피처를 골라 속성을 고치고, 도형을 그리거나 옮기거나 지운다.
 * 변경은 대기 목록에 모였다가(되돌리기 · 하나씩 버리기) 「저장」 때 Transaction 하나로 서버에 간다. 저장 직전에 고친 피처를
 * 서버 API가 잠금 아래 원본을 다시 읽어 다른 사람이 먼저 바꿨으면 알린다. 대기 목록은 탭에 남는다(다른 탭에 갔다 와도 그대로).
 */

type Tool = 'select' | 'draw';
type SaveIntent = { generation: string; key: string; changes: Change[]; overwrite: boolean };
type SaveResult = { inserted: number; updated: number; deleted: number };

async function readError(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.replace(/\s+/g, ' ').trim().slice(0, 300) || `HTTP ${response.status}`; }
}

/** 그리기 도구의 도형 — 다중 도형 칸은 하나씩 그려 저장할 때 감싼다. */
function drawType(kind: GeometryKind, chosen: 'Point' | 'LineString' | 'Polygon'): 'Point' | 'LineString' | 'Polygon' {
  if (kind === 'Point' || kind === 'MultiPoint') return 'Point';
  if (kind === 'LineString' || kind === 'MultiLineString') return 'LineString';
  if (kind === 'Polygon' || kind === 'MultiPolygon') return 'Polygon';
  return chosen;
}

/** 서버에서 읽은 그대로의 피처(충돌 확인의 기준) — 읽은 목록에 없으면 앞선 변경이 기억한 것. */
function originalOf(id: string, loaded: EditFeature[], state: EditState): EditFeature {
  const change = state.changes.find((one) => one.id === id);
  if (change && change.kind !== 'insert') return change.original;
  return loaded.find((one) => one.id === id) ?? { id, geometry: null, properties: {} };
}

function textOf(value: unknown): string {
  if (value === null || value === undefined) return '';
  return typeof value === 'object' ? JSON.stringify(value) : String(value);
}

export function FeatureEditor({ map, layer, onSaved }: { map: OlMap; layer: string; onSaved: () => void }) {
  const t = useT();
  const { owner, role, check, expired } = useEditSession();
  const { activeId: serverId } = useServers();
  const [schema, setSchema] = useState<FeatureSchema | null>(null);
  const [schemaError, setSchemaError] = useState('');
  const [loaded, setLoaded] = useState<EditFeature[]>([]);
  const [loading, setLoading] = useState(false);
  const [capped, setCapped] = useState(false);
  const [edit, setEdit] = useTabState<EditState>('layerDetail.edit', EMPTY_EDIT_STATE, owner);
  const [pendingSave, setPendingSave] = useTabState<SaveIntent | null>('layerDetail.editSave', null, owner, true);
  const [archivedSaves, setArchivedSaves] = useTabState<SaveIntent[]>('layerDetail.editSaveArchive', [], owner, true);
  const [selected, setSelected] = useTabState<string | null>('layerDetail.editSelected', null, owner);
  const [tool, setTool] = useTabState<Tool>('layerDetail.editTool', 'select', owner);
  const [freeKind, setFreeKind] = useTabState<'Point' | 'LineString' | 'Polygon'>('layerDetail.editKind', 'Polygon', owner);
  const [busy, setBusy] = useState(false);
  const frozen = busy || pendingSave !== null;
  const frozenRef = useRef(false);
  useEffect(() => { frozenRef.current = frozen; }, [frozen]);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [conflicts, setConflicts] = useState<string[]>([]);
  useEffect(() => {
    const failed = (event: Event) => {
      if (String((event as CustomEvent).detail).includes(owner)) setError(t('초안을 브라우저에 보관하지 못했습니다. 이 화면을 떠나면 변경이 사라질 수 있습니다.'));
    };
    window.addEventListener('tastegeo-draft-storage-failed', failed);
    return () => window.removeEventListener('tastegeo-draft-storage-failed', failed);
  }, [owner, t]);

  const shown = useMemo(() => applyChanges(loaded, edit.changes), [loaded, edit.changes]);
  const selectedFeature = shown.find((one) => one.id === selected) ?? null;
  const editRef = useRef(edit);
  useEffect(() => { editRef.current = edit; }, [edit]);
  const loadedRef = useRef(loaded);
  useEffect(() => { loadedRef.current = loaded; }, [loaded]);

  // 스키마(속성 칸 · 도형 칸).
  useEffect(() => {
    let alive = true;
    fetch(`/api/tastegeo/features/schema?${new URLSearchParams({ layer })}`, { cache: 'no-store' })
      .then(async (response) => {
        if (response.status === 401) { expired(); return; }
        if (!response.ok) throw new Error(await readError(response));
        if (alive) setSchema(await response.json() as FeatureSchema);
      })
      .catch((caught: unknown) => { if (alive) setSchemaError(caught instanceof Error ? caught.message : t('스키마를 읽지 못했습니다.')); });
    return () => { alive = false; };
  }, [layer, t, expired]);

  // 지도 범위의 피처(지도 좌표계로) — 지도를 옮길 때마다 다시 읽는다.
  const loadFeatures = useCallback(async () => {
    if (!schema) return;
    const extent = map.getView().calculateExtent(map.getSize());
    if (!extent.every(Number.isFinite)) return;
    setLoading(true);
    try {
      const query = new URLSearchParams({ layer, count: String(EDIT_FEATURE_LIMIT), srsName: EDIT_SRS, bbox: extent.map((one) => one.toFixed(3)).join(',') });
      const response = await fetch(`/api/tastegeo/features?${query}`, { cache: 'no-store' });
      if (response.status === 401) { expired(); return; }
      if (!response.ok) throw new Error(await readError(response));
      const features = parseEditFeatures(await response.text(), schema);
      setLoaded(features);
      setCapped(features.length >= EDIT_FEATURE_LIMIT);
    } catch (caught) { setError(caught instanceof Error ? caught.message : t('피처를 읽지 못했습니다.')); }
    finally { setLoading(false); }
  }, [map, layer, schema, t, expired]);
  useEffect(() => {
    queueMicrotask(() => { void loadFeatures(); });
    const key = map.on('moveend', () => { void loadFeatures(); });
    return () => { map.un('moveend', key.listener); };
  }, [map, loadFeatures]);

  // 지도 위 편집 층과 도구(고르기 · 옮기기 · 그리기).
  const olRef = useRef<{
    source: import('ol/source/Vector').default; format: import('ol/format/GeoJSON').default; modified: import('ol/Collection').default<import('ol/Feature').default>;
    modules: { Draw: typeof import('ol/interaction/Draw').default };
  } | null>(null);
  const [olReady, setOlReady] = useState(false);
  const selectedRef = useRef(selected);
  useEffect(() => { selectedRef.current = selected; }, [selected]);
  const toolRef = useRef(tool);
  useEffect(() => { toolRef.current = tool; }, [tool]);

  useEffect(() => {
    let disposed = false;
    let cleanup = () => {};
    Promise.all([
      import('ol/layer/Vector'), import('ol/source/Vector'), import('ol/format/GeoJSON'), import('ol/interaction/Modify'), import('ol/interaction/Draw'), import('ol/Collection'), import('ol/style'),
    ]).then(([VectorLayerModule, VectorSourceModule, GeoJSONModule, ModifyModule, DrawModule, CollectionModule, styleModule]) => {
      if (disposed) return;
      const { Style, Stroke, Fill, Circle } = styleModule;
      const style = (color: string, width: number) => new Style({ stroke: new Stroke({ color, width }), fill: new Fill({ color: `${color}33` }), image: new Circle({ radius: width + 3, fill: new Fill({ color }), stroke: new Stroke({ color: '#ffffff', width: 1.5 }) }) });
      const styles = { plain: style('#0ea5e9', 2), insert: style('#16a34a', 2.5), update: style('#2563eb', 2.5), selected: style('#f59e0b', 3.5) };
      const source = new VectorSourceModule.default();
      const layerObject = new VectorLayerModule.default({
        source,
        zIndex: 10,
        style: (feature) => {
          const id = String(feature.getId());
          if (id === selectedRef.current) return styles.selected;
          const change = editRef.current.changes.find((one) => one.id === id);
          return change?.kind === 'insert' ? styles.insert : change?.kind === 'update' ? styles.update : styles.plain;
        },
      });
      const modified = new CollectionModule.default<import('ol/Feature').default>();
      const modify = new ModifyModule.default({ features: modified });
      const format = new GeoJSONModule.default();
      modify.on('modifyend', (event) => {
        if (frozenRef.current) return;
        const feature = event.features.item(0);
        const geometry = feature?.getGeometry();
        if (!feature || !geometry) return;
        const id = String(feature.getId());
        const value = format.writeGeometryObject(geometry) as unknown as Geometry;
        setEdit((current) => withChange(current, { kind: 'update', id, geometry: value, original: originalOf(id, loadedRef.current, current) }));
      });
      map.addLayer(layerObject);
      map.addInteraction(modify);
      const click = map.on('singleclick', (event) => {
        if (toolRef.current === 'draw') return;
        let found: string | null = null;
        map.forEachFeatureAtPixel(event.pixel, (feature) => { found = String(feature.getId()); return true; }, { layerFilter: (candidate) => candidate === layerObject, hitTolerance: 4 });
        setSelected(found);
      });
      olRef.current = { source, format, modified, modules: { Draw: DrawModule.default } };
      setOlReady(true);
      cleanup = () => { map.un('singleclick', click.listener); map.removeInteraction(modify); map.removeLayer(layerObject); };
    });
    return () => { disposed = true; cleanup(); olRef.current = null; };
  }, [map, setEdit, setSelected]);

  // 보일 피처를 편집 층에 다시 그리고, 고른 피처를 옮기기 도구에 건다.
  useEffect(() => {
    const ol = olRef.current;
    if (!olReady || !ol) return;
    ol.source.clear();
    ol.modified.clear();
    const features = ol.format.readFeatures({ type: 'FeatureCollection', features: shown.filter((one) => one.geometry).map((one) => ({ type: 'Feature', id: one.id, geometry: one.geometry, properties: {} })) });
    ol.source.addFeatures(features);
    const chosen = features.find((one) => String(one.getId()) === selected);
    if (chosen && tool === 'select' && !frozen) ol.modified.push(chosen);
  }, [olReady, shown, selected, tool, frozen]);

  // 그리기 도구 — 다 그리면 새 피처로 대기 목록에 넣고 고른다.
  useEffect(() => {
    const ol = olRef.current;
    if (frozen || !olReady || !ol || tool !== 'draw' || !schema?.geometry) return;
    const draw = new ol.modules.Draw({ type: drawType(schema.geometry.kind, freeKind) });
    draw.on('drawend', (event) => {
      const geometry = event.feature.getGeometry();
      if (!geometry) return;
      const value = ol.format.writeGeometryObject(geometry) as unknown as Geometry;
      const fresh = newFeatureId(editRef.current);
      setEdit(withChange(fresh.state, { kind: 'insert', id: fresh.id, geometry: value, properties: {} }));
      setSelected(fresh.id);
      setTool('select');
    });
    map.addInteraction(draw);
    return () => { map.removeInteraction(draw); };
  }, [olReady, tool, schema, freeKind, map, setEdit, setSelected, setTool, frozen]);

  const applyAttributes = (draft: Record<string, string>, original: EditFeature) => {
    if (frozen || !schema || !selectedFeature) return false;
    const properties: Record<string, unknown> = {};
    for (const field of schema.fields) {
      if (field.immutable && !edit.changes.some((change) => change.id === selectedFeature.id && change.kind === 'insert')) {
        if ((draft[field.name] ?? '') !== textOf(original.properties[field.name] ?? null)) {
          setError(t('기본키 속성은 변경할 수 없습니다.'));
          return false;
        }
        continue;
      }
      const value = fieldValue(field, draft[field.name] ?? '');
      const problem = fieldProblem(field, value);
      if (problem) { setError(t(problem)); return false; }
      if (textOf(value) !== textOf(original.properties[field.name] ?? null)) properties[field.name] = value;
    }
    setError('');
    if (!Object.keys(properties).length) return true;
    setEdit((current) => withChange(current, { kind: 'update', id: selectedFeature.id, properties, original: current.changes.some((one) => one.id === selectedFeature.id) ? originalOf(selectedFeature.id, loaded, current) : original }));
    return true;
  };
  const removeSelected = () => {
    if (frozen || !selectedFeature) return;
    setEdit((current) => withChange(current, { kind: 'delete', id: selectedFeature.id, original: originalOf(selectedFeature.id, loaded, current) }));
    setSelected(null);
  };

  const applySaveResult = async (result: SaveResult) => {
    setNotice(t('저장했습니다 — 추가 {0}, 수정 {1}, 삭제 {2}', result.inserted, result.updated, result.deleted));
    setEdit((current) => ({ ...EMPTY_EDIT_STATE, nextId: current.nextId }));
    setPendingSave(null); setSelected(null); onSaved(); await loadFeatures();
  };
  const inspectSave = async () => {
    if (!pendingSave || busy) return;
    setBusy(true); setError(''); setNotice('');
    try {
      if (!await check()) return;
      const response = await fetch('/api/tastegeo/features/operations?' + new URLSearchParams({ key: pendingSave.key, layer, generation: pendingSave.generation }), { headers: { 'x-tastegeo-draft-owner': owner, 'x-tastegeo-server-id': serverId ?? '' }, cache: 'no-store' });
      if (response.status === 401) { expired(); return; }
      const body = await response.json();
      if (!response.ok) throw new Error(t('저장 결과를 확인하지 못했습니다. 복구 키를 보존했습니다.'));
      if (body.key === pendingSave.key && body.state === 'completed' && body.result
        && ['inserted', 'updated', 'deleted'].every(key => Number.isSafeInteger(body.result[key]) && body.result[key] >= 0)
        && !transactionResultProblem(pendingSave.changes, body.result)) { await applySaveResult(body.result); return; }
      setNotice(t(body.state === 'blocked' ? k('복구 세대 또는 데이터가 바뀌었습니다. 현재 데이터를 비교하세요.') : k('완료 결과가 없습니다. 쓰기를 실행하지 않았습니다. 필요하면 같은 요청으로 명시적으로 재시도하세요.')));
    } catch (caught) { setError(caught instanceof Error ? caught.message : t('저장 결과를 확인하지 못했습니다.')); }
    finally { setBusy(false); }
  };
  const save = async (force: boolean) => {
    if (!edit.changes.length && !pendingSave) return;
    frozenRef.current = true;
    setBusy(true); setError(''); setNotice('');
    try {
      if (!await check()) { setError(t('로그인 상태를 확인하지 못했습니다. 다시 시도하세요.')); return; }
      setConflicts([]);
      let intent = pendingSave;
      if (!intent) {
        const prepared = await fetch('/api/tastegeo/features/operations?'+new URLSearchParams({prepare:'true',layer}),{headers:{'x-tastegeo-draft-owner':owner},cache:'no-store'});
        if (!prepared.ok) throw new Error(await readError(prepared));
        const {generation} = await prepared.json();
        if(typeof generation!=='string') throw new Error(t('복구 세대를 확인하지 못했습니다.'));
        intent={generation,key:crypto.randomUUID(),changes:structuredClone(edit.changes),overwrite:force};
      }
      if (!pendingSave) setPendingSave(intent); // Strict sessionStorage commit precedes dispatch.
      const response = await fetch('/api/tastegeo/features/transaction', { method: 'POST', headers: { 'content-type': 'application/json', 'x-tastegeo-draft-owner': owner }, body: JSON.stringify({ layer, changes: intent.changes, overwrite: intent.overwrite, operationKey: intent.key, generation: intent.generation }) });
      if (response.status === 401) { expired(); return; }
      if (!response.ok) {
        const failure = await response.json().catch(() => null) as ApiErrorBody | null;
        if (failure?.code === 'ACCOUNT_CHANGED') { await check(); return; }
        if (failure?.code === 'FEATURE_CONFLICT' && Array.isArray(failure.details)) {
          setPendingSave(null);
          setConflicts(failure.details.filter((id): id is string => typeof id === 'string'));
          return;
        }
        const message = failure?.message || `HTTP ${response.status}`;
        setError(/OperationNotSupported/i.test(message) ? t('이 레이어는 서버에서 편집(WFS-T)을 받지 않습니다.') : message);
        return;
      }
      const result = await response.json() as SaveResult;
      await applySaveResult(result);
    } catch (caught) { setError(caught instanceof Error ? caught.message : t('저장하지 못했습니다.')); }
    finally { setBusy(false); }
  };
  const dropConflicts = () => {
    discardEditFields(owner, conflicts);
    setEdit((current) => conflicts.reduce((state, id) => revertChange(state, id), current));
    setConflicts([]);
    void loadFeatures();
  };

  const kindLabel = { insert: t('추가'), update: t('수정'), delete: t('삭제') } as const;
  const geometryKind = schema?.geometry?.kind;

  return (
    <div className="mt-3 flex flex-col gap-3 border-t border-line pt-3">
      <FeatureOperations key={owner+':'+serverId+':'+layer} owner={owner} layer={layer} serverId={serverId} onRestore={!frozen && !edit.changes.length && roleAtLeast(role,'editor')?async intent=>{
        if(!await check() || frozenRef.current || pendingSave || editRef.current.changes.length || intent.layer!==layer) throw new Error(t('저장 복구 기록을 확인하지 못했습니다.'));
        // Restore the original key and baseline; the regular save path performs execution.
        frozenRef.current=true;
        try {setPendingSave({key:intent.key,generation:intent.generation,changes:structuredClone(intent.changes),overwrite:intent.overwrite});}
        catch(error) {frozenRef.current=false;throw error;}
        setEdit(current=>({...current,changes:structuredClone(intent.changes)}));
        setNotice(t('완료 결과가 없습니다. 쓰기를 실행하지 않았습니다. 필요하면 같은 요청으로 명시적으로 재시도하세요.'));
      }:undefined} />
      <RecoveryMaintenance key={'recovery:'+owner} owner={owner} layer={layer}/>
      {pendingSave?<BlockedDraftComparison key={pendingSave.key} owner={owner} layer={layer} generation={pendingSave.generation} operationKey={pendingSave.key} changes={pendingSave.changes} disabled={busy} onAdopt={(changes,generation)=>{
        if(archivedSaves.length>=100) throw new Error(t('보존된 요청이 많습니다. 운영자에게 문의하세요.'));
        setArchivedSaves([...archivedSaves,structuredClone(pendingSave)]);
        setPendingSave({generation,key:crypto.randomUUID(),changes:structuredClone(changes),overwrite:false});
        setEdit(current=>({...current,changes:structuredClone(changes)}));
        setNotice(t('이전 요청을 보존하고 새 요청을 준비했습니다. 저장 결과 확인을 눌러 전송하세요.'));
      }}/>:null}
      {schemaError ? <Notice tone="danger" title={t('편집할 수 없습니다')}>{t(schemaError)}</Notice> : null}
      {error ? <Notice tone="danger" onClose={() => setError('')}>{t(error)}</Notice> : null}
      {pendingSave ? <Notice tone="warning">{t('저장 결과가 확정되지 않았습니다. 같은 계정과 연결에서 저장 결과 확인을 눌러 완료 여부를 확인하세요. 결과 확인 전에는 편집·되돌리기·버리기를 잠시 보류합니다.')}</Notice> : null}
      {notice ? <Notice tone="ok" onClose={() => setNotice('')}>{notice}</Notice> : null}
      {conflicts.length ? (
        <Notice tone="warning" title={t('다른 사용자가 먼저 바꾼 피처가 있습니다')}>
          <p>{t('읽은 뒤 서버에서 바뀌거나 지워진 피처: {0}', conflicts.join(', '))}</p>
          <div className="mt-2 flex flex-wrap gap-2">
            <button type="button" onClick={() => void save(true)} disabled={busy} className={`${dangerButtonClass} !h-9`}>{t('덮어쓰고 저장')}</button>
            <button type="button" onClick={dropConflicts} disabled={busy} className={`${buttonClass} !h-9`}>{t('그 피처의 변경 버리기')}</button>
          </div>
        </Notice>
      ) : null}

      <div className="flex flex-wrap items-center gap-2">
        <button type="button" disabled={frozen} onClick={() => setTool('select')} aria-pressed={tool === 'select'} className={`${buttonClass} !h-9 ${tool === 'select' ? '!border-accent text-accent' : ''}`}><MousePointer2 size={14} aria-hidden="true" />{t('고르기 · 옮기기')}</button>
        <button type="button" disabled={frozen || !schema?.geometry} onClick={() => setTool('draw')} aria-pressed={tool === 'draw'} className={`${buttonClass} !h-9 ${tool === 'draw' ? '!border-accent text-accent' : ''}`}><PenLine size={14} aria-hidden="true" />{t('새 피처 그리기')}</button>
        {geometryKind === 'Geometry' ? (
          <select value={freeKind} onChange={(event) => setFreeKind(event.target.value as typeof freeKind)} className={`${inputClass} !h-9`} aria-label={t('그릴 도형')}>
            <option value="Point">{t('점')}</option><option value="LineString">{t('선')}</option><option value="Polygon">{t('면')}</option>
          </select>
        ) : null}
        <button type="button" onClick={() => setEdit(undoChange)} disabled={!edit.undo.length} className={`${buttonClass} !h-9`}><Undo2 size={14} aria-hidden="true" />{t('되돌리기')}</button>
        {loading ? <span className="flex items-center gap-1 text-xs text-muted"><LoaderCircle size={12} className="animate-spin" aria-hidden="true" />{t('피처 읽는 중…')}</span> : <span className="text-xs text-muted">{t('지도 범위의 피처 {0}개', loaded.length)}</span>}
      </div>
      {capped ? <p className="text-xs text-warning">{t('범위 안 피처가 많아 처음 {0}개만 읽었습니다. 지도를 확대하세요.', EDIT_FEATURE_LIMIT)}</p> : null}
      <p className="text-xs text-muted">{tool === 'draw' ? t('지도에 도형을 그리세요. 선 · 면은 두 번 눌러 끝냅니다.') : t('피처를 눌러 고르고, 꼭짓점을 끌어 도형을 고칩니다. 속성은 아래에서 고칩니다.')}</p>

      <div className="grid gap-4 lg:grid-cols-2">
        <div className="flex flex-col gap-2">
          <h3 className="text-[13px] font-semibold">{selectedFeature ? t('피처 {0}', selectedFeature.id) : t('고른 피처 없음')}</h3>
          {selectedFeature && schema ? (
            <fieldset disabled={frozen}><AttributeForm key={`${selectedFeature.id}|${JSON.stringify(selectedFeature.properties)}`} schema={schema} feature={selectedFeature} inserting={edit.changes.some((change) => change.id === selectedFeature.id && change.kind === 'insert')} onApply={applyAttributes} onDelete={removeSelected} /></fieldset>
          ) : <p className="text-xs text-muted">{t('지도에서 피처를 누르세요.')}</p>}
        </div>

        <div className="flex flex-col gap-2">
          <h3 className="text-[13px] font-semibold">{t('저장 대기 {0}건', edit.changes.length)}</h3>
          {edit.changes.length ? (
            <ul className="max-h-48 overflow-auto rounded border border-line text-xs" aria-label={t('저장 대기 목록')}>
              {edit.changes.map((change) => (
                <li key={change.id} className="flex items-center gap-2 border-b border-line px-2 py-1.5 last:border-b-0">
                  <span className={`rounded px-1.5 py-0.5 font-semibold ${change.kind === 'insert' ? 'bg-ok-soft text-ok' : change.kind === 'delete' ? 'bg-danger-soft text-danger' : 'bg-head text-accent'}`}>{kindLabel[change.kind]}</span>
                  <button type="button" onClick={() => setSelected(change.kind === 'delete' ? null : change.id)} className="min-w-0 flex-1 truncate text-left font-mono">{change.id}</button>
                  <button type="button" disabled={frozen} onClick={() => { discardEditFields(owner, [change.id]); setEdit((current) => revertChange(current, change.id)); }} className="text-muted hover:text-ink" title={t('이 변경 버리기')} aria-label={t('{0} 변경 버리기', change.id)}><X size={13} aria-hidden="true" /></button>
                </li>
              ))}
            </ul>
          ) : <p className="text-xs text-muted">{t('아직 바꾼 것이 없습니다.')}</p>}
          <div className="flex flex-wrap gap-2">
            {pendingSave ? <button type="button" className={`${buttonClass} !h-9`} disabled={busy} onClick={() => void save(false)}>{t(pendingSave.overwrite?k('덮어쓰고 저장'):k('같은 요청으로 재시도'))}</button> : null}
            <button type="button" onClick={() => void (pendingSave ? inspectSave() : save(false))} disabled={busy || (!edit.changes.length && !pendingSave)} className={`${primaryButtonClass} !h-9`}>{busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Save size={14} aria-hidden="true" />}{t(pendingSave ? k('저장 결과 확인') : k('저장'))}</button>
            <button type="button" onClick={() => { discardEditFields(owner); setEdit((current) => ({ ...EMPTY_EDIT_STATE, nextId: current.nextId })); setSelected(null); setConflicts([]); }} disabled={frozen || !edit.changes.length} className={`${buttonClass} !h-9`}><RotateCcw size={14} aria-hidden="true" />{t('모두 버리기')}</button>
          </div>
        </div>
      </div>
    </div>
  );
}

/** 고른 피처의 속성 칸 — 피처나 그 값이 바뀌면 새로 그린다(key). */
function AttributeForm({ schema, feature, inserting, onApply, onDelete }: { schema: FeatureSchema; feature: EditFeature; inserting: boolean; onApply: (draft: Record<string, string>, original: EditFeature) => boolean; onDelete: () => void }) {
  const t = useT();
  const { owner } = useEditSession();
  const [kept, setKept] = useTabState<{ original: EditFeature; fields: Record<string, string> } | null>(`layerDetail.attributes.${feature.id}`, null, owner);
  const draft = kept?.fields ?? Object.fromEntries(schema.fields.map((field) => [field.name, textOf(feature.properties[field.name])]));
  const setDraft = (next: (current: Record<string, string>) => Record<string, string>) => setKept((current) => ({ original: current?.original ?? feature, fields: next(current?.fields ?? draft) }));
  return (
    <>
      <div className="grid gap-2 sm:grid-cols-2">
        {schema.fields.map((field) => (
          <label key={field.name} className={labelClass}>
            <span className="flex items-center gap-1 font-mono text-xs">{field.name}<span className="font-sans font-normal text-muted">{field.type}{field.required ? ' *' : ''}</span></span>
            {field.type === 'boolean' ? (
              <select disabled={field.generated || (field.immutable && !inserting)} value={draft[field.name] ?? ''} onChange={(event) => setDraft((current) => ({ ...current, [field.name]: event.target.value }))} className={`${inputClass} !h-9`}>
                <option value="">{t('(빈 값)')}</option><option value="true">true</option><option value="false">false</option>
              </select>
            ) : (
              <input disabled={field.generated || (field.immutable && !inserting)} value={draft[field.name] ?? ''} onChange={(event) => setDraft((current) => ({ ...current, [field.name]: event.target.value }))} inputMode={field.type === 'integer' || field.type === 'number' || field.type === 'decimal' ? 'decimal' : undefined} placeholder={field.generated ? t('자동 생성') : field.type === 'date' ? 'YYYY-MM-DD' : field.type === 'dateTime' ? 'YYYY-MM-DDTHH:MM:SS' : undefined} className={`${inputClass} !h-9`} />
            )}
          </label>
        ))}
      </div>
      <div className="flex flex-wrap gap-2">
        <button type="button" onClick={() => { if (onApply(draft, kept?.original ?? feature)) setKept(null); }} className={`${buttonClass} !h-9`}>{t('속성 적용')}</button>
        <button type="button" onClick={() => setKept(null)} disabled={!kept} className={`${buttonClass} !h-9`}>{t('입력 버리기')}</button>
        <button type="button" onClick={() => { setKept(null); onDelete(); }} className={`${dangerButtonClass} !h-9`}><Trash2 size={14} aria-hidden="true" />{t('피처 삭제')}</button>
      </div>
    </>
  );
}
