"""Align scoped lifecycle results with the generated dependency order."""
from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
save=lambda p,x:p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
s=read(E/'summary.json');r=read(R/'docs/compatibility/product-roadmap.json')
assert s['status']=='SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED'
assert r['implementationUnits']['A-POSTGIS-CONNECTION-LIFECYCLE']['status']=='dev_verified_bound'
n=next(x['id'] for x in r['backlog'] if x['executable'])
bound=sum(v['status']=='dev_verified_bound' for v in r['implementationUnits'].values())
history=s['historicalCanonicalFilesPreserved']
body=f'''## Native0098 PostGIS 연결 생명주기 재검증 — 2026-11-01

**SCOPED_POSTGIS_LIFECYCLE_CURRENT_REVALIDATED · A-POSTGIS-CONNECTION-LIFECYCLE**. 기준 커밋6a1aeca/0.2.32의 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 확인했습니다. 실제 WAR·297 JAR·런처 입력/클래스와 Native 소스·실행파일 해시를 확인했고 새 루프백 PostGIS와 두 GeoServer 사본에서 검증했습니다. 기존/운영 DB·원본 샘플·OS 신뢰 저장소는 변경하지 않았습니다.

새 DB에서 연결 획득 취소·메타데이터 세션 단절2건을 Debug/Release 각각 통과했습니다. 별도로 Native/고정 JDBC TLS8쌍·JDBC 무응답 인증/TLS 제한 시간2조건·실제 HTTP25건(DB 중단·재시작·연결 종료14,Native TLS5,GeoServer TLS6)을 통과했습니다. 정상 재조회 값 일치, CA/호스트 거부·인증서 교체·잘못된 CA 뒤 같은 프로세스 복구, 비관리자 life_app 역할과 전후 행 해시 동일성을 확인했습니다. Native 연결 종료 취소와 GeoServer 관찰 결과/소요 시간은 구분해 기록했습니다.

변경 없는 PostGIS 의존성 입력·툴체인/lock·실제 로그 해시로 구성 요소34/34와 린트/Format을 재사용했습니다. 현재 Native 공통436/436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/빌드도 입력·로그·산출물 해시로 재사용했습니다. TLS8과 새 환경 의존 생명주기2/2는 새로 실행했습니다. 이전36/36 전체를 새 실행으로 계산하지 않았고 과거 PG50/50·전체 쓰기/복구/UI 검증을 승격하지 않았습니다. Java 검증 도우미의 텍스트 복사 줄바꿈으로 초기 해시가 달라져 원본 바이트를 복원했고 기존 클래스·JDBC 해시가 맞아 재컴파일하지 않았습니다. 기존 양성 JDBC 로그인5초·Native TLS연결2초·무응답 JDBC로그인1초 예산을 유지했습니다.

새 제품 결함/회귀가 없어 제품 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 과거 정본{history}개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일을 보존했습니다. 검증 인증서를 원래 검증용 인증서로 복원하고 소유 Native·두 GeoServer·PostGIS를 종료했습니다. 현재 제한 범위 바인딩은{bound}개입니다. 생성된 다음 실행 단위는 **{n}**입니다.

GeoTools 연결 제한은 풀 대기이고 Native는 전체 연결/초기화 제한이라는 차이, JDBC require와 Native 검증 TLS의 차이, DB 장애의 HTTP 상태/XML, 풀 reload와 새 연결 CA 적용 정책 차이는 남아 있습니다. 풀 동등성·DDL 자동 재발견·전체 WFS 쓰기/복구/UI·확장/community·전체 제품·공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-lifecycle-native0098-20261101/{{RESULT.ko.md,summary.json,native-gates-final.json,component-reuse.json,candidate-http-results.json,tls-results.json,reference-timeouts.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert '## Native0098 PostGIS 연결 생명주기 재검증 — 2026-11-01' not in old;p.write_text(body+old,encoding='utf-8')
(E/'RESULT.ko.md').write_text('# A-POSTGIS-CONNECTION-LIFECYCLE 결과\n\n'+body+'setup.py는 새 검증 전용 클러스터와 CA:false localhost 인증서를 생성합니다. DB 중지/재시작·인증서 변경 전 실제 data_directory·소유 marker를 확인합니다. raw-evidence.zip은 원시 로그/응답/스크립트 바이트를 보존하고 manifest는 공개 검토 사본의 공백 정규화 전후 SHA-256을 연결합니다. private DB/키/CA/인증/서버 runtime 디렉터리는 공개 archive에서 제외했습니다.\n',encoding='utf-8')
cp=read(E/'checkpoint.json');cp.update(next=n,nextReason='First executable item in generated risk/dependency ordering; no inferred next unit.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'nativeSha256':s['nativeSha256'],'userFacingSourceChange':False,'releaseNotesChanged':False,'overallComplete':False})
print(json.dumps({'next':n,'bound':bound,'historicalCanonicalFiles':history}))
