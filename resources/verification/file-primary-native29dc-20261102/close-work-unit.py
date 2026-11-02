from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
idx=read(E/'documentation-index.json')
for n,h in idx['documents'].items():assert sha(R/n)==h,n
assert sha(E/'RESULT.ko.md')==idx['resultSha256']
detail='추가 선언 프로필은 생성 GeoPackage의 WAL을 체크포인트·닫기 후 같은 본체 SHA로 복사하고, 빈 테이블에도 두 서버에 같은 유효 경계값을 지정했습니다. 본체만 복사한 초기 실패와 기본 역전 경계값의 가져오기 거부는 fixture-corrections.json에 보존했습니다. 역전 경계값을 그대로 가져오는 호환성은 C-LOCAL-VECTOR-ADMIN-WORKFLOW의 별도 미검증 항목이며 이번 기본키 계약 통과로 승인하지 않습니다.\n\n'
for name in [*idx['documents'],'resources/verification/file-primary-native29dc-20261102/RESULT.ko.md']:
 p=R/name;text=p.read_text(encoding='utf-8');needle='일반 속성의 순서·정수 폭·구체적인 geometry XSD 타입 차이는'
 assert needle in text and detail not in text
 text=text.replace(needle,detail+needle,1);p.write_text(text,encoding='utf-8',newline='\n')
idx['documents']={n:sha(R/n) for n in idx['documents']};idx['resultSha256']=sha(E/'RESULT.ko.md')
(E/'documentation-index.json').write_text(json.dumps(idx,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
audit=read(E/'final-audit.json');assert audit['result']=='PASS'
for n,h in idx['documents'].items():assert sha(R/n)==h
assert sha(E/'RESULT.ko.md')==idx['resultSha256']
audit['finalDocumentationIndexSha256']=sha(E/'documentation-index.json');audit['fixtureBoundariesExplicit']=True
cleanup=read(E/'owned-temp-cleanup.json');assert cleanup['allOwnedProcessesStopped']
for row in cleanup['removedFiles']:assert not (R/row['deleted']).exists() and sha(R/row['preserved'])==row['sha256']
audit['ownedDuplicateFilesRemoved']=len(cleanup['removedFiles']);audit['ownedDuplicateLogicalBytes']=cleanup['logicalBytesRemoved'];audit['cleanupManifestSha256']=sha(E/'owned-temp-cleanup.json')
(E/'final-audit.json').write_text(json.dumps(audit,indent=2)+'\n',encoding='utf-8')
tasks=R.parents[2]/'agents/dev-01/TASKS.md'
assert tasks.is_file(),tasks
title='## TASTEGEO A-FILE-PRIMARY-KEY-VISIBILITY — 2026-11-02'
old=tasks.read_text(encoding='utf-8');assert title not in old
entry=f'''\n\n{title}

SCOPED_FILE_PRIMARY_KEY_SCHEMA_DEV_VERIFIED. HEAD57116a3d/0.2.32 기존 변경 보존, Native79783ada8c45. 고정 GeoServer3.x 소스43aad8a/WARfbf8bbc9·297JAR·런처 불변. GeoPackage 공개 fid의 minOccurs/nillable 차이1건 수정: AUTOINCREMENT·명시NOT NULL 구분, 내부 물리 비-null/FID/원본 제약 유지. 현재 GeoPackage/Server Debug412/Release412(각9 ignored), 엄격Clippy·형식·개발Release빌드 PASS. 실제 WFS1.0/1.1/2.0 조회42쌍·XSD54응답, absent/false/true/restart·NOT NULL·자동생성/빈 테이블·거부/잘못된값5단계 PASS. 중간410/411 후보·실패근거 보존; 생성 fixture WAL 본체 복사 오류 교정 후 체크포인트한 동일SHA 사용, 빈 테이블은 동일 유효 경계값. 역전 경계값 기본 가져오기와 일반 XSD순서/정수폭/geometry는 별도 백로그. 현재 영수증6094파일·역사2741·원시473·소스1120 검증, Admin380/도구21 해시재사용. 소유서버 종료·원본/운영 데이터/키/캐시 보존, 정지된 자체TMP 중복{len(cleanup['removedFiles'])}파일/{cleanup['logicalBytesRemoved']}바이트만 원본SHA 대조후 정리. 정본 sources/v1.0/tastedev-geo/resources/verification/file-primary-native29dc-20261102/{{RESULT.ko.md,summary.json,checkpoint.json,final-audit.json,owned-temp-cleanup.json}}. 25언어노트·가이드·생성표·상태4문서 갱신. 다음 {idx['next']}; 전체제품 IN_PROGRESS. 패키지·설치·운영배포·버전/태그·커푸 없음.
'''
tasks.write_text(old.rstrip()+entry,encoding='utf-8',newline='\n')
print(json.dumps({'result':'PASS','next':idx['next'],'documentationScopeClarified':True,'ownedDuplicateFilesRemoved':len(cleanup['removedFiles'])}))
