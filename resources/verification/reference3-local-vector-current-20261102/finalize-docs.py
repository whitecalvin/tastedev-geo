from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,x):p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
s=read(E/'summary.json');r=read(R/'docs/compatibility/product-roadmap.json');ids=read(E/'checkpoint.json')['qualifiedCommonUnits']
assert all(r['implementationUnits'][fid]['status']=='dev_verified_bound' for fid in ids)
n=next(x['id'] for x in r['backlog'] if x['executable']);bound=sum(x['status']=='dev_verified_bound' for x in r['implementationUnits'].values())
body=f"""## Native29dc 공통 계약 재검증 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. HEAD{s['baselineCommit'][:8]}/0.2.32의 기존 변경과 로컬 벡터 원본 보호 후보 Native{s['nativeSha256'][:12]}를 소스·실행 파일 SHA로 고정했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 및 원본 트리 동등성을 확인하고 격리된 Server·Admin·GeoServer에서 공통 계약을 재검증했습니다. 운영 서버·DB는 사용하지 않았습니다.

OWS627쌍597일치/기존30차이·이전 Native0784 대비 정규화 판정 변화0, XML/권한/무변경 안전9·공통168·버전설정117+추가6·공개모드126+추가6·워크스페이스282·레거시 기본 XML6·Admin HTTP63/실제 Chromium 응답 주입3을 확인했습니다. 동일 입력의 고정 오라클과 실제 새 고정 서버 응답의 범위를 분리했습니다. 완전한 XML/값/지도 동등성이나 전체 Admin 인수를 뜻하지 않습니다.

현재 소스·산출물 해시가 같은 Server/API/로컬 저장소 Debug442/Release442(각9 ignored)·엄격린트·형식·개발 실행 파일을 재사용했습니다. WFS/OWS는 datastore API 전이 입력이 달라 과거 테스트를 승격하지 않고 Debug{s['freshWfsOgcTestsEach']}/Release{s['freshWfsOgcTestsEach']}·엄격린트를 새로 실행했습니다. Debug 증분 캐시의 하드링크 실패는 컴파일러의 복사 대체 경고로 보존했으며 테스트 실패나 코드 경고로 바꾸어 보고하지 않습니다. Admin380/린트/빌드·도구21은 입력·로그·산출물 해시로 재사용했습니다. 새 제품 결함은 관찰되지 않아 사용자용25언어 변경 사항을 보존하고 불필요한 제품 수정·재빌드를 하지 않았습니다.

현재 후보의 공통13개 계약 바인딩을 갱신했습니다. 유효한 제한 범위 단위{bound}개는 제품 완성률이 아닙니다. 과거 근거 해시와 기존 소스·데이터·샘플·초안/복구 키·캐시를 보존했으며 모든 소유 서버·브라우저가 종료되었습니다. 로컬 원본 보호의2GiB/8파일 한도·추가 쓰기/복구/UI/플랫폼 한계는 이전 근거에 유지합니다. 현재 후보 PostGIS 기본키/연결/쓰기 검증·전체 UI·확장/community·공식QA/제품 전체 완료는 별도입니다.

다음 생성 실행 항목은 **{n}**입니다. 패키지·설치·운영 배포·버전/태그·커푸는 하지 않았습니다.

근거: resources/verification/reference3-local-vector-current-20261102/{{RESULT.ko.md,summary.json,native-gate-reuse.json,candidate-delta.json,checkpoint.json,final-audit.json}}.

"""
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in old;p.write_text(body+old,encoding='utf-8',newline='\n')
(E/'RESULT.ko.md').write_text('# A-REFERENCE3-REVALIDATION\n\n'+body,encoding='utf-8',newline='\n')
cp=read(E/'checkpoint.json');cp.update(next=n,nextReason='Actual generated order; no stage approval wait.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'scope':'Current common-core only; no whole-product or official QA claim.'})
print(json.dumps({'commonUnits':len(ids),'currentlyBoundUnits':bound,'next':n}),flush=True)
