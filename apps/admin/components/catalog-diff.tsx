'use client';

import { useEffect, useMemo, useState } from 'react';
import { ArrowRightLeft, GitCompareArrows, LoaderCircle } from 'lucide-react';
import { Section, EmptyState } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { fetchBundle, openBundleImport } from '@/components/catalog-bundle';
import { CATEGORY_LABEL } from '@/lib/catalog-bundle/labels';
import { diffBundles, entryId, pickBundle, type DiffEntry, type DiffState } from '@/lib/catalog-bundle/diff';
import { bundleSize, type BundleRoot, type CatalogBundle } from '@/lib/catalog-bundle/model';
import { k } from '@/lib/i18n/format';
import { useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

// 설정 차이 · 골라 옮기기 — 두 연결의 같은 범위(서버 전체 · 워크스페이스 하나)를 내보내(읽기만) 맞대고,
// 원본에만 있는 것 · 다른 것을 골라 대상에 가져온다(lib/catalog-bundle/diff.ts → 가져오기 창). GeoServer ↔ TASTEGEO 어느 쪽이든.

const STATE_LABEL: Record<DiffState, string> = { missing: k('원본에만'), changed: k('다름'), same: k('같음'), extra: k('대상에만') };
const STATE_TONE: Record<DiffState, string> = { missing: 'text-[var(--ok)]', changed: 'text-accent', same: 'text-muted', extra: 'text-muted' };
const WORKSPACE = /^[^/\\?#:]{1,160}$/;

type Loaded = { source: CatalogBundle; target: CatalogBundle; diff: DiffEntry[]; sourceId: string; targetId: string };

export function CatalogDiff() {
  const t = useT();
  const servers = useServers();
  const current = activeServer(servers);
  // 고른 원본 · 대상 · 범위 · 보기 선택은 탭에 남는다. 비교 결과(두 설정 묶음)는 클 수 있어 남기지 않는다.
  const [sourceId, setSourceId] = useTabState('catalogDiff.source', current?.id ?? servers.servers[0]?.id ?? '');
  const [targetId, setTargetId] = useTabState('catalogDiff.target', servers.servers.find((one) => one.id !== (current?.id ?? servers.servers[0]?.id))?.id ?? '');
  const [workspace, setWorkspace] = useTabState('catalogDiff.workspace', '');
  const [workspaces, setWorkspaces] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [all, setAll] = useTabState('catalogDiff.all', false);
  const [selected, setSelected] = useState<Set<string>>(new Set());

  // 범위 고르기 도움 — 원본 연결의 레이어 이름에서 워크스페이스를 뽑는다(읽기만).
  useEffect(() => {
    if (!sourceId) return;
    let alive = true;
    fetch(`/api/compare/layers?server=${encodeURIComponent(sourceId)}`, { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : { layers: [] }))
      .then((body: { layers?: string[] }) => { if (alive) setWorkspaces([...new Set((body.layers ?? []).map((one) => one.split(':')[0]).filter(Boolean))].sort()); })
      .catch(() => { if (alive) setWorkspaces([]); });
    return () => { alive = false; };
  }, [sourceId]);

  const run = async () => {
    setError(null);
    if (!sourceId || !targetId) { setError(k('두 연결을 고르세요.')); return; }
    if (sourceId === targetId) { setError(k('서로 다른 연결을 고르세요.')); return; }
    const scope = workspace.trim();
    if (scope && !WORKSPACE.test(scope)) { setError(k('워크스페이스 이름이 올바르지 않습니다.')); return; }
    const root: BundleRoot = scope ? { kind: 'workspace', workspace: scope } : { kind: 'server' };
    setBusy(true); setLoaded(null); setSelected(new Set());
    try {
      const [source, target] = await Promise.all([fetchBundle(sourceId, root), fetchBundle(targetId, root)]);
      setLoaded({ source, target, diff: diffBundles(source, target), sourceId, targetId });
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : k('비교하지 못했습니다.'));
    } finally { setBusy(false); }
  };

  const rows = useMemo(() => (loaded?.diff ?? []).filter((one) => all || one.state === 'missing' || one.state === 'changed'), [loaded, all]);
  const selectable = rows.filter((one) => one.state === 'missing' || one.state === 'changed');
  const counts = { missing: 0, changed: 0, same: 0, extra: 0 };
  for (const one of loaded?.diff ?? []) counts[one.state] += 1;
  const name = (id: string) => servers.servers.find((one) => one.id === id)?.name ?? id;
  const toggle = (id: string) => setSelected((before) => { const next = new Set(before); if (next.has(id)) next.delete(id); else next.add(id); return next; });
  const allChosen = selectable.length > 0 && selectable.every((one) => selected.has(entryId(one)));

  const move = () => {
    if (!loaded || !selected.size) return;
    const bundle = pickBundle(loaded.source, loaded.diff, selected);
    openBundleImport({
      serverId: loaded.targetId,
      source: { bundle, label: t('{0} 에서 고른 {1}개', name(loaded.sourceId), selected.size) },
      workspace: null,
      onDone: () => { void run(); },
    });
  };

  return (
    <Section
      id="catalog-diff"
      title={t('설정 차이 · 골라 옮기기')}
      description={t('두 연결의 설정을 같은 범위에서 읽어(쓰지 않고) 맞댑니다. 원본에만 있는 것 · 다른 것을 골라 대상에 가져오면, 대상에 없는 딸린 것(저장소 · 리소스 · 스타일)도 함께 갑니다.')}
    >
      <div className="flex flex-col gap-4">
        <div className="grid items-end gap-3 md:grid-cols-[1fr_auto_1fr_1fr_auto]">
          <label className={labelClass}>{t('원본')}<select value={sourceId} onChange={(event) => setSourceId(event.target.value)} className={inputClass}>
              {servers.servers.map((one) => <option key={one.id} value={one.id}>{one.name}</option>)}
            </select>
          </label>
          <button type="button" onClick={() => { setSourceId(targetId); setTargetId(sourceId); }} title={t('원본 · 대상 바꾸기')} aria-label={t('원본 · 대상 바꾸기')} className={`${buttonClass} !px-2.5`}><ArrowRightLeft size={14} aria-hidden="true" /></button>
          <label className={labelClass}>{t('대상')}<select value={targetId} onChange={(event) => setTargetId(event.target.value)} className={inputClass}>
              <option value="">{t('고르세요')}</option>
              {servers.servers.map((one) => <option key={one.id} value={one.id}>{one.name}</option>)}
            </select>
          </label>
          <label className={labelClass}>{t('범위(워크스페이스, 비우면 서버 전체)')}<input value={workspace} onChange={(event) => setWorkspace(event.target.value)} onKeyDown={(event) => { if (event.key === 'Enter') void run(); }} list="catalog-diff-workspaces" placeholder={t('서버 전체')} className={`${inputClass} font-mono`} />
            <datalist id="catalog-diff-workspaces">{workspaces.map((one) => <option key={one} value={one} />)}</datalist>
          </label>
          <button type="button" onClick={() => void run()} disabled={busy} className={primaryButtonClass}>
            {busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <GitCompareArrows size={14} aria-hidden="true" />}{t('차이 보기')}</button>
        </div>

        {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}

        {loaded ? (
          <>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
              <span className="text-[var(--ink-soft)]">{t('원본에만 {0} · 다름 {1} · 같음 {2} · 대상에만 {3}', counts.missing, counts.changed, counts.same, counts.extra)}</span>
              <span className="text-xs text-muted">{t('원본 설정 {0}개 · 대상 설정 {1}개', bundleSize(loaded.source), bundleSize(loaded.target))}</span>
              <label className="flex items-center gap-1.5 text-[13px]"><input type="checkbox" checked={all} onChange={(event) => setAll(event.target.checked)} />{t('같은 것 · 대상에만 있는 것도 보기')}</label>
              <button type="button" onClick={move} disabled={!selected.size} className={`${primaryButtonClass} ml-auto`}>{t('고른 {0}개 옮기기…', selected.size)}</button>
            </div>
            {[...loaded.source.warnings, ...loaded.target.warnings].length ? (
              <p className="text-xs text-muted">{t('읽지 못한 것 {0}개는 견주지 않았습니다.', loaded.source.warnings.length + loaded.target.warnings.length)}</p>
            ) : null}
            {rows.length ? (
              <TableWrap label={t('설정 차이')}>
                <thead>
                  <tr>
                    <Th className="w-8"><input type="checkbox" aria-label={t('모두 고르기')} checked={allChosen} disabled={!selectable.length} onChange={() => setSelected(allChosen ? new Set() : new Set(selectable.map(entryId)))} /></Th>
                    <Th>{t('상태')}</Th><Th>{t('종류')}</Th><Th>{t('이름')}</Th><Th>{t('다른 칸')}</Th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((one) => {
                    const id = entryId(one);
                    const canPick = one.state === 'missing' || one.state === 'changed';
                    return (
                      <tr key={id} className={selected.has(id) ? 'bg-[var(--bg-chosen)]' : ''}>
                        <Td label={t('고르기')}>{canPick ? <input type="checkbox" aria-label={t('{0} 고르기', one.key)} checked={selected.has(id)} onChange={() => toggle(id)} /> : null}</Td>
                        <Td label={t('상태')} className={`whitespace-nowrap font-semibold ${STATE_TONE[one.state]}`}>{t(STATE_LABEL[one.state])}</Td>
                        <Td label={t('종류')} className="whitespace-nowrap">{t(CATEGORY_LABEL[one.category])}</Td>
                        <Td label={t('이름')} className="break-all font-mono">{one.key}</Td>
                        <Td label={t('다른 칸')} className="font-mono text-xs text-muted">{one.fields.join(', ')}</Td>
                      </tr>
                    );
                  })}
                </tbody>
              </TableWrap>
            ) : <EmptyState>{t('옮길 차이가 없습니다.')}</EmptyState>}
          </>
        ) : !busy ? <EmptyState>{t('원본 · 대상 연결과 범위를 고르고 「차이 보기」를 누르세요.')}</EmptyState> : null}
      </div>
    </Section>
  );
}
