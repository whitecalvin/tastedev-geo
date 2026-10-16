'use client';
import {useState} from 'react';
import {buttonClass,inputClass} from '@/lib/ui';
import {Notice} from '@/components/ui/notice';
import {useT} from '@/lib/i18n/client';
type State={phase:string;revision:string;generation:string;externalMatches:boolean;binding:string};
export function RecoveryMaintenance({owner,layer}:{owner:string;layer:string}) {
  const t=useT(),[state,setState]=useState<State|null>(null),[generation,setGeneration]=useState(''),[message,setMessage]=useState(''),[busy,setBusy]=useState(false);
  async function run(action?: string) {
    setBusy(true);setMessage('');
    try {
      const response=await fetch('/api/tastegeo/features/recovery'+(action?'':'?'+new URLSearchParams({layer})),{method:action?'POST':'GET',headers:{'content-type':'application/json','x-tastegeo-draft-owner':owner},...(action?{body:JSON.stringify({layer,action,revision:state?.revision,binding:state?.binding,generation})}:{}),cache:'no-store'});
      const body=await response.json();if(!response.ok) {setState(null);throw new Error(body.message||`HTTP ${response.status}`);}setState(body);
    } catch(error) {setMessage(error instanceof Error?error.message:t('복구 상태를 확인하지 못했습니다.'));}
    finally {setBusy(false);}
  }
  const labels:Record<string,string>={normal:'정상',maintenance:'복구 중',needs_verification:'검증 필요',verified:'검증 통과 · 재개 대기'};
  return <details className="border-b border-line pb-2"><summary className="cursor-default text-sm">{t('운영자 복구 점검')}</summary><div className="mt-2 flex flex-col gap-2 text-sm">
    <p>{t('복원 전 쓰기를 중단하세요. 세대 전환 후 외부 설정을 새 세대로 변경하고 Server를 재시작한 다음 점검·재개하세요. 점검은 세대와 결과 테이블 접근을 확인하며 백업 내용의 무결성을 인증하지 않습니다.')}</p>
    <button type="button" className={buttonClass} disabled={busy} onClick={()=>void run()}>{t('복구 상태 조회')}</button>
    {state?<><p className="break-all" role="status">{t(labels[state.phase]??state.phase)} · {state.generation} · {t(state.externalMatches?'외부 세대 일치':'외부 세대 불일치')}</p><div className="flex flex-wrap gap-2">
      {state.phase==='normal'||state.phase==='verified'?<button type="button" className={buttonClass} disabled={busy} onClick={()=>void run('begin')}>{t('쓰기 중단')}</button>:null}
      {state.phase==='maintenance'||state.phase==='needs_verification'?<><label>{t('새 복구 세대')}<input className={inputClass} value={generation} onChange={e=>setGeneration(e.target.value)} /></label><button type="button" className={buttonClass} disabled={busy||!generation} onClick={()=>void run('rotate')}>{t('세대 전환')}</button></>:null}
      {state.phase==='needs_verification'?<button type="button" className={buttonClass} disabled={busy||!state.externalMatches} onClick={()=>void run('verify')}>{t('복구 점검')}</button>:null}
      {state.phase==='verified'?<button type="button" className={buttonClass} disabled={busy||!state.externalMatches} onClick={()=>void run('resume')}>{t('쓰기 재개')}</button>:null}
    </div></>:null}{message?<Notice tone="warning">{t(message)}</Notice>:null}
  </div></details>;
}
