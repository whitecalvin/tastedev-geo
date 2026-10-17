export type RecoveryManifest={version:number;databaseIdentity:string;catalog?:{fingerprint:string;layers:{layer:string;schema:string;table:string;connectionFingerprint:string}[]};coverageMissing?:string[];targets:{table:string;rows:number;[key:string]:unknown}[]};
export function changedRecoveryTargets(baseline?:RecoveryManifest|null,observed?:RecoveryManifest|null):string[] {
  if(!baseline||!observed)return [];
  const names=new Set([...baseline.targets,...observed.targets].map(t=>t.table));
  const changed=[...names].filter(name=>JSON.stringify(baseline.targets.find(t=>t.table===name))!==JSON.stringify(observed.targets.find(t=>t.table===name)));
  if(JSON.stringify(baseline.catalog)!==JSON.stringify(observed.catalog))changed.unshift('catalog');
  for(const name of observed.coverageMissing??[])if(!changed.includes(name))changed.push(name);
  if(baseline.databaseIdentity!==observed.databaseIdentity)changed.unshift('databaseIdentity');
  return changed;
}
export function recoveryCheckMessage(code:string):string {
  const messages:Record<string,string>={
    TARGETS_MISSING:'편집 가능한 레이어의 보호 대상 등록이 누락됐습니다. 누락된 테이블을 운영자가 등록하고 원본에서 명세를 다시 기록하세요. 쓰기는 차단됩니다.',
    CATALOG_CHANGED:'명세 기록 이후 카탈로그 또는 연결 설정이 변경됐습니다. 원본 카탈로그와 연결을 복원하고 다시 점검하세요. 쓰기는 차단됩니다.',
    CATALOG_UNAVAILABLE:'편집 레이어의 연결·스키마·테이블을 확인하지 못했습니다. Server 설정과 연결 권한을 확인하세요. 쓰기는 차단됩니다.',
    CATALOG_CONNECTION_SCOPE_UNSUPPORTED:'편집 레이어의 DB 연결 범위를 하나로 확인하지 못했습니다. 모든 보호 레이어의 연결 설정을 운영자가 확인하세요. 쓰기는 차단됩니다.',
    MATCH:'등록된 대상과 외부 명세가 일치합니다. 쓰기 재개 직전에 다시 검사합니다.',
    CAPTURED_KEEP_EXTERNALLY:'점검 명세를 기록했습니다. 내려받은 명세와 SHA-256을 DB 백업과 별도로 보관하세요.',
    MISSING_MANIFEST:'복원본에 점검 명세가 없습니다. 원본 백업의 명세와 복원 대상을 확인하세요. 쓰기는 차단됩니다.',
    EXTERNAL_MANIFEST_REQUIRED:'외부에 보관한 점검 명세 SHA-256을 입력하세요. DB에 있는 값으로 자동 승인하지 않습니다.',
    BASELINE_MISMATCH:'외부 명세와 복원된 명세가 다릅니다. 백업 선택과 복원 대상을 확인하세요. 쓰기는 차단됩니다.',
    CONTENT_MISMATCH:'복원 데이터·처리 결과·구조·시퀀스 또는 등록 대상이 명세와 다릅니다. 같은 백업의 전체 대상을 다시 복원하고 점검하세요. 쓰기는 차단됩니다.',
  };
  return messages[code]??'알 수 없는 점검 결과입니다. 쓰기를 재개하지 말고 다시 조회하세요.';
}
