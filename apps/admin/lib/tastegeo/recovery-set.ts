import { k } from '@/lib/i18n/format';
/** Public summary only. Trust is pinned independently in Native configuration. */
export type RecoverySet={version:1;setId:string;backupId:string;backupSha256:string;manifestSha256:string;catalogFingerprint:string;databaseIdentity:string;targets:string[]};
const hex=/^[0-9a-f]{64}$/,uuid=/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const keys=['version','setId','backupId','backupSha256','manifestSha256','catalogFingerprint','databaseIdentity','targets'];
export function parseRecoverySet(raw:string):RecoverySet {
  if(new TextEncoder().encode(raw).length>12_288)throw Error(k('복구 세트 파일은 12 KiB 이하여야 합니다.'));
  const v=JSON.parse(raw);
  if(!v||Object.keys(v).length!==keys.length||keys.some(k=>!(k in v))||v.version!==1||!uuid.test(v.setId)||!uuid.test(v.databaseIdentity)||typeof v.backupId!=='string'||!/^[A-Za-z0-9._-]{1,128}$/.test(v.backupId)||![v.backupSha256,v.manifestSha256,v.catalogFingerprint].every(s=>typeof s==='string'&&hex.test(s))||!Array.isArray(v.targets)||v.targets.length<2||v.targets.length>32||v.targets.some((s:unknown)=>typeof s!=='string'||!s||new TextEncoder().encode(s).length>256||/[\u0000-\u001f\u007f]/.test(s))||new Set(v.targets).size!==v.targets.length)throw Error(k('복구 세트 형식과 대상 목록을 확인하세요.'));
  return v as RecoverySet;
}
export function recoveryStep(state:{phase:string;restoreConfirmed?:boolean;setTrusted?:boolean;externalMatches:boolean}):number {
  if(state.phase==='normal')return 6;
  if(!state.restoreConfirmed||!state.setTrusted)return 2;
  if(state.phase==='maintenance')return 3;
  if(!state.externalMatches)return 4;
  return state.phase==='verified'?6:5;
}
