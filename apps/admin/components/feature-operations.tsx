'use client';
import {useState} from 'react';
import {buttonClass} from '@/lib/ui';
import {Notice} from '@/components/ui/notice';
import {useT} from '@/lib/i18n/client';
type Operation={key:string;layer:string;generation:string;createdAt:string};
export function FeatureOperations({owner}:{owner:string}) {
  const t=useT(),[operations,setOperations]=useState<Operation[]>([]),[next,setNext]=useState<string|null>(null),[message,setMessage]=useState(''),[busy,setBusy]=useState(false);
  async function load(key?: string,after?:string) {
    setBusy(true);setMessage('');
    try {
      const response=await fetch('/api/tastegeo/features/operations?'+new URLSearchParams(key?{key}:after?{after}:{}),{headers:{'x-tastegeo-draft-owner':owner},cache:'no-store'});
      const body=await response.json(); if(!response.ok) throw new Error(body.message??`HTTP ${response.status}`);
      if(key) setMessage(body.state==='completed'?t('저장 완료')+' — '+JSON.stringify(body.result):t(body.message));
      else {setOperations(body.operations);setNext(body.next);}
    } catch(error) {setMessage(error instanceof Error?error.message:t('저장 결과를 확인하지 못했습니다.'));}
    finally {setBusy(false);}
  }
  return <details className="border-b border-line pb-2" onToggle={e=>{if(!e.currentTarget.open){setOperations([]);setMessage('');}}}>
    <summary className="cursor-default text-sm">{t('내 저장 작업')}</summary>
    <div className="mt-2 flex flex-col gap-2 text-sm">
      <p>{t('현재 계정과 연결의 작업만 조회합니다. 결과 조회는 쓰기를 실행하지 않습니다.')}</p>
      <div className="flex gap-2"><button type="button" className={buttonClass} disabled={busy} onClick={()=>void load()}>{t('새로 고침')}</button>{next?<button type="button" className={buttonClass} disabled={busy} onClick={()=>void load(undefined,next)}>{t('다음')}</button>:null}</div>
      {operations.map(one=><div key={one.key} className="flex min-w-0 flex-wrap items-center gap-2"><span className="break-all">{one.layer} · {one.createdAt} · {one.key}</span><button type="button" className={buttonClass} disabled={busy} onClick={()=>void load(one.key)}>{t('결과 조회')}</button></div>)}
      {message?<Notice tone="accent">{message}</Notice>:null}
    </div>
  </details>;
}
