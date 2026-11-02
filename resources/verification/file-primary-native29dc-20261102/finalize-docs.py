from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
s=read(E/'summary.json');report=read(R/'docs/compatibility/product-roadmap.json')
assert report['implementationUnits'][s['findingId']]['status']=='dev_verified_bound'
next_id=next(x['id'] for x in report['backlog'] if x['executable'])
body=f'''## GeoPackage 공개 기본키 XSD 수정 — 2026-11-02

**SCOPED_FILE_PRIMARY_KEY_SCHEMA_DEV_VERIFIED · A-FILE-PRIMARY-KEY-VISIBILITY**. HEAD{s['baselineCommit'][:8]}/0.2.32의 기존 변경을 보존하고 Native29dc 후보에서 노출한 fid가 필수·비-null로 선언되는 차이를 실제 고정 GeoServer3.x 응답으로 확인했습니다. 고정 기준은3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처이며 버전을 바꾸지 않았습니다.

GeoPackage 공개 스키마는 원본의 AUTOINCREMENT 자동 생성과 명시적 NOT NULL 선언을 함께 따릅니다. 자동 생성 키 또는 INTEGER PRIMARY KEY만 선언한 키는 long/minOccurs0/maxOccurs1/nillable true, 자동 생성이 아닌 명시적 NOT NULL 키는 long/minOccurs1/maxOccurs1/nillable false로 맞췄습니다. 내부 물리 스키마의 기본키 비-null 제약·실제 FID·원본 파일은 바꾸지 않습니다. 공개 디스크립터만 조정하며 원본 버전 고정·취소·읽기 전용·2GiB/8파일 제한을 유지합니다.

GeoPackage/Server Debug412·Release412(각9 ignored), 엄격 Clippy·형식·개발 Release 빌드가 현재 소스로 통과했습니다. 중간 구현의410/린트는 명시적 NOT NULL 오라클 확인 후 무효화했으며 현재 소스의 성공처럼 합치지 않았습니다. 무효화된 소유 Release 작업만 중단하고 캐시를 보존해 최초 무효화 지점부터 재개했습니다. 최종 개발 후보는 **{s['nativeSha256']}**입니다. 이전29dc 실행 파일과 모든 실패/중간/정상 근거를 보존했습니다.

실제 두 서버에서 WFS1.0·1.1·2.0 조회42쌍 일치, 기본키 전체 선언을 포함한 XSD54응답을 확인했습니다. 명시적 false→true→false→true/재시작, 설정 항목이 없는 기본값, NOT NULL 유무·AUTOINCREMENT·비어 있는 자동 생성 테이블을 구분했습니다. 조회 사용자403·잘못된 불리언400 이후 값/카탈로그 버전 불변을5단계에서 확인했습니다. 원본 GeoPackage와 각 검증 복사본의 전후 SHA가 동일하고 소유 서버는 모두 종료됐습니다. 새로운 스키마 동작은 사용자 안내 및 기존 내용을 보존한25언어 출시 원고에 반영했습니다.

일반 속성의 순서·정수 폭·구체적인 geometry XSD 타입 차이는 여전히 존재하며 B-LOCAL-VECTOR-TYPES-ENCODINGS에 근거와 함께 연결했습니다. 기존 V2의 필드 이름/타입/순서는 이전 검증 원본과8조건이 같았지만, 이를 전체 스키마/GML 동등성으로 보고하지 않습니다. Admin380/린트/빌드·도구21은 불변 입력·산출물 해시로 재사용했으며 전체 UI/쓰기·운영·다른 OS·공식QA·제품 전체 완료는 별도입니다.

근거: resources/verification/file-primary-native29dc-20261102/{{RESULT.ko.md,confirmed-pk-schema-defect.json,reference-pk-declarations.json,summary.json,final-runtime-final.json,final-schema-differences.json,checkpoint.json,final-audit.json}}. 현재 소스에 맞춰 생성 로드맵을 갱신한 다음 실행 지점은 **{next_id}**입니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in old;p.write_text(body+old,encoding='utf-8',newline='\n')
(E/'RESULT.ko.md').write_text('# '+s['findingId']+'\n\n'+body,encoding='utf-8',newline='\n')
d=read(E/'checkpoint.json');d.update(next=next_id,nextReason='Actual regenerated candidate/dependency order; scoped PK correction only.');save(E/'checkpoint.json',d)
save(E/'documentation-index.json',{'documents':{n:sha(R/n) for n in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':next_id,'wholeProductComplete':False})
print(json.dumps({'finding':s['findingId'],'native':s['nativeSha256'],'next':next_id}),flush=True)
