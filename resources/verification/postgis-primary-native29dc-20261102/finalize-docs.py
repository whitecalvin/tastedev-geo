from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
r=read(R/'docs/compatibility/product-roadmap.json');assert r['implementationUnits']['A-POSTGIS-PRIMARY-KEY-DISCOVERY']['status']=='dev_verified_bound'
n=next(x['id'] for x in r['backlog'] if x['executable']);bound=sum(x['status']=='dev_verified_bound' for x in r['implementationUnits'].values());history=len(read(E/'preservation-reuse.json')['historicalCanonicalFiles'])
body=f'''## Native29dc PostGIS 조회 연속 재검증 — 2026-11-02

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 HEAD57116a3/0.2.32·현재 Native29dcff7b의 소스/실행파일, 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 확인했습니다. 소유 격리 PostGIS 경로/마커/빈 포트를 확인한 뒤 기존 fixture를 비관리자 store_app 역할로 조회하고 새 격리 GeoServer와 비교했습니다. 운영 DB/데이터는 연결하거나 수정하지 않았습니다.

WFS1.0/1.1/2.0 전체/FID 조회6쌍에서 ID·전체 속성·기하·건수·조회 메타데이터/CRS가 일치했습니다. 익명3쌍은 모두401이며 피처가 노출되지 않았습니다. 실제 HTTP18요청과 기준 REST준비4요청을 구분했습니다. 기본키1열/INCLUDE2열·관리 권한 없음·전후 행 해시 동일을 확인하고 소유 Native/GeoServer/PostGIS를 종료했습니다.

새 결함/제품 소스 변경이 없어 직전 현재 Server/API/로컬442/442(각9ignored)와 WFS/OWS134/134(미실행0)·Clippy/Format/개발 실행파일과 현재 동일 입력의 공통 계약·Admin380/린트/빌드를 해시로 재사용했습니다. 로컬 원본 보호의25언어 사용자 원고를 보존했습니다. 과거 정본{history}개·샘플·기존 변경·데이터·복구 키·캐시도 유지했습니다. 공통13개+로컬 기본키1개+이번 PostGIS 조회를 포함해 현재 제한 범위 바인딩은{bound}개이며 제품 완성률이 아닙니다.

복합키/키 없는 관계 전체FID·WFS2 FEATUREID별칭·전체스키마/GML·PostGIS 연결 중단/TLS/취소·쓰기/잠금/롤백/복구·전체UI·확장/community·공식QA/전체제품 완료는 별도입니다. 이전 후보의 전체 검증을 새 후보에 자동 승격하지 않았습니다. 다음 생성 항목은 **{n}**이며 단계별 추가 승인 없이 이어갈 대상으로 기록합니다. 패키지/설치/운영배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/postgis-primary-native29dc-20261102/{{RESULT.ko.md,results.json,pg-proof.json,reuse-binding.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in old;p.write_text(body+old,encoding='utf-8',newline='\n')
(E/'RESULT.ko.md').write_text('# A-POSTGIS-PRIMARY-KEY-DISCOVERY\n\n'+body,encoding='utf-8',newline='\n')
cp=read(E/'checkpoint.json');cp.update(next=n,nativeSha256=read(E/'artifact-reuse.json')['sha256'],nextReason='Actual generated dependency/risk order.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'wholeProductComplete':False})
print(json.dumps({'bound':bound,'next':n,'history':history}),flush=True)
