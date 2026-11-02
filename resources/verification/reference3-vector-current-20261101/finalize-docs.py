from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
s=read(E/'summary.json');r=read(R/'docs/compatibility/product-roadmap.json');ids=read(E/'checkpoint.json')['qualifiedCommonUnits']
assert all(r['implementationUnits'][fid]['status']=='dev_verified_bound' for fid in ids)
n=next(x['id'] for x in r['backlog'] if x['executable']);bound=sum(x['status']=='dev_verified_bound' for x in r['implementationUnits'].values())
body=f'''## Native0784 공통 계약 연속 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 HEAD57116a3/0.2.32의 GeoPackage 수정 후보 Native07848394를 실제 소스/산출물 해시로 고정했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 다시 확인하고 새 소유 Server·Admin·GeoServer에서 실행했습니다. 이전 Native0098 기록을 새 바이너리의 HTTP 근거로 바꾸지 않았습니다.

실제 OWS627쌍597일치/기존30차이·이전 후보 대비 정규화 판정 변화0, XML/권한/무변경 안전9·공통168·버전설정117+추가6·공개모드126+추가6·워크스페이스282·레거시 기본 XML6·현재 후보 Admin HTTP63/실제 Chromium 응답 주입3을 확인했습니다. 모든 요청의 완전한 XML/값/렌더링 동등성 또는 전체 Admin 업무 인수를 뜻하지 않습니다. 불변 고정 오라클 응답과 실제 새 고정 서버 응답의 사용 범위를 기록했습니다.

직전 수정의 현재 구성 요소468/468(각439 새 실행+REST29 재사용, 각12 ignored)·Clippy/Format/개발 Release 빌드를 재사용했습니다. WFS/OGC는 두 패키지의 전체 전이 의존 소스·Cargo/툴체인 입력과 기존 Debug/Release 테스트 실행파일4개가 동일함을 확인했습니다. Admin380/린트/빌드·도구21도 해시 검증 후 재사용했습니다. 입력 변화 없는 앱 재컴파일·통과 그룹 반복은 하지 않았습니다.

초기 common/configured 실패는 복사 준비에서 누락된 오라클 ZIP2계열을 정확한 원본 해시로 복구하고 해당 그룹만 재개했습니다. Admin은 직접 fixture 설정 파일 교체 중 Windows EPERM으로 한 차례 실패했으며 실패 상태/로그를 보존한 별도 격리 재실행은 통과했습니다. 일시적 경합의 원인은 확정하지 않았고 기존 파일을 삭제하는 우회·무근거 제품 변경은 하지 않았습니다. 새 제품 회귀는 확인되지 않았습니다.

현재 후보 공통13개 계약 바인딩을 갱신했습니다. 현재 유효한 제한 범위 단위는{bound}개이며 제품 완성률이 아닙니다. 로컬 벡터 기본키 수정 근거와 과거 정본2,267개·기존 변경·운영 데이터·샘플·초안/복구 키·캐시를 보존했습니다. 모든 소유 프로세스가 종료됐습니다. 현재 후보 PostGIS 조회/연결/쓰기·전체 UI·확장/community·필수 외부 인수는 남아 있습니다. 생성 로드맵의 다음 항목은 **{n}**이며 연속 실행 대상으로 유지합니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/reference3-vector-current-20261101/{{RESULT.ko.md,summary.json,native-gate-reuse.json,candidate-delta.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in old;p.write_text(body+old,encoding='utf-8',newline='\n')
(E/'RESULT.ko.md').write_text('# A-REFERENCE3-REVALIDATION\n\n'+body,encoding='utf-8',newline='\n')
cp=read(E/'checkpoint.json');cp.update(next=n,nextReason='Actual generated order; no stage approval wait.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'scope':'Current common-core only; no whole-product or official QA claim.'})
print(json.dumps({'commonUnits':len(ids),'currentlyBoundUnits':bound,'next':n}),flush=True)
