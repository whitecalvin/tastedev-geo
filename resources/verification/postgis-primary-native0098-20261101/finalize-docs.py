"""Align current status with the freshly generated dependency order."""
from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
save=lambda p,x:p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
s=read(E/'summary.json');r=read(R/'docs/compatibility/product-roadmap.json')
assert s['status']=='SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED'
assert r['implementationUnits']['A-POSTGIS-PRIMARY-KEY-DISCOVERY']['status']=='dev_verified_bound'
n=next(x['id'] for x in r['backlog'] if x['executable'])
bound=sum(v['status']=='dev_verified_bound' for v in r['implementationUnits'].values())
history=len(read(E/'preservation-reuse.json')['historicalCanonicalFiles'])
body=f'''## Native0098 PostGIS 기본키·WFS 조회 재검증 — 2026-11-01

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋b966eb8/0.2.32의 Native0098e374를 소스·실행파일 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 실제 WAR·297 JAR·런처 입력/클래스를 확인했습니다. 소유 PostGIS의 절대 경로·마커·종료 기록·빈 포트를 확인한 뒤 기존 검증 전용 fixture를 조회했고 GeoServer는 새 격리 data_dir에서 실행했습니다. 운영 연결·데이터는 사용하지 않았습니다.

WFS1.0·1.1·2.0 전체/FID 조회6조건에서 피처 ID·전체 속성·좌표·건수와 선택한 조회 메타데이터/CRS가 일치했습니다. 버전별 익명3조건은 양쪽401이며 피처 데이터가 노출되지 않았습니다. 실제 WFS HTTP18요청과 GeoServer REST준비4요청을 구분합니다. 기본키1열·INCLUDE2열과 비관리자 store_app 역할을 확인했고 전후 행 해시는 동일합니다. 이전 Native38의 선택된 피처/메타데이터/상태와 변화0이며 소유 Native·GeoServer·PostGIS를 모두 종료했습니다.

새 제품 결함·회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 동일 입력의 현재 Native Debug436/Release436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/프로덕션 빌드는 실제 소스·로그·산출물 해시로 재사용했습니다. 통과한 검증을 다시 컴파일하거나 반복 실행하지 않았습니다. 공통13개·COG1개와 이번 기본키 계약을 포함한 현재 제한 범위 바인딩은{bound}개입니다.

과거 정본{history}개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·검증 fixture를 보존했습니다. PostGIS 연결 생명주기·전체 쓰기/잠금/롤백/복구·삭제 전체UI·과거 PixelIsPoint 전체HTTP를 이번 합격으로 승격하지 않았습니다. 복합키/키 없는 관계의 전체 FID 지원, WFS2 FEATUREID 별칭, 전체 JSON/XML/GML 스키마·인증 challenge/오류 본문 동등성·확장/community·전체 제품·공식 QA는 미완료입니다. 생성된 다음 실행 단위는 **{n}**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/postgis-primary-native0098-20261101/{{RESULT.ko.md,summary.json,results.json,pg-proof.json,candidate-delta.json,reuse-binding.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert '## Native0098 PostGIS 기본키·WFS 조회 재검증 — 2026-11-01' not in old;p.write_text(body+old,encoding='utf-8')
(E/'RESULT.ko.md').write_text('# A-POSTGIS-PRIMARY-KEY-DISCOVERY 결과\n\n'+body+'원시 응답·실행 로그는 raw-evidence.zip의 원래 바이트와 SHA-256으로 보존했습니다. 공개 검토용 텍스트는 줄 끝 공백을 정규화하고 원시/검토 해시를 별도로 연결했습니다. private/reference runtime·인증·DB 환경 파일은 공개 근거에서 제외했습니다.\n',encoding='utf-8')
cp=read(E/'checkpoint.json');cp.update(next=n,nativeSha256=s['nativeSha256'],nextReason='First executable item in generated risk/dependency order; read-only primary-key scope does not qualify connection lifecycle.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'nativeSha256':s['nativeSha256'],'overallComplete':False})
print(json.dumps({'next':n,'bound':bound,'historicalCanonicalFiles':history}))
