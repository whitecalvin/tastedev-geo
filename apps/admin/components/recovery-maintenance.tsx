'use client';
import {useState} from 'react';
import {buttonClass,inputClass} from '@/lib/ui';
import {Notice} from '@/components/ui/notice';
import {useT} from '@/lib/i18n/client';
import {recoveryCheckMessage,changedRecoveryTargets,type RecoveryManifest} from '@/lib/tastegeo/recovery-consistency';
type State={phase:string;revision:string;generation:string;externalMatches:boolean;binding:string;manifest:RecoveryManifest|null;manifestDigest:string|null;observedManifest:RecoveryManifest|null;check:string|null};
export function RecoveryMaintenance({owner,layer}:{owner:string;layer:string}) {
  const t=useT(),[state,setState]=useState<State|null>(null),[generation,setGeneration]=useState(''),[expectedManifest,setExpectedManifest]=useState(''),[message,setMessage]=useState(''),[busy,setBusy]=useState(false);
  async function run(action?: string) {
    setBusy(true);setMessage('');
    try {
      const response=await fetch('/api/tastegeo/features/recovery'+(action?'':'?'+new URLSearchParams({layer})),{method:action?'POST':'GET',headers:{'content-type':'application/json','x-tastegeo-draft-owner':owner},...(action?{body:JSON.stringify({layer,action,revision:state?.revision,binding:state?.binding,generation,expectedManifest})}:{}),cache:'no-store'});
      const body=await response.json();if(!response.ok) {setState(null);throw new Error(body.message||`HTTP ${response.status}`);}setState(body);
    } catch(error) {setMessage(error instanceof Error?error.message:t('복구 상태를 확인하지 못했습니다.'));}
    finally {setBusy(false);}
  }
  function download() {
    if(!state?.manifest||!state.manifestDigest)return;
    const url=URL.createObjectURL(new Blob([JSON.stringify({sha256:state.manifestDigest,manifest:state.manifest},null,2)],{type:'application/json'}));
    const link=document.createElement('a');link.href=url;link.download='tastegeo-recovery-manifest.json';link.click();URL.revokeObjectURL(url);
  }
  const labels:Record<string,string>={normal:'정상',maintenance:'복구 중',needs_verification:'검증 필요',verified:'검증 통과 · 재개 대기'};
  const validDigest=/^[0-9a-f]{64}$/.test(expectedManifest);
  const changes=changedRecoveryTargets(state?.manifest,state?.observedManifest);
  return <details className="border-b border-line pb-2"><summary className="cursor-default text-sm">{t('운영자 복구 점검')}</summary><div className="mt-2 flex flex-col gap-2 text-sm">
    <p>{t('쓰기를 중단하고 점검 명세를 기록한 뒤 DB 백업과 별도로 보관하세요. 복원 후 새 외부 세대로 Server를 재시작하고, 보관한 SHA-256으로 점검한 뒤 명시적으로 재개하세요. 등록된 테이블만 검사하며 전체 백업의 무결성 인증은 아닙니다.')}</p>
    <button type="button" className={buttonClass} disabled={busy} onClick={()=>void run()}>{t('복구 상태 조회')}</button>
    {state?<><p className="break-all" role="status">{t(labels[state.phase]??state.phase)} · {state.generation} · {t(state.externalMatches?'외부 세대 일치':'외부 세대 불일치')}</p>
    {state.check?<Notice tone={state.check==='MATCH'?'ok':'warning'}>{t(recoveryCheckMessage(state.check))}</Notice>:null}
    {state.manifestDigest?<><p className="break-all">SHA-256: {state.manifestDigest}</p><button type="button" className={buttonClass} onClick={download}>{t('점검 명세 내려받기')}</button><ul className="list-inside list-disc break-all">{state.manifest?.targets.map(target=><li key={target.table}>{target.table} · {target.rows}</li>)}</ul></>:null}
    {state.observedManifest?.coverageMissing?.length?<p className="break-all" role="alert">{t('보호 대상 등록 누락')}: {state.observedManifest.coverageMissing.join(', ')}</p>:null}
    {state.observedManifest?.catalog?.layers.length?<ul className="list-inside list-disc break-all">{state.observedManifest.catalog.layers.map(item=><li key={item.layer}>{item.layer} → {item.schema}.{item.table}</li>)}</ul>:null}
    {changes.length?<p className="break-all" role="alert">{t('불일치 대상')}: {changes.join(', ')}</p>:null}
    <div className="flex flex-wrap gap-2">
      {state.phase==='normal'||state.phase==='verified'?<button type="button" className={buttonClass} disabled={busy} onClick={()=>void run('begin')}>{t('쓰기 중단')}</button>:null}
      {state.phase==='maintenance'?<button type="button" className={buttonClass} disabled={busy} onClick={()=>void run('capture')}>{t('점검 명세 기록')}</button>:null}
      {state.phase==='maintenance'||state.phase==='needs_verification'?<><label>{t('새 복구 세대')}<input className={inputClass} value={generation} onChange={e=>setGeneration(e.target.value)} /></label><button type="button" className={buttonClass} disabled={busy||!generation} onClick={()=>void run('rotate')}>{t('세대 전환')}</button></>:null}
    </div>
    {state.phase==='needs_verification'||state.phase==='verified'?<><label className="flex flex-col gap-1">{t('외부에 보관한 점검 명세 SHA-256')}<input className={inputClass} value={expectedManifest} onChange={e=>setExpectedManifest(e.target.value)} autoComplete="off" spellCheck={false}/></label><button type="button" className={buttonClass} disabled={busy||!state.externalMatches||!validDigest} onClick={()=>void run(state.phase==='verified'?'resume':'verify')}>{t(state.phase==='verified'?'쓰기 재개':'복구 점검')}</button></>:null}
    </>:null}{message?<Notice tone="warning">{t(message)} {t('쓰기를 재개하지 말고 대상 등록·DB 권한·검사 한도와 잠금 상태를 확인한 뒤 다시 조회하세요.')}</Notice>:null}
  </div></details>;
}
