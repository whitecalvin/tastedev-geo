'use client';

import { useEffect, useRef, useState } from 'react';
import { Copy, Download, LoaderCircle, Play, X } from 'lucide-react';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Notice } from '@/components/ui/notice';
import { useServers } from '@/components/servers/server-store';
import { useEditSession } from '@/components/edit-session';
import { useT } from '@/lib/i18n/client';
import { roleAtLeast, ROLE_LABEL, type Role } from '@/lib/auth/roles';
import { buttonClass, inputClass, labelClass, primaryButtonClass } from '@/lib/ui';
import { prepareRestSample, restReference, restSamples, sampleCurl } from '@/lib/help/rest-api';
import { resourceDefinitions } from '@/lib/tastegeo/resources';
import packageInfo from '@/package.json';
import { RestPublicationHelp } from '@/components/rest-publication-help';
import { k } from '@/lib/i18n/format';

type Result = { serverId: string; method: string; path: string; upstreamStatus: number; elapsedMs: number; headers: Record<string, string>; text: string; truncated: boolean };
const titles: Record<string, string> = { workspace: k('워크스페이스'), store: k('저장소'), name: k('리소스 이름'), newName: k('새 워크스페이스 이름') };
const initialParams = { workspace: 'rest_sample', store: 'postgis', name: 'features', newName: 'rest_sample_renamed' };
const errors = [['400', k('형식·이름·요청 본문 오류')], ['401', k('인증 필요 또는 세션 만료')], ['403', k('역할·서버 권한 부족')], ['404', k('경로 또는 리소스 없음')], ['405', k('지원하지 않는 HTTP 메서드')], ['409', k('이름 중복·참조 중인 리소스·카탈로그 충돌')], ['413', k('요청 크기 한도 초과')], ['415', k('Content-Type 불일치')], ['429', k('요청 속도 제한')], ['503 / 504', k('서버·카탈로그 이용 불가 또는 응답 시간 초과')]];

