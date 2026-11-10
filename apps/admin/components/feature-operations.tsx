'use client';
import {useState} from 'react';
import {buttonClass} from '@/lib/ui';
import {Notice} from '@/components/ui/notice';
import {useT} from '@/lib/i18n/client';
import type {Change} from '@/lib/tastegeo/feature-edit';
type Operation={key:string;layer:string;generation:string;createdAt:string};
export type RestoredFeatureSave={key:string;layer:string;generation:string;changes:Change[];overwrite:boolean};
export function FeatureOperations({owner,layer,serverId,onRestore}:{owner:string;layer?:string;serverId?:string|null;onRestore?:(intent:RestoredFeatureSave)=>Promise<void>}) {
  const t=useT(),[operations,setOperations]=useState<Operation[]>([]),[next,setNext]=useState<string|null>(null),[message,setMessage]=useState(''),[busy,setBusy]=useState(false);
  const [restorable,setRestorable]=useState<string|null>(null);
  const headers={'x-tastegeo-draft-owner':owner,...(serverId?{'x-tastegeo-server-id':serverId}:{})};
  async function load(key?: string,after?:string) {
    setBusy(true);setMessage('');setRestorable(null);
    try {
      const response=await fetch('/api/tastegeo/features/operations?'+new URLSearchParams(key?{key}:after?{after}:{}),{headers,cache:'no-store'});
      const body=await response.json(); if(!response.ok) throw new Error(body.message??`HTTP ${response.status}`);
      if(key) {setMessage(body.state==='completed'?t('저장 완료')+' — '+JSON.stringify(body.result):t(body.message));if(body.restorable===true) setRestorable(key);}
      else {setOperations(body.operations);setNext(body.next);}
    } catch(error) {setMessage(error instanceof Error?t(error.message):t('저장 결과를 확인하지 못했습니다.'));}
    finally {setBusy(false);}
  }
  async function restore(operation: Operation) {
    if(!onRestore || operation.layer!==layer) return;
    setBusy(true);setMessage('');
    try {
      const response=await fetch('/api/tastegeo/features/operations?'+new URLSearchParams({key:operation.key,layer:operation.layer,generation:operation.generation,restore:'true'}),{headers,cache:'no-store'});
      const body=await response.json();if(!response.ok) throw new Error(body.message??`HTTP ${response.status}`);
      if(body.key!==operation.key || body.layer!==operation.layer || body.generation!==operation.generation || !Array.isArray(body.changes) || !body.changes.length || typeof body.overwrite!=='boolean') throw new Error(t('저장 복구 기록을 확인하지 못했습니다.'));
      await onRestore(body);setRestorable(null);
    } catch(error) {setMessage(error instanceof Error?t(error.message):t('저장 결과를 확인하지 못했습니다.'));}
    finally {setBusy(false);}
  }
  return <details className="border-b border-line pb-2" onToggle={e=>{if(!e.currentTarget.open){setOperations([]);setMessage('');setRestorable(null);}}}>
    <summary className="cursor-default text-sm">{t('내 저장 작업')}</summary>
    <div className="mt-2 flex flex-col gap-2 text-sm">
      <p>{t('현재 계정과 연결의 작업만 조회합니다. 결과 조회는 쓰기를 실행하지 않습니다.')}</p>
      <div className="flex gap-2"><button type="button" className={buttonClass} disabled={busy} onClick={()=>void load()}>{t('새로 고침')}</button>{next?<button type="button" className={buttonClass} disabled={busy} onClick={()=>void load(undefined,next)}>{t('다음')}</button>:null}</div>
      {operations.map(one=><div key={one.key} className="flex min-w-0 flex-wrap items-center gap-2"><span className="break-all">{one.layer} · {one.createdAt} · {one.key}</span><button type="button" className={buttonClass} disabled={busy} onClick={()=>void load(one.key)}>{t('결과 조회')}</button>{restorable===one.key && one.layer===layer && onRestore?<button type="button" className={buttonClass} disabled={busy} onClick={()=>void restore(one)}>{t('복원')}</button>:null}</div>)}
      {message?<Notice tone="accent">{message}</Notice>:null}
    </div>
  </details>;
}
