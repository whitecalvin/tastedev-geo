from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
s=read(E/'summary.json');report=read(R/'docs/compatibility/product-roadmap.json');fid=s['findingId'];assert report['implementationUnits'][fid]['status']=='dev_verified_bound'
n=next(x['id'] for x in report['backlog'] if x['executable']);native=s['nativeSha256'][:12]
body=f'''## 로컬 벡터 원본 세대·조회 보호 — 2026-11-02

**{s['status']} · {fid}**. 기준 HEAD{s['baselineCommit'][:8]}/0.2.32의 기존 변경을 유지하고 새 Native{native}를 개발 빌드했습니다. 수정 전 Native0784에서는 GeoPackage 원본 스키마 변경 후에도 이전 스키마의 조회가 성공하고 PRJ 변경이 감지되지 않는 문제를 실제 격리 HTTP로 재현했습니다. 운영 연결·데이터는 사용하지 않았습니다.

Shapefile(SHP/DBF/SHX/PRJ/선택 CPG)와 GeoPackage(DB/WAL/저널)는 제한된 비공개 불변 복사본에서 스키마·인덱스·행을 함께 읽습니다. 원본 경로/실제 파일 ID·크기/수정 시각·존재 여부·SHA-256을 검사해, 원본이 바뀌면 이전 인스턴스의 스키마/쿼리를 거부합니다. 기존 작은 CPG/PRJ 제한은 복사 전에 적용합니다. 내용 검사는 실행기 밖에서64KiB 단위로 취소를 확인하며, 연결 종료·SQL VM 취소와 마지막 복사본 참조 해제를 처리합니다. 원본에 쓰지 않습니다.

Debug442/Release442(각9 ignored), 적용4패키지 엄격 Clippy·cfg(test) 변경 대상 재린트·Format·개발 Release 빌드가 통과했습니다. 실제 HTTP에서 DescribeFeatureType이 이전 카탈로그 XSD를 반환하는 추가 결함을 수정하고, 서버302건은 Debug/Release에서 다시 검증했습니다. 바뀌지 않은 API·로컬 저장소140건은 입력·의존성·기존 결과를 확인해 재사용했습니다. 잘못된 RTree 선언을 허용하거나 값/기하/행 수 검증을 약화하지 않고, 기존 인스턴스 거부→재열기 후 원래 검증을 수행하도록 테스트를 조정했습니다. Debug 샘플 등록은 원본 SHA 검사가 포함된 비최적화 실행에서 단독42.61초/408을 기록해 해당 정확성 fixture만120초로 분리했고, 제품과 Release의30초 제한·모든 원래 검증은 유지했습니다. 나머지284건은 테스트 함수 외 바이트 일치로 유지하고 실패한 한 건과 미실행 대상을 재개했습니다. 초기 소켓 권한·408·테스트 조정 오류와 로그도 보존했습니다.

고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처를 확인하고 새 루프백 두 서버로 검증했습니다. WFS1.0/1.1/2.0 정상/재열기 피처30쌍 일치·변경 후 스키마/조회54요청 차단·조회 사용자 재읽기403·명시적 재읽기·연결 종료 후 정상 응답을 확인했습니다. 데이터 디렉터리 프로필에서 중단 후 재시작3쌍을 추가했으며, 이미 성공한9쌍/12차단은 그대로 이어받았습니다. 영속 프로필6쌍/12차단·재읽기503은 별도 근거로 보존합니다. 열린 Windows 파일은 MoveFileEx가 아닌 ReplaceFileW+원본 백업으로 교체했습니다. 바이트가 같은 SHP/DBF/SHX/PRJ 교체, CPG 추가/제거, SHX 누락과 GPKG 스키마 변경을 포함합니다. 커밋된 WAL/체크포인트·수정 시각을 복구한 동크기 변경·파일 ID·취소·복사본 수명은 Rust에서 검증했습니다. GeoServer의 원본 교체 중 오류 상태와 완전 동등하다는 주장은 하지 않습니다. Native는 과거 메타데이터와 새 파일의 결합을 거부하는 보호 정책을 적용합니다.

사용자 변경 사항25언어와 운영 가이드를 반영했습니다. Admin380/린트/빌드·로드맵 도구21은 현재 입력/로그/산출물 해시로 재사용했으며 새 전체 브라우저 업무 인수는 하지 않았습니다. 샘플 원본과 역사 근거{s['historicalFilesPreserved']:,}개·기존 변경·초안/복구 키·캐시를 보존하고 소유 두 서버를 종료했습니다. 이전 후보의 전체 성공을 새 후보에 자동 승격하지 않습니다.

범위는 정규화된 로컬 벡터 경로·스토어당8파일/2GiB입니다. 논리적 백업 묶음의 일관성, 상위 별칭/마운트 전환, 프로세스 강제 종료 후 자동 임시 회수, 전체 SQL 취소 지연 SLO, 전체 파일 쓰기·Admin·래스터·다른 OS·전체 제품·공식 QA는 미완료입니다. 다음 생성 실행 항목은 **{n}**입니다. 패키지·설치·업그레이드·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/local-vector-source-20261102/{{RESULT.ko.md,summary.json,contract-map.json,after-results.json,schema-debug-gate.json,schema-release-gate.json,gate-reuse.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in old;p.write_text(body+old,encoding='utf-8',newline='\n')
(E/'RESULT.ko.md').write_text('# '+fid+'\n\n'+body,encoding='utf-8',newline='\n')
cp=read(E/'checkpoint.json');cp.update(next=n,nextReason='Actual generated risk/dependency order; current unit is scoped, not completion of stageA or whole product.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'wholeProductComplete':False})
print(json.dumps({'finding':fid,'native':native,'next':n}),flush=True)