export function RestApiHelp({ role }: { role: Role }) {
  const t = useT(), servers = useServers(), { owner, check, expired } = useEditSession();
  const connection = servers.servers.find(one => one.id === servers.activeId);
  const [search, setSearch] = useState(''), [group, setGroup] = useState('전체');
  const [sampleId, setSampleId] = useState('workspaces');
  const [params, setParams] = useState<Record<string, string>>(initialParams);
  const [confirmed, setConfirmed] = useState(false), [busy, setBusy] = useState(false), [error, setError] = useState('');
  const [result, setResult] = useState<Result | null>(null), [copied, setCopied] = useState(false);
  const controller = useRef<AbortController | null>(null);
  useEffect(() => { controller.current?.abort(); queueMicrotask(() => { setConfirmed(false); setBusy(false); }); return () => controller.current?.abort(); }, [servers.activeId]);
  const sample = restSamples.find(one => one.id === sampleId)!;
  const mutation = sample.method !== 'GET', permitted = roleAtLeast(role, sample.minimum ?? 'viewer');
  let preview: ReturnType<typeof prepareRestSample> | null = null;
  try { preview = prepareRestSample({ sample: sampleId, params, confirmMutation: true }, 'admin', mutation ? 'POST' : 'GET'); } catch { /* input is explained at execution */ }
  const curl = preview ? sampleCurl(preview.path, preview.method, preview.body) : '';
  const shown = result?.serverId === servers.activeId ? result : null;
  const routes = restReference.routes.filter(one => (group === '전체' || one.group === group) && `${one.path} ${one.methods.join(' ')} ${one.group}`.toLowerCase().includes(search.trim().toLowerCase()));

  const execute = async () => {
    setError(''); setBusy(true);
    const current = new AbortController(); controller.current?.abort(); controller.current = current;
    try {
      if (!await check()) { setError(t('로그인 상태를 확인하지 못했습니다. 다시 시도하세요.')); return; }
      const data = { sample: sampleId, params, confirmMutation: confirmed };
      prepareRestSample(data, role, mutation ? 'POST' : 'GET');
      const query = new URLSearchParams({ sample: sampleId, ...params });
      const response = await fetch(`/api/help/rest-test${mutation ? '' : `?${query}`}`, {
        method: mutation ? 'POST' : 'GET', signal: current.signal, cache: 'no-store',
        headers: { 'content-type': 'application/json', 'x-tastegeo-server-id': servers.activeId ?? '', 'x-tastegeo-draft-owner': owner },
        ...(mutation ? { body: JSON.stringify(data) } : {}),
      });
      if (response.status === 401) { expired(); return; }
      const body = await response.json() as Result & { message?: string };
      if (!response.ok) throw Error(body.message ?? `HTTP ${response.status}`);
      if (!current.signal.aborted) setResult(body);
    } catch (caught) { if (!current.signal.aborted) setError(caught instanceof Error ? caught.message : t('요청하지 못했습니다.')); }
    finally { if (controller.current === current) setBusy(false); }
  };
  const download = () => {
    const text = [`# TASTEGEO ${packageInfo.version} REST API`, '', t('선택한 서버의 기본 URL 아래 경로입니다. JSON 요청은 Content-Type: application/json, 응답은 Accept: application/json을 사용합니다.'), '', t('인증: Server에서 설정한 Basic 또는 Bearer. Admin 로그인 쿠키는 Server API 인증 토큰이 아닙니다.'), '', t('| 그룹 | 메서드 | 경로 |'), '| --- | --- | --- |', ...restReference.routes.map(one => `| ${t(one.group)} | ${one.methods.join(', ')} | \`${one.path}\` |`), '', t('## 실행 샘플'), ...restSamples.map(one => `- ${one.method} ${one.path}: ${t(one.title)} — ${t(one.description)}`), '', t('## 워크스페이스 응답'), '```json', '{"workspaces":{"workspace":[{"name":"rest_sample"}]}}', '{"workspace":{"name":"rest_sample"}}', '```', '', ...Object.values(resourceDefinitions).flatMap(one => {
      const example = one.sample({ workspace: 'rest_sample', store: 'postgis' });
      return [`## ${t(one.label)}`, t('목록 응답: {0} / 상세 응답: {1}', one.wrapperPath.join('.'), one.itemPath.join('.')), '```' + (typeof example === 'string' ? 'xml' : 'json'), typeof example === 'string' ? example : JSON.stringify(example, null, 2), '```'];
    }), '', t('SLD 생성은 /rest/styles 또는 /rest/workspaces/{workspace}/styles?name=sample에 application/vnd.ogc.sld+xml을 사용합니다. layers 목록에는 POST가 없으며 피처 타입/커버리지 게시로 레이어를 만듭니다.'), '', t('## 오류'), ...errors.map(([code, message]) => `- ${code}: ${t(message)}`), '', t('읽기 기본 샘플은 데이터를 변경하지 않습니다. 생성·이름 변경·삭제 샘플은 실제 선택한 서버를 변경하며 편집자 이상과 명시적인 변경 확인이 필요합니다. 취소는 이미 도착한 쓰기의 롤백을 의미하지 않습니다.')].join('\n');
    const url = URL.createObjectURL(new Blob([text], { type: 'text/markdown;charset=utf-8' }));
    const link = document.createElement('a'); link.href = url; link.download = 'tastegeo-rest-api.md'; link.click(); URL.revokeObjectURL(url);
  };
  return <div className="flex min-w-0 flex-col gap-5">
    <PageHeader title={t('REST API 문서')} description={t('TASTEGEO {0}의 관리 API 경로·요청·응답을 확인하고 샘플을 실행합니다.', packageInfo.version)}>
      <button type="button" onClick={download} className={buttonClass}><Download size={14} aria-hidden="true" />{t('문서 내려받기')}</button>
    </PageHeader>
    <RestPublicationHelp role={role} />
    <Section title={t('연결과 인증')}>
      <p className="text-sm">{t('현재 연결')}: <strong>{connection?.name ?? t('연결을 고르세요')}</strong>{connection ? <span className="ml-2 break-all font-mono text-xs text-muted">{connection.baseUrl}</span> : null}</p>
      <div className="mt-2 space-y-2 text-sm text-muted">
        <p>{t('문서의 경로는 Server 기본 URL 아래입니다. /api/help/rest-test는 Admin의 샘플 실행 대리 경로이며 외부 Server REST API와 구분합니다.')}</p>
        <p>{t('직접 호출은 Server에서 설정한 Basic 또는 Bearer 인증을 사용합니다. Admin 로그인 쿠키는 Server API 인증 토큰이 아닙니다. 샘플 실행은 저장된 연결 인증을 서버에서 붙이며 비밀번호·토큰은 브라우저로 보내지 않습니다.')}</p>
        <p>{t('JSON은 Accept: application/json, 본문이 있으면 Content-Type: application/json을 사용합니다. 워크스페이스·레이어 등 상세 자원의 이름에는 .json 또는 .xml 접미사가 필요하며 Accept만으로 대체되지 않습니다. 샘플에는 이름만 입력하면 .json을 붙입니다. SLD 스타일 본문·인쇄·파일 내려받기는 별도 미디어 형식을 사용합니다.')}</p>
        <p>{t('샘플은 조회 전용 사용자도 조회할 수 있고 쓰기는 편집자 이상이 필요합니다. 실제 Server 권한은 연결 인증과 Server 설정에 따라 별도로 검사됩니다. 다른 버전이나 GeoServer 연결에서는 일부 경로가 없을 수 있습니다.')}</p>
      </div>
    </Section>
    <Section title={t('샘플 테스트')} description={t('조회 샘플을 먼저 실행하세요. 생성·이름 변경·삭제는 선택한 서버의 실제 워크스페이스를 변경합니다.')}>
      <div className="grid gap-3 md:grid-cols-2">
        <label className={labelClass}>{t('실행 샘플')}<select aria-label={t('실행 샘플')} className={inputClass} value={sampleId} disabled={busy} onChange={event => { setSampleId(event.target.value); setConfirmed(false); setCopied(false); setError(''); setResult(null); }}>
          {restSamples.map(one => <option key={one.id} value={one.id}>{one.method} · {t(one.title)}</option>)}
        </select></label>
        {sample.fields.map(name => <label key={name} className={labelClass}>{t(titles[name])}<input aria-label={t(titles[name])} className={inputClass} value={params[name] ?? ''} disabled={busy} onChange={event => { setParams(current => ({ ...current, [name]: event.target.value })); setConfirmed(false); setCopied(false); }} /></label>)}
      </div>
      <p className="mt-2 text-xs text-muted">{t(sample.description)} {t('예상 성공 상태')}: {sample.expected.join(', ')}</p>
      {preview ? <pre className="mt-2 overflow-auto border border-line bg-[var(--bg-deep)] p-3 font-mono text-xs">{preview.method} {preview.path}{preview.body ? `\nContent-Type: application/json\n\n${preview.body}` : '\nAccept: application/json'}</pre> : null}
      {mutation ? <label className="mt-3 flex items-start gap-2 text-sm"><input type="checkbox" checked={confirmed} disabled={busy || !permitted} onChange={event => setConfirmed(event.target.checked)} />{t('이 연결에 실제 생성·이름 변경·삭제가 적용됨을 확인했습니다.')}</label> : null}
      {!permitted ? <p className="mt-2 text-sm text-danger">{t('{0} 이상만 이 샘플을 실행할 수 있습니다.', t(ROLE_LABEL[sample.minimum ?? 'viewer']))}</p> : null}
      {error ? <div className="mt-3"><Notice tone="danger">{t(error)}</Notice></div> : null}
      <div className="mt-3 flex flex-wrap gap-2">
        <button type="button" onClick={() => void execute()} disabled={busy || !connection || !preview || !permitted || (mutation && !confirmed)} className={primaryButtonClass}>{busy ? <LoaderCircle size={14} className="animate-spin" aria-hidden="true" /> : <Play size={14} aria-hidden="true" />}{t('샘플 실행')}</button>
        {busy ? <button type="button" className={buttonClass} onClick={() => controller.current?.abort()}><X size={14} aria-hidden="true" />{t('응답 대기 취소')}</button> : null}
        <button type="button" className={buttonClass} disabled={!curl} onClick={() => { void navigator.clipboard.writeText(curl).then(() => setCopied(true)).catch(() => setError(t('복사하지 못했습니다. 아래 예제를 직접 복사해 주세요.'))); }}>{copied ? t('복사했습니다') : <><Copy size={14} aria-hidden="true" />{t('curl 복사')}</>}</button>
      </div>
      <details className="mt-3 text-xs"><summary className="text-accent">{t('직접 호출 curl 예제')}</summary><pre className="mt-2 overflow-auto whitespace-pre-wrap break-all border border-line p-3">{curl}</pre><p className="mt-2 text-muted">{t('TASTEGEO_URL과 TASTEGEO_TOKEN은 실행 환경에서 설정합니다. 예제에 실제 인증 값은 포함하지 않습니다.')}</p></details>
      <p className="mt-2 text-xs text-muted">{t('응답 대기 취소는 서버에 이미 도착한 쓰기를 롤백하지 않습니다. 결과가 불명확하면 조회 샘플로 먼저 확인하세요. 응답은 최대 64KiB까지 표시하고 민감한 값을 가립니다.')}</p>
    </Section>
    {shown ? <Section title={t('실행 결과')} aside={`HTTP ${shown.upstreamStatus} · ${shown.elapsedMs} ms`}>
      <p role="status" className={shown.upstreamStatus < 400 ? 'text-sm text-ok' : 'text-sm text-danger'}>{shown.method} {shown.path} · HTTP {shown.upstreamStatus}</p>
      {shown.truncated ? <Notice tone="warning">{t('응답이 표시 한도를 넘어 일부만 표시합니다.')}</Notice> : null}
      <pre className="mt-2 overflow-auto border border-line p-2 font-mono text-xs">{Object.entries(shown.headers).map(([key, value]) => `${key}: ${value}`).join('\n') || t('표시할 응답 헤더가 없습니다.')}</pre>
      <pre aria-label={t('응답 본문')} className="mt-2 max-h-96 overflow-auto whitespace-pre-wrap break-all border border-line bg-[var(--bg-deep)] p-3 font-mono text-xs">{shown.text || t('(빈 응답 본문)')}</pre>
    </Section> : null}
    <Section title={t('REST 경로 목록')} description={t('명시적으로 등록된 REST 경로와 HTTP 메서드입니다. JSON/XML/HTML 별칭을 함께 표시합니다. 경로가 존재해도 서버 데이터·설정·권한에 따라 실행 조건이 달라집니다.')} aside={t('{0}개', routes.length)}>
      <div className="mb-3 flex flex-wrap gap-2"><label className={labelClass}>{t('경로·메서드 검색')}<input aria-label={t('경로·메서드 검색')} className={inputClass} placeholder="/rest/workspaces · PUT" value={search} onChange={event => setSearch(event.target.value)} /></label><label className={labelClass}>{t('영역')}<select aria-label={t('영역')} className={inputClass} value={group} onChange={event => setGroup(event.target.value)}>{[k('전체'), k('카탈로그'), k('서비스'), k('보안'), k('시스템'), k('타일'), k('작업')].map(name => <option key={name} value={name}>{t(name)}</option>)}</select></label></div>
      <div className="max-h-[30rem] overflow-auto border border-line"><table className="w-full text-left text-xs"><thead className="sticky top-0 bg-surface"><tr><th className="p-2">{t('영역')}</th><th className="p-2">{t('메서드')}</th><th className="p-2">{t('경로')}</th></tr></thead><tbody>{routes.map(one => <tr key={one.path} className="border-t border-line"><td className="p-2">{t(one.group)}</td><td className="whitespace-nowrap p-2 font-mono">{one.methods.join(' · ')}</td><td className="p-2 font-mono">{one.path}</td></tr>)}</tbody></table>{!routes.length ? <p className="p-3 text-muted">{t('맞는 경로가 없습니다.')}</p> : null}</div>
    </Section>
    <Section title={t('요청·응답 구조')}>
      <div className="mb-3 grid gap-3 md:grid-cols-2"><div className="min-w-0"><p className="text-xs text-muted">GET /rest/workspaces.json · 200</p><pre className="mt-1 overflow-auto bg-[var(--bg-deep)] p-3 font-mono text-xs">{'{"workspaces":{"workspace":[{"name":"rest_sample"}]}}'}</pre></div><div className="min-w-0"><p className="text-xs text-muted">GET /rest/workspaces/rest_sample.json · 200</p><pre className="mt-1 overflow-auto bg-[var(--bg-deep)] p-3 font-mono text-xs">{'{"workspace":{"name":"rest_sample"}}'}</pre></div></div>
      <p className="mb-3 text-sm text-muted">{t('목록과 상세 문서는 자원 wrapper가 다릅니다. POST/PUT은 아래 JSON 예제를 참고하세요. 이 예제는 문서이며 자동 실행하지 않습니다. 레이어 생성은 피처 타입 또는 커버리지 게시로 수행하고 layers 목록에는 POST가 없습니다.')}</p>
      <div className="grid min-w-0 gap-3 xl:grid-cols-2">{Object.values(resourceDefinitions).map(one => <details key={one.id} className="min-w-0 border-b border-line pb-2"><summary className="text-sm font-semibold">{t(one.label)} · {one.wrapperPath.join('.')}</summary><p className="mt-2 text-xs text-muted">{t('상세 응답')}: {one.itemPath.join('.')} · {one.canCreate ? 'POST / PUT' : 'PUT'}</p><pre className="mt-2 max-h-64 overflow-auto whitespace-pre-wrap break-all bg-[var(--bg-deep)] p-3 font-mono text-xs">{typeof one.sample({ workspace: 'rest_sample', store: 'postgis' }) === 'string' ? String(one.sample({})) : JSON.stringify(one.sample({ workspace: 'rest_sample', store: 'postgis' }), null, 2)}</pre></details>)}</div>
    </Section>
    <Section title={t('오류와 사용 순서')}><ol className="mb-3 list-inside list-decimal space-y-1 text-sm"><li>{t('연결을 고르고 서버 버전·워크스페이스 목록을 조회합니다.')}</li><li>{t('별도 샘플 워크스페이스를 생성하고 상세 조회로 확인합니다.')}</li><li>{t('이름 변경 후 새 이름으로 조회하고 소속 리소스가 없는 샘플만 삭제합니다.')}</li><li>{t('401은 로그인·연결 인증, 403은 역할, 409는 기존 데이터·참조를 확인한 뒤 재시도합니다.')}</li></ol><dl className="grid gap-2 sm:grid-cols-2">{errors.map(([code, text]) => <div key={code} className="flex gap-3 text-xs"><dt className="w-20 shrink-0 font-mono">{code}</dt><dd className="text-muted">{t(text)}</dd></div>)}</dl></Section>
  </div>;
}
