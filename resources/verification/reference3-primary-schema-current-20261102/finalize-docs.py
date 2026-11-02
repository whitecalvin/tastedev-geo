from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'));sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def save(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
s=read(E/'summary.json');report=read(R/'docs/compatibility/product-roadmap.json');assert report['implementationUnits']['A-REFERENCE3-REVALIDATION']['status']=='dev_verified_bound'
next_id=next(x['id'] for x in report['backlog'] if x['executable'])
body=f'''## Native0.2.33 공통 계약 재검증 — 2026-11-02

**SCOPED_REFERENCE3_COMMON_REVALIDATED · A-REFERENCE3-REVALIDATION**. 기준 커밋{s['baselineCommit'][:8]}, 현재 Native **{s['nativeSha256']}**와 Admin 빌드 **{s['adminBuildId']}**를 격리 환경에서 확인했습니다. 별도 세션이 올린0.2.33의 기존 소스·설치 산출물은 보존했습니다. 기존에 컴파일된 Native는 소스 커밋·현재 Rust 입력·실제 산출물 SHA를 확인해 복사 후 사용했으며, 이 작업에서는 패키지·설치·운영 배포·버전/태그·커푸를 수행하지 않았습니다.

고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9·297JAR·런처 입력을 유지했습니다. 실제 기준 서버로627조건을 비교해597동일/기존 차이30을 유지했고 이전29dc 후보 대비 요청·정규화 판정 변화는0입니다. 공통168·설정117/추가6·카탈로그 HIDE/CHALLENGE/MIXED126/추가6·워크스페이스282·레거시 기본XML6·XML/권한 안전성9를 확인했습니다. 원시 응답과 판정 범위를 구분하며30차이를 새 합격으로 바꾸지 않았습니다. 기존 차이는 WMTS 별칭16·엄격한 네임스페이스 바인딩8·WCS AcceptFormats6으로 분리해 known-differences.json과 B-OWS-DATA-MEDIA-PROFILES에 연결했습니다. 기준 서버의 누락된 어댑터를 따라 지원 별칭을 없애거나 Native의 URI 안전 검사를 완화하지 않습니다.

버전 입력이 달라진 현재 GeoPackage/Server의 Debug412/Release412(각9 ignored)·엄격Clippy를 새로 실행했습니다. WFS/OWS134/134는 GeoPackage가 없는 의존성 폐쇄·소스·도구·잠금파일의 동일 의존 그래프와 버전 메타데이터 차이를 대조해 재사용했습니다. Admin은 원본 앱을 수정하지 않는 artifacts/build 소스 복사본에서380테스트·린트·새 production 개발 빌드를 통과했고, 실제 격리 HTTP63건과 Chromium의 과대 응답·오류 본문·이전 연결 응답 주입3건을 통과했습니다. 전체 화면 업무·설치 인수나 모든 브라우저 합격을 뜻하지 않습니다.

중간 실행의 누락된 고정 probe와 격리 Turbopack junction 제한·검증 래퍼 구문 오류는 근거를 보존하고 실패한 게이트만 재개했습니다. Debug의 소켓 권한10013/로컬JWKS 실패3건은 실제 루프백 권한에서 정확한3건만 재검증해 통과했고, 같은 현재 소스에서 이미 통과한282건을 보존한 채 건너뛰어진 나머지 대상부터 실행했습니다. 통과한 검증은 반복하지 않았습니다. 종료된 검증기에서 남은 소유 Native1개는 전용 실행 파일 절대 경로·부모 종료를 확인해 중지했습니다. 소유 서버·브라우저를 모두 종료했고 기존 소스·샘플·운영 데이터·초안·복구 키·컴파일 캐시·역사적 근거를 보존했습니다. 새 제품 결함/제품 코드 변경은0건이며 사용자용 변경 사항은 추가하지 않았고 기존 출시 원고를 유지했습니다.

현재 공통13단위의 제한 범위 근거를 연결했습니다. PostGIS 조회/연결수명/쓰기, 전체XSD/GML/지도 표현, 전체 Admin 업무, extension/community·다른OS·공식QA·전체제품 완료는 별도입니다. 다음 실행 지점은 생성된 실제 의존성 순서의 **{next_id}**입니다.

근거: resources/verification/reference3-primary-schema-current-20261102/{{RESULT.ko.md,summary.json,candidate-version-transition.json,candidate-delta.json,native-gate-reuse.json,admin-build.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_PLAN.md','IMPLEMENTATION_STATUS.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for n in paths:
 p=R/n;text=p.read_text(encoding='utf-8');assert body.splitlines()[0] not in text;p.write_text(body+text,encoding='utf-8',newline='\n')
(E/'RESULT.ko.md').write_text('# A-REFERENCE3-REVALIDATION\n\n'+body.rstrip()+'\n',encoding='utf-8',newline='\n')
d=read(E/'checkpoint.json');d.update(next=next_id,nextReason='Actual regenerated risk/dependency order; current common scoped qualification only.');save(E/'checkpoint.json',d)
save(E/'documentation-index.json',{'documents':{n:sha(R/n) for n in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':next_id,'wholeProductComplete':False})
print(json.dumps({'next':next_id,'native':s['nativeSha256'],'commonUnits':13}))
