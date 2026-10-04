'use client';

import { useCallback, useEffect, useMemo, useState } from 'react';
import { Download, LoaderCircle, RefreshCw } from 'lucide-react';
import type { ApiErrorBody } from '@/lib/tastegeo/types';
import type { AuditEntry } from '@/lib/auth/audit';
import { ROLE_LABEL, isRole } from '@/lib/auth/roles';
import { PageHeader } from '@/components/ui/page-header';
import { EmptyState, Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { Badge } from '@/components/ui/badge';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { buttonClass, inputClass } from '@/lib/ui';

const ACTION_LABEL: Record<string, string> = { LOGIN: '로그인', PASSWORD: '비밀번호', POST: '만들기 · 실행', PUT: '고치기', DELETE: '지우기', PATCH: '고치기' };

/** 대상 경로를 사람 말로 — 자주 쓰는 API 만. */
export function describeTarget(target: string): string {
  const path = target.split('?')[0];
  const rules: Array<[RegExp, (match: RegExpMatchArray) => string]> = [
    [/^\/api\/tastegeo\/catalog\/([^/]+)\/([^/]+)$/, (m) => `카탈로그 ${m[1]} 「${decodeURIComponent(m[2])}」`],
    [/^\/api\/tastegeo\/catalog\/([^/]+)$/, (m) => `카탈로그 ${m[1]} 새로`],
    [/^\/api\/tastegeo\/services\/([^/]+)$/, (m) => `${m[1].toUpperCase()} 서비스 설정`],
    [/^\/api\/tastegeo\/gwc\/(.+)$/, (m) => `타일 캐시 ${decodeURIComponent(m[1])}`],
    [/^\/api\/tastegeo\/state$/, () => (target.includes('dryRun=true') ? '복원 검사' : '카탈로그 복원')],
    [/^\/api\/tastegeo\/system\/operations$/, () => '운영 작업(Reload · Reset)'],
    [/^\/api\/system\/service$/, () => '서버 서비스 시작 · 종료'],
    [/^\/api\/servers(?:\/([^/]+))?(\/copy)?$/, (m) => (m[2] ? '연결 복사' : m[1] ? '연결 고치기 · 지우기' : '연결 더하기')],
    [/^\/api\/users(?:\/[^/]+)?$/, () => '운영자 계정'],
  ];
  for (const [pattern, text] of rules) {
    const match = path.match(pattern);
    if (match) return text(match);
  }
  return target;
}

/** 감사 기록 — 로그인과 바꾸는 요청(누가 · 언제 · 무엇을 · 결과), 새것이 먼저. 관리자만. */
export function AuditLog() {
  const [entries, setEntries] = useState<AuditEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState('');
  const [failedOnly, setFailedOnly] = useState(false);

  const load = useCallback(async () => {
    setError(null);
    const response = await fetch('/api/audit?limit=2000', { cache: 'no-store' });
    if (!response.ok) {
      const body = await response.json().catch(() => null) as ApiErrorBody | null;
      setError(body?.message ?? `HTTP ${response.status}`); setEntries([]); return;
    }
    setEntries(((await response.json()) as { entries: AuditEntry[] }).entries);
  }, []);
  useEffect(() => { queueMicrotask(() => void load()); }, [load]);

  const shown = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    return (entries ?? []).filter((entry) => (!failedOnly || !entry.ok)
      && (!needle || `${entry.user} ${entry.action} ${entry.target} ${describeTarget(entry.target)}`.toLowerCase().includes(needle)));
  }, [entries, filter, failedOnly]);

  const download = () => {
    const url = URL.createObjectURL(new Blob([shown.map((entry) => JSON.stringify(entry)).join('\n') + '\n'], { type: 'application/x-ndjson' }));
    const link = document.createElement('a');
    link.href = url; link.download = `tastegeo-admin-audit-${new Date().toISOString().slice(0, 10)}.jsonl`; link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  return (
    <div className="flex flex-col gap-6">
      <PageHeader eyebrow="관리자" title="감사 기록" description="이 관리 콘솔에서 누가 언제 무엇을 바꿨는지 — 로그인, 바꾸는 요청과 그 결과. 요청 본문과 비밀 값은 남기지 않습니다.">
        <button type="button" onClick={() => void load()} className={buttonClass}><RefreshCw size={14} aria-hidden="true" />새로고침</button>
        <button type="button" onClick={download} disabled={!shown.length} className={buttonClass}><Download size={14} aria-hidden="true" />내려받기</button>
      </PageHeader>
      {error ? <Notice tone="danger">{error}</Notice> : null}
      <Section title="기록" aside={entries ? `${shown.length.toLocaleString('ko-KR')} / ${entries.length.toLocaleString('ko-KR')}` : undefined}>
        <div className="mb-3 flex flex-wrap items-center gap-3">
          <input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder="사람 · 동작 · 대상으로 거르기" aria-label="감사 기록 거르기" className={`${inputClass} w-full max-w-sm`} />
          <label className="inline-flex items-center gap-1.5 text-sm"><input type="checkbox" checked={failedOnly} onChange={(event) => setFailedOnly(event.target.checked)} />실패 · 거부만</label>
        </div>
        {entries === null ? <p className="flex items-center gap-2 text-sm text-muted"><LoaderCircle size={14} className="animate-spin" aria-hidden="true" />불러오는 중…</p>
          : shown.length === 0 ? <EmptyState>{entries.length ? '맞는 기록이 없습니다.' : '아직 기록이 없습니다.'}</EmptyState> : (
            <TableWrap label="감사 기록">
              <thead><tr><Th>때</Th><Th>사람</Th><Th>동작</Th><Th>대상</Th><Th>결과</Th></tr></thead>
              <tbody>
                {shown.map((entry, index) => (
                  <tr key={`${entry.at}-${index}`}>
                    <Td label="때" className="whitespace-nowrap font-mono text-xs">{new Date(entry.at).toLocaleString('ko-KR')}</Td>
                    <Td label="사람"><span className="font-mono text-xs">{entry.user}</span>{isRole(entry.role) ? <span className="ml-1.5 text-xs text-muted">{ROLE_LABEL[entry.role]}</span> : null}</Td>
                    <Td label="동작" className="whitespace-nowrap text-xs">{ACTION_LABEL[entry.action] ?? entry.action}</Td>
                    <Td label="대상"><span className="block text-sm">{describeTarget(entry.target)}</span>{describeTarget(entry.target) !== entry.target ? <span className="break-all font-mono text-[11px] text-muted">{entry.target}</span> : null}</Td>
                    <Td label="결과">{entry.ok ? <Badge tone="ok">{entry.status}</Badge> : <Badge tone={entry.status === 403 || entry.status === 401 ? 'warning' : 'danger'}>{entry.status === 403 ? '거부' : entry.status === 401 ? '실패' : entry.status}</Badge>}</Td>
                  </tr>
                ))}
              </tbody>
            </TableWrap>
          )}
      </Section>
    </div>
  );
}
