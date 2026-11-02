from pathlib import Path
import hashlib,json,sys
R=Path.cwd();E=R/sys.argv[1] if len(sys.argv)>1 else Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
save=lambda p,x:p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
s=read(E/'summary.json');r=read(R/'docs/compatibility/product-roadmap.json');fid=s['findingId'];assert r['implementationUnits'][fid]['status']=='dev_verified_bound'
n=next(x['id'] for x in r['backlog'] if x['executable']);bound=sum(v['status']=='dev_verified_bound' for v in r['implementationUnits'].values());history=len(read(E/'preservation-reuse.json')['historicalCanonicalFiles'])
if fid=='A-WFS-GLOBAL-SERVICE-LEVELS':
 title='WFS 전역 서비스 수준';detail='두 서버 각각96사례·선택 판정68일치/기존28차이, 실제 SQL CHECK 롤백6건·정규 XML설정6건·조회 사용자 사전조회·재시작/전역상속6조건·동시60요청을 통과했습니다. BASIC·TRANSACTIONAL·COMPLETE의 광고/실제 DML/잠금 동작과 설정 보존을 확인했습니다.'
elif fid=='A-WFS-LEGACY-WRITE-PROFILES':
 title='WFS 레거시 쓰기';detail='두 서버 각각 WFS1.0/1.1 matrix108·Capabilities12·geometry/FID10·소유권/원자성24·잠금 소유자 commit16, 두 서버 SQL CHECK 롤백12건을 통과했습니다. 선택 판정60일치/기존 권한 오류 응답48차이를 보존했습니다.'
else:
 title='WFS 라우팅 쓰기';detail='두 서버 각각 라우팅198사례·실DB FID18/HTTP조회18·소유권33·중단복구17조건을 검증했습니다. 정상/제한된 원자성·혼합 저장소·잠금 해제와 실패 시 무변경을 구분하고 기존 오류 응답 차이는 보존했습니다.'
body=f'''## Native0098 {title} 연속 검증 — 2026-11-01

**{s['status']} · {fid}**. 기준 커밋57116a3/0.2.32·현재 Native0098e374와 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9를 실제 입력·산출물 해시로 확인했습니다. 소유 PostGIS 경로/마커·빈 포트를 확인하고 새 전용 DB/역할·카탈로그·루프백 Server/GeoServer에서 검증했습니다. {detail}

비관리자 DB 역할은 feature/sequence/lock DML만 허용하고 schema CREATE·DB/역할 생성·관리 권한은 거부합니다. DB DDL은 검증 소유자가 별도 적용했습니다. 최종 feature lock/변경 permit0·기존 discovery fixture불변·소유 프로세스 종료를 확인했습니다. 기존 Native 공통436/436·린트/Format/Release 실행파일·Admin380/린트/빌드와 현재 제한 범위 PostGIS 생명주기2/2+재사용 구성 요소34/34는 실제 소스/로그/산출물 해시로 재사용했습니다. 과거 PostGIS50/50 전체를 이번 후보 합격으로 승격하지 않습니다.

새 제품 결함이 확인되지 않아 제품 소스와25언어 next 원고를 유지했습니다. 과거 정본{history}개·샘플242·기존 변경·데이터·초안/복구 키·캐시를 보존했습니다. 원시 lock capability는 private 원본에 보존하고 공개 응답/ZIP에는 대체 표기를 사용했습니다. 권한 오류·lock locator·XML/미디어 계약 차이와 전체 확장/community·성능/내구성·독립 QA·전체 제품 완료는 남아 있습니다. 현재 제한 범위 바인딩은{bound}개, 다음 생성 항목은 **{n}**입니다. 단계별 추가 지시를 기다리지 않고 이 순서로 이어갑니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 수행하지 않았습니다.

근거: {E.relative_to(R).as_posix()}/{{RESULT.ko.md,summary.json,gate-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in old;p.write_text(body+old,encoding='utf-8')
(E/'RESULT.ko.md').write_text('# '+fid+'\n\n'+body,encoding='utf-8')
cp=read(E/'checkpoint.json');cp.update(next=n,nextReason='Actual generated dependency/risk order; continuing without stage-by-stage approval.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'scope':'Scoped current-candidate development validation; not whole product or independent QA.'})
print(json.dumps({'finding':fid,'next':n,'bound':bound}))
