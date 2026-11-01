"""Publish scoped results only after the gates and generated roadmap are available."""
from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
save=lambda p,x:p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
s=read(E/'summary.json');r=read(R/'docs/compatibility/product-roadmap.json')
assert s['status']=='SCOPED_REFERENCE3_COMMON_REVALIDATED'
n=next(x for x in r['backlog'] if x['executable']);bound=sum(v['status']=='dev_verified_bound' for v in r['implementationUnits'].values())
body=f'''## Native0098 공통 계약 재검증 — 2026-11-01

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋cde8a9c/0.2.32의 Native0098e374를 재빌드하지 않고 실제 소스·실행파일 해시로 확인했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 WAR·297 JAR·런처 입력을 확인하고 격리 Server·Admin·GeoServer에서 검증했습니다. 운영 서버·데이터는 변경하지 않았습니다.

실제 OWS627쌍은597일치·기존30차이이며 이전 후보 대비 선택 요청·정규화 판정 변화는0입니다. XML/권한/무변경 안전9·공통168·설정117+추가6·HIDE/CHALLENGE/MIXED126+추가6·워크스페이스282·레거시 기본 XML6·현재 후보 Admin HTTP63/응답 주입 Chromium3을 확인했습니다. 새 제품 회귀는 확인되지 않았고30차이는 그대로 남아 있습니다. 전체 XML/스키마/렌더링 동등성으로 확대하지 않습니다.

Native Server/WFS/OGC-common Debug436/Release436(각 ignored8)·Clippy·Format을 통과했습니다. Release 첫 컴파일의 LLVM 메모리 부족 로그를 보존하고 동시 컴파일을2에서1로 줄여 Release부터 재개했으며 성공 Debug를 반복하지 않았습니다. Release 소켓 제한/IdP 조회 실패3건은 원 로그와 성공298건을 보존한 뒤 격리 루프백 접근이 가능한 환경에서 해당3건과 미실행 WFS118건·Server 바이너리17건만 재개했습니다. 동일 입력의 Native Release 실행파일·COG 구성 요소28/28·Admin380/린트/프로덕션 빌드와 도구21은 실제 입력·산출물 해시로 재사용했습니다. 사용자 영향 소스 변경이 없어25언어 next 원고를 보존했습니다.

과거 정본1601개·원본/샘플242·기존 변경·초안/복구 키·캐시를 보존했고 소유 검증 프로세스는 종료했습니다. 새 공통13개와 기존 COG 계약을 포함한 현재 제한 범위 바인딩은{bound}개입니다. PostGIS 연결 생명주기·전체/FID6·WFS쓰기/잠금/롤백·삭제 전체UI와 과거 PixelIsPoint 전체 HTTP 검증을 이번 후보 합격으로 승격하지 않았습니다. 전체 제품·확장/community·독립 QA는 미완료입니다. 생성된 다음 실행 단위는 **{n['id']}**입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/reference3-cog-current-20261101/{{RESULT.ko.md,summary.json,native-gates-final.json,prior-current-comparison.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert '## Native0098 공통 계약 재검증 — 2026-11-01' not in old;p.write_text(body+old,encoding='utf-8')
(E/'RESULT.ko.md').write_text('# A-REFERENCE3-REVALIDATION 결과\n\n'+body+'원시 근거는 raw-evidence.zip 및 manifest의 SHA-256으로 연결했습니다. 공개 검토 사본은 줄 끝 공백만 정규화하며 raw/review 해시를 별도로 보관합니다. 인증·연결 비밀·runtime 상태 디렉터리는 공개 묶음에서 제외했습니다.\n',encoding='utf-8')
cp=read(E/'checkpoint.json');cp.update(next=n['id'],nextReason='First executable unit in generated risk/dependency order; not inferred from adjacent changes.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n['id'],'newNativeSha256':s['nativeSha256'],'scope':'Current common development qualification only; no package/install/deployment or full-product completion.'})
print(json.dumps({'next':n['id'],'bound':bound}))
