from pathlib import Path
import hashlib,json
R=Path.cwd();E=Path(__file__).resolve().parent
read=lambda p:json.loads(p.read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
save=lambda p,x:p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
s=read(E/'summary.json');r=read(R/'docs/compatibility/product-roadmap.json');assert s['status']=='SCOPED_GEOTIFF_ANCHOR_CURRENT_REVALIDATED'
assert r['implementationUnits']['A-GEOTIFF-PIXEL-ANCHOR']['status']=='dev_verified_bound'
n=next(x['id'] for x in r['backlog'] if x['executable']);bound=sum(v['status']=='dev_verified_bound' for v in r['implementationUnits'].values());history=s['historicalCanonicalFilesPreserved']
body=f'''## Native0098 GeoTIFF 픽셀 기준 재검증 — 2026-11-01

**SCOPED_GEOTIFF_ANCHOR_CURRENT_REVALIDATED · A-GEOTIFF-PIXEL-ANCHOR**. 기준 커밋ed9f575/0.2.32의 Native0098e374를 소스·실행파일 해시 확인 후 그대로 사용했습니다. 고정 GeoServer3.1.0-SNAPSHOT 소스43aad8a/WAR fbf8bbc9와 실제 WAR·297 JAR·런처 입력/클래스를 확인했습니다. 새 격리 카탈로그/루프백 Server·GeoServer에서 기존 검증 TIFF4종을 원본 바이트·해시 그대로 복사해 비교했고 운영 서버/데이터·원본 샘플은 변경하지 않았습니다.

Area·Point·Point와 같은 경계의 Area·NaN fixture를 사용해 지도8쌍의 RGB/알파 차이0, GetFeatureInfo24쌍의 피처 값 일치, WCS2 값8쌍/실제 셀 경계8쌍 일치를 확인했습니다. 원본 TIFF4개의 raster type·scale/tiepoint·실제 셀 경계가 기준 카탈로그와 일치합니다. Point의 중심 tiepoint126/38은0.25도 셀의 반 픽셀0.125도를 보정해 외곽125.875/38.125가 되며 같은 외곽 Area와 양쪽 렌더링도 같습니다. 이전 후보의 선택 GFI와 변화0입니다. 서비스 HTTP80요청은 양쪽에서 새로 실행했고 과거 응답은 재사용하지 않았습니다.

같은 소스/의존성/툴체인·실제 로그/산출물 해시로 현재 GeoTIFF/COG 구성 요소28/28·린트/Format·Native 공통436/436(각 ignored8)·Clippy·Format·Release 실행파일과 Admin380/린트/빌드를 재사용했습니다. 과거18/18 전체 HTTP receipt의 후보 해시를 바꾸어 승격하지 않았습니다. 새 제품 결함·회귀가 없어 실행 소스와25언어 사용자 변경 사항 원고는 유지했습니다. 기준 WCS2의 GDAL_NODATA 정수형 문자열0.0 경고는 진단으로 보존하고 전체 NoData/태그 메타데이터 동등성으로 계산하지 않았습니다.

과거 정본{history}개·원본/샘플242·기존 변경·초안/복구 키·캐시·이전 실행파일·검증 원본을 보존했고 소유 Native/GeoServer를 종료했습니다. 현재 제한 범위 바인딩은{bound}개입니다. 생성된 다음 실행 단위는 **{n}**입니다. 회전/일반 affine·넓은 CRS/포맷·전체 coverage payload/태그·WCS1 어댑터·community COG 설정/UI·전체 제품/공식 QA는 미완료입니다. 패키지·설치·운영 배포·버전/태그·커밋/푸시는 실행하지 않았습니다.

근거: resources/verification/geotiff-anchor-native0098-20261101/{{RESULT.ko.md,summary.json,differential-analysis.json,current-results.json,current-wcs2.json,component-reuse.json,raw-evidence-manifest.json,checkpoint.json,final-audit.json}}.

'''
paths=['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md','docs/PRODUCT_COMPLETION_PLAN.md']
for name in paths:
 p=R/name;old=p.read_text(encoding='utf-8');assert '## Native0098 GeoTIFF 픽셀 기준 재검증 — 2026-11-01' not in old;p.write_text(body+old,encoding='utf-8')
(E/'RESULT.ko.md').write_text('# A-GEOTIFF-PIXEL-ANCHOR 결과\n\n'+body+'raw-evidence.zip은 공개 스크립트/기록·원본 TIFF4개·실제 HTTP응답80개의 바이트를 보존합니다. manifest는 원시/공개 검토용 공백 정규화 사본의 SHA-256을 연결합니다. 인증/auth.json·Native runtime·GeoServer data_dir는 공개 묶음에서 제외했습니다. 새 검증은 지도 RGBA·선택 피처 배열·WCS2 수치/유효 경계 범위이며 이미지 압축 바이트나 전체 coverage 메타데이터 일치를 주장하지 않습니다.\n',encoding='utf-8')
cp=read(E/'checkpoint.json');cp.update(next=n,nextReason='First executable unit in generated risk/dependency order.');save(E/'checkpoint.json',cp)
save(E/'documentation-index.json',{'documents':{name:sha(R/name) for name in paths},'resultSha256':sha(E/'RESULT.ko.md'),'next':n,'nativeSha256':s['nativeSha256'],'userFacingSourceChange':False,'releaseNotesChanged':False,'overallComplete':False})
print(json.dumps({'next':n,'bound':bound,'historicalCanonicalFiles':history}))
