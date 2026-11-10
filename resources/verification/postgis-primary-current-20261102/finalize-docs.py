from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent;read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
s=read(E/'summary.json');report=read(R/'docs/compatibility/product-roadmap.json');assert report['implementationUnits'][s['findingId']]['status']=='dev_verified_bound';next_id=next(x['id'] for x in report['backlog'] if x['executable'])
body=f'''## Native0.2.34 PostGIS 기본키 검증과 검증 범위 수정 — 2026-11-02

**SCOPED_POSTGIS_PRIMARY_KEY_CURRENT_REVALIDATED · A-POSTGIS-PRIMARY-KEY-DISCOVERY**. 기준 커밋{s['baselineCommit'][:8]}/0.2.34와 현재 Native **{s['nativeSha256']}**를 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처와 비교했습니다. 다른 세션의0.2.34 버전 변경은 보존하고, 버전 입력이 달라진 Server 개발 빌드만 기존 target/release-gate 캐시로 수행했습니다. 패키지·설치·운영 배포·버전/태그 변경·커푸는 하지 않았습니다.

중지된 기존 테스트 PostGIS의 control 상태·4771파일 해시·심볼릭 링크 부재를 확인하고 새 private 경로·별도 포트에 복사했습니다. TLS 테스트 인증서도 private 복사본으로 분리했습니다. 원래 클러스터는 시작하거나 변경하지 않았습니다. 복사본의 원래 DB와 Debug fixture는 이름 변경으로 보존하고, 새 테스트 DB에서 비관리자 store_app 역할의 실제 기본키 자동 탐색·INCLUDE 제외·복합키/키 없음 거부·단일 행 수정·FID 안정성·롤백을 Debug/Release 각1건 확인했습니다. 원본·현재 fixture의 행 해시를 대조했습니다.

현재 PostGIS 컴포넌트 Debug28/Release28·엄격Clippy를 통과했습니다. 기본 실행의17 ignored 중 해당 기본키 회귀1건은 각 모드에서 별도 실행했고, 나머지16건의 TLS/연결수명 등 opt-in 조건은 이번 합격으로 올리지 않았습니다. 실제 Native/GeoServer의 WFS1.0·1.1·2.0 전체/FID 조회6쌍에서 ID·전체 속성·기하·건수·선택 메타데이터/CRS가 같았습니다. 익명3쌍은 모두401이며 피처가 노출되지 않았습니다. HTTP18요청과 기준 REST설정4요청을 구분했고, PK1열/INCLUDE2열·일반 역할·전후 행 동일과 소유 프로세스 종료를 확인했습니다.

로드맵 검증 도구가 서버 전용 단위에도 Admin3게이트를 강제하고, 입력이 이미 달라진 과거 산출물 전체를 반복 검사하던 문제를 수정했습니다. 기본 server-admin 계약은 유지하며, 명시적인 server-only 프로필은 백엔드 경로·컴포넌트 게이트·사유·동일한 영수증 프로필을 요구합니다. 앱/UI 경로와 미등록 프로필은 거부합니다. 입력 불일치는 산출물 재사용을 승인하지 않고 즉시 무효화하며, 현재 입력이면 산출물 해시를 계속 검사합니다. 기존21+새5=26회귀가 통과했습니다. 이 단위는 Admin 테스트·빌드·UI 성공을 선언하지 않습니다.

공유 캐시의 다른 빌드 잠금 오류32는 보존하고 잠금을 강제로 풀지 않은 채 실패 지점만 재개했습니다. PostgreSQL 진단의 CP949 출력 처리도 검증 스크립트에만 반영했습니다. 새로운 애플리케이션 결함은0건이며 내부 검증 정책만 수정했으므로 사용자용 출시 항목을 만들지 않고 기존 원고를 유지했습니다. 0.2.33 공통13계약은 해당 후보의 역사적 근거로 보존하며0.2.34에 자동 승격하지 않았습니다.

복합키 전체FID·스키마/GML·연결 중단/TLS/취소·WFS 쓰기/잠금/복구·Admin 전체 업무·다른OS·공식QA·전체제품 완료는 별도입니다. 다음 생성 실행 지점은 **{next_id}**입니다.

근거: resources/verification/postgis-primary-current-20261102/{{RESULT.ko.md,summary.json,results.json,discovery-gates.json,pg-proof.json,tool-fix.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_PLAN.md','IMPLEMENTATION_STATUS.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for n in paths:
 p=R/n;text=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in text;p.write_text(body+text,encoding='utf-8',newline='\n')
(E/'RESULT.ko.md').write_text('# '+s['findingId']+'\n\n'+body.rstrip()+'\n',encoding='utf-8',newline='\n')
d=read(E/'checkpoint.json');d.update(next=next_id,nextReason='Actual current0.2.34 source/tool dependency order; previous033 common receipts remain historical.');save(E/'checkpoint.json',d);save(E/'documentation-index.json',{'documents':{n:sha(R/n) for n in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':next_id,'wholeProductComplete':False});print(json.dumps({'next':next_id,'version':'0.2.34','backendOnly':True}),flush=True)
