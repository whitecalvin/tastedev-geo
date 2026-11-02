from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
r=read(R/'docs/compatibility/product-roadmap.json');fid='A-FILE-PRIMARY-KEY-VISIBILITY'
assert r['implementationUnits'][fid]['status']=='dev_verified_bound'
assert next(x for x in r['backlog'] if x['id']=='ASSESS-STORE-002')['status']=='reviewed_partial_bound'
n=next(x['id'] for x in r['backlog'] if x['executable'])
body=f'''## 로컬 벡터 저장소 계약 검토·기본키 노출 수정 — 2026-11-01

**SCOPED_LOCAL_PRIMARY_KEYS_DEV_VERIFIED · ASSESS-STORE-002 / {fid}**. 기준 HEAD57116a3/0.2.32에서 새 Native07848394를 개발 빌드했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 해시를 확인하고, 원본 Java5개 및 고정 GeoTools JAR과 로컬 벡터 계약8묶음을 Rust·API·근거에 연결했습니다. GeoTools 외부 Java 소스까지 조사했다는 주장은 하지 않습니다.

GeoPackage의 `Expose primary keys=false`를 무시하고 fid를 일반 속성으로 노출하던 결함을 수정했습니다. XML 가져오기·카탈로그 저장·REST의 명시적 bool 변경·공개 스키마·WFS 결과를 연결하고 내부 피처 ID는 유지합니다. 격리 두 서버에서 WFS1.0/1.1/2.0 FID12쌍 동일·스키마8건·조회 사용자 쓰기 거부/잘못된 bool 무변경4단계·재시작 후 설정 유지·원본 GPKG3개 동일 해시를 확인했습니다.

영향 구성 요소 Debug/Release 각각439건 새 통과+본문 코드 동일 REST29건 해시 재사용으로 제한 범위468/468(각12 ignored), 적용6패키지 엄격 Clippy·후속 GPKG 테스트 린트·Format·Release 실행파일 빌드가 통과했습니다. Admin380/린트/기존 운영 빌드와 로드맵 도구21건은 현재 입력/산출물/로그 해시로 재사용했으며 새 브라우저 인수는 하지 않았습니다. 사용자 변경 사항25언어·설정 가이드를 반영했습니다.

27쌍 후속 탐색에서12쌍 정확 일치, 도로6쌍 좌표 소수 정밀도 차이, Shapefile/GeoPackage 정렬9조건 미지원을 분리했습니다. HTTP200 XML 예외를 성공으로 계산하지 않습니다. 이전 탐색의 잘못된 대문자 정렬 속성3건은 별도 음성 조건으로 보존했습니다. 파일 교체/스키마/취소·정렬/형식·쓰기·Admin 업무·일관 복원은6개 후속 항목과 기존 OWS 미디어 항목으로 남겼습니다. 로컬 어댑터의 읽기 전용 상태와 전체 제품 미완료를 유지합니다.

과거 정본2,195개·기존 변경·운영 데이터·샘플·복구 키·캐시를 보존하고 소유 두 서버를 종료했습니다. 이전 Native0098 WFS3묶음은 그 후보의 역사 근거입니다. 새 소스로 인해 과거 전체 후보 receipt가 무효화된 경우 재사용으로 승격하지 않습니다. 현재 생성 순서의 다음 항목은 **{n}**이며 추가 단계 승인을 기다리지 않고 이어갑니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/store002-20261101/{{RESULT.ko.md,summary.json,assess-store-002-review.json,a-file-primary-key-visibility-receipt.json,raw-manifest.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in old;p.write_text(body+old,encoding='utf-8',newline='\n')
(E/'RESULT.ko.md').write_text('# ASSESS-STORE-002\n\n'+body,encoding='utf-8',newline='\n')
save(E/'checkpoint.json',{'status':'SCOPED_LOCAL_PRIMARY_KEYS_DEV_VERIFIED','finding':fid,'assessment':'ASSESS-STORE-002','next':n,'nextReason':'Actual generated dependency/risk order; no stage approval wait.','allOwnedProcessesStopped':True,'overallComplete':False,'summary':'summary.json'})
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'scope':'Scoped local-vector fix and partial assessment; no whole-product, UI or independent QA acceptance.'})
print('Current docs updated; next:',n,flush=True)
