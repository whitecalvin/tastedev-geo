'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import { Download, Eraser, LoaderCircle, Pause, Play, RefreshCw } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import {
  appendLines, formatLogTime, KIND_LABEL, LEVEL_LABEL, linesToText, logQuery, parseLogPage,
  type LogFilter, type LogLevel, type LogLine,
} from '@/lib/tastegeo/server-log';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { buttonClass, inputClass } from '@/lib/ui';
import { activeServer, useServers } from '@/components/servers/server-store';
import { currentTag, tr, useT } from '@/lib/i18n/client';
import { useTabState } from '@/lib/tab-state';

const LEVEL_TONE: Record<LogLevel, string> = { info: 'text-muted', warn: 'text-warning', error: 'text-danger' };
const FOLLOW_MS = 2000;

async function errorOf(response: Response): Promise<string> {
  const text = await response.text().catch(() => '');
  try { return (JSON.parse(text) as ApiErrorBody).message || `HTTP ${response.status}`; } catch { return text.trim().slice(0, 200) || `HTTP ${response.status}`; }
}

/**
 * 서버 로그 — TASTEGEO 의 최근 로그(요청 · 감사 · 서버 시작/종료)를 보고 2초마다 이어 받는다(lib/tastegeo/server-log.ts).
 * 수준 · 글로 거르고, 따라가기를 멈추거나 화면을 비우고, 보이는 줄을 .log 로 내려받는다.
 * 맨 아래에 있을 때만 새 줄을 따라 내려간다(위로 올려 읽는 중이면 그대로 둔다).
 */
export function ServerLog() {
  const t = useT();
  const servers = useServers();
  const server = activeServer(servers);
  const [lines, setLines] = useState<LogLine[]>([]);
  const [filter, setFilter] = useTabState<LogFilter>('log.filter', { level: 'info', text: '' });
  const [text, setText] = useTabState('log.text', '');
  const [following, setFollowing] = useTabState('log.following', true);
  const [loading, setLoading] = useState(true);
  const [unsupported, setUnsupported] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [capacity, setCapacity] = useState(0);
  const [missed, setMissed] = useState(false);
  const last = useRef<number | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const atBottom = useRef(true);

  // 번역(tr)을 부르면 React Compiler 가 이 콜백의 수동 메모를 못 지킨다고 알린다 — 이 앱은 컴파일러를 쓰지 않아 동작에는 상관없다.
  // eslint-disable-next-line react-hooks/preserve-manual-memoization
  const reload = useCallback(async (wanted: LogFilter) => {
    last.current = null; setLoading(true); setUnsupported(null); setError(null); setMissed(false);
    try {
      const response = await fetch(`/api/tastegeo/logs?${logQuery(wanted, null)}`, { cache: 'no-store' });
      if (response.status === 404 || response.status === 503) {
        setUnsupported(response.status === 404 ? tr('이 서버에는 로그 보기 API 가 없습니다.') : tr('이 서버는 최근 로그를 모으지 않습니다.'));
        setLines([]); return;
      }
      if (!response.ok) { setError(await errorOf(response)); setLines([]); return; }
      const page = parseLogPage(await response.json().catch(() => null));
      if (!page) { setError(tr('로그 응답을 읽지 못했습니다.')); setLines([]); return; }
      atBottom.current = true;
      setLines(page.lines); setCapacity(page.capacity); last.current = page.lastSeq;
    } catch { setError(tr('관리 콘솔에 닿지 못했습니다.')); }
    finally { setLoading(false); }
  }, []);

  useEffect(() => { queueMicrotask(() => void reload(filter)); }, [reload, filter, server?.id]);

  // 찾을 글은 입력이 멈추고 0.3초 뒤에 건다.
  useEffect(() => {
    const timer = window.setTimeout(() => setFilter((current) => (current.text === text ? current : { ...current, text })), 300);
    return () => window.clearTimeout(timer);
  }, [text, setFilter]);

  // 따라가기 — 화면이 보일 때 2초마다 마지막 seq 뒤의 줄만.
  useEffect(() => {
    if (!following || unsupported) return;
    let stopped = false;
    const timer = window.setInterval(async () => {
      if (document.visibilityState !== 'visible' || last.current === null) return;
      const after = last.current;
      const response = await fetch(`/api/tastegeo/logs?${logQuery(filter, after)}`, { cache: 'no-store' }).catch(() => null);
      if (stopped || !response?.ok || last.current !== after) return;
      const page = parseLogPage(await response.json().catch(() => null));
      if (!page || stopped) return;
      last.current = page.lastSeq;
      if (page.truncated) setMissed(true);
      if (page.lines.length) setLines((current) => appendLines(current, page.lines));
    }, FOLLOW_MS);
    return () => { stopped = true; window.clearInterval(timer); };
  }, [following, filter, unsupported]);

  useEffect(() => {
    const element = box.current;
    if (element && atBottom.current) element.scrollTop = element.scrollHeight;
  }, [lines]);

  const download = () => {
    const blob = new Blob([linesToText(lines)], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    const stamp = new Date().toISOString().slice(0, 19).replace(/[-:T]/g, '');
    link.href = url; link.download = `tastegeo-${stamp}.log`; link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const geoserver = server?.kind === 'geoserver';

  return (
    <div className="flex min-h-0 flex-col gap-4">
      <PageHeader eyebrow={t('시스템')} title={t('서버 로그')} description={t('{0}의 최근 로그 — 요청 · 감사 · 서버 시작과 종료. {1}', server?.name ?? t('연결'), capacity ? t('서버가 최근 {0}줄을 기억합니다.', capacity.toLocaleString(currentTag())) : '')}>
        <button type="button" onClick={() => void reload(filter)} className={buttonClass}><RefreshCw size={14} className={loading ? 'animate-spin' : ''} aria-hidden="true" />{t('새로고침')}</button>
      </PageHeader>

      {unsupported ? (
        <Notice tone="warning" title={t('로그를 볼 수 없습니다')}>
          {geoserver
            ? t('GeoServer 는 REST 로 로그 내용을 주지 않습니다. GeoServer 웹 화면의 「서버 상태 › GeoServer 로그」를 쓰세요(로깅 설정은 시스템 › 로깅).')
            : t('{0} 서버를 새 판으로 올리면 쓸 수 있습니다.', unsupported)}
        </Notice>
      ) : null}
      {error ? <Notice tone="danger" onClose={() => setError(null)}>{t(error)}</Notice> : null}
      {missed ? <Notice tone="warning" onClose={() => setMissed(false)}>{t('따라가는 사이 서버의 로그 고리가 넘쳐 몇 줄을 놓쳤습니다.')}</Notice> : null}

      {!unsupported ? (
        <>
          <div className="flex flex-wrap items-center gap-2">
            <select value={filter.level} onChange={(event) => setFilter((current) => ({ ...current, level: event.target.value as LogLevel }))} aria-label={t('수준')} className={`${inputClass} !h-9`}>
              <option value="info">{t('모든 수준')}</option>
              <option value="warn">{t('경고 이상')}</option>
              <option value="error">{t('오류만')}</option>
            </select>
            <input value={text} onChange={(event) => setText(event.target.value)} placeholder={t('글 · 요청 ID 로 찾기')} aria-label={t('로그 찾기')} maxLength={200} className={`${inputClass} !h-9 w-full max-w-xs`} />
            <span className="flex-1" />
            <button type="button" onClick={() => setFollowing((value) => !value)} aria-pressed={following} className={`${buttonClass} !h-9`} title={following ? t('새 줄 받기를 멈춥니다') : t('2초마다 새 줄을 받습니다')}>
              {following ? <Pause size={14} aria-hidden="true" /> : <Play size={14} aria-hidden="true" />}{following ? t('따라가기 멈춤') : t('따라가기')}
            </button>
            <button type="button" onClick={() => setLines([])} disabled={!lines.length} className={`${buttonClass} !h-9`} title={t('화면만 비웁니다(서버의 로그는 그대로)')}><Eraser size={14} aria-hidden="true" />{t('화면 비우기')}</button>
            <button type="button" onClick={download} disabled={!lines.length} className={`${buttonClass} !h-9`}><Download size={14} aria-hidden="true" />{t('내려받기')}</button>
          </div>

          <div
            ref={box}
            onScroll={(event) => { const element = event.currentTarget; atBottom.current = element.scrollHeight - element.scrollTop - element.clientHeight < 24; }}
            role="log"
            aria-live="off"
            aria-label={t('서버 로그')}
            className="h-[calc(100vh-17rem)] min-h-72 overflow-auto rounded-md border border-line bg-[var(--bg-deep)] py-1 font-mono text-xs leading-5"
          >
            {loading && !lines.length ? <p className="flex items-center gap-2 p-3 text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />{t('불러오는 중…')}</p>
              : !lines.length ? <div className="p-3"><EmptyState>{filter.text || filter.level !== 'info' ? t('맞는 줄이 없습니다.') : t('아직 로그가 없습니다.')}</EmptyState></div>
                : lines.map((line) => (
                  <div key={line.seq} className="grid grid-cols-[11.5rem_3rem_2.5rem_1fr] gap-x-2 px-3 hover:bg-head/60">
                    <span className="text-muted tabular-nums">{formatLogTime(line.timeMs)}</span>
                    <span className={LEVEL_TONE[line.level]}>{t(LEVEL_LABEL[line.level])}</span>
                    <span className="text-muted">{KIND_LABEL[line.kind] ? t(KIND_LABEL[line.kind]) : line.kind}</span>
                    <span className="min-w-0 break-all text-[var(--ink-soft)]">{line.message}{line.requestId ? <span className="ml-2 text-muted">[{line.requestId}]</span> : null}</span>
                  </div>
                ))}
          </div>
          <p className="text-xs text-muted">{lines.length.toLocaleString(currentTag())}{t('줄 보임')}{following ? t(' · 2초마다 이어 받는 중') : t(' · 따라가기 멈춤')}</p>
        </>
      ) : null}
    </div>
  );
}
