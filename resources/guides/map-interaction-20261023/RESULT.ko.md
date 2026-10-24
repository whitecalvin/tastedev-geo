# 배율·이동·화면 크기별 지도 차등 검증 — 2026-10-23

**INTERACTION_VERIFIED_PARITY_OPEN** · 제품 0.2.22 · main `9049526bf440d113571c5b8e809394bdf8b5e8a0` + 미커밋 소스 · 최종 candidate16.

전체 동등성은 미완료입니다. 고정 지도 33개와 유효 GetFeatureInfo 110개는 모두 일치하지만 확장 지도 17개에 차이가 남습니다. `analyze.py --product-strict`는 종료 코드 **1**, 기존 성공 보존 검사 `--preservation-strict`는 **0**입니다. 보존 검사 통과를 전체 동등성 합격으로 표시하지 않습니다.

## 실제 확인 범위

| 범위 | 결과 |
|---|---|
| 고정 지도 | 33/33, 보이는 RGB·알파 차이 0 |
| 확대·이동·세로 화면·투영 경계 지도 | 91/108 일치, 17개 잔여 |
| 유효 GetFeatureInfo | 기존 60/60 + 확장 50/50 의미 일치 |
| 투영 예외 | 8개 양쪽 모두 WMS 예외. 정상 조회 성공에서 제외. Native NoApplicableCode와 기준의 빈 code 등 원문 차이 보존 |
| 이전 기준 환경 대조 | 32/33. Pk50095의 원래 IFD 구성이 달라 해당 이전 이미지는 재사용하지 않음 |
| 기존 성공 보존 | 234/234. 요청 SHA가 달라지거나 영상/조회가 달라지면 보존 검사 실패 |
| 실제 Admin 두 연결 | 국가·점선 경계·Arc_Sample 총 30개 조작, 지도 12쌍 RGB·알파 0, 조회 3쌍 의미 일치, pageerror 0 |

최종 실행 파일에서 Native 지도·조회 응답 259건을 갱신하고, 요청과 기준 환경이 같은 GeoServer 응답을 재사용했습니다. 유효 제품 사례는 **234/251**입니다. PNG를 디코딩해 보이는 RGB와 알파를 허용 오차 없이 비교하며, 완전 투명 픽셀의 숨은 RGB도 fullRGBAPixels로 별도 기록합니다. GetFeatureInfo는 타임스탬프 외 피처 수·ID·속성·형상 구조를 비교하고, 직렬화 투영 좌표 0.001m/지리 좌표 1e-9도 차이를 구분합니다. 조회의 비트 단위 동일성을 주장하지 않습니다.

지도 요청은 두 연결에 같은 BBOX·레이어·스타일·크기·클릭 격자를 사용했습니다. 실제 화면은 1440×1000과 1100×760에서 확인했습니다. 이동은 동일한 80×45 포인터 이동 후 250ms 정지했으며, 크기 변경은 OpenLayers 이미지 재사용을 고려해 크기 변경 후 처음 보기를 실행했습니다. 최종 candidate16에서 실제 브라우저 30건도 다시 확보했습니다.

## 구현 및 원인 확인

- 실제 TIFF 축소 영상 크기를 전달하여 홀수 크기 Pk50095 IFD를 273×245로 추정하던 오류를 고쳤습니다. 세로 화면이 일치하며 과도한 기본 영상 선택도 제거했습니다.
- 지리 래스터의 전 지구 경도 순환과 Mercator ±85도 바깥 투명 영역, 확대 시 정확한 역변환 분기를 반영했습니다. Arc_Sample 이동/세로/실제 Admin 조작이 일치합니다.
- 기준 서버의 두 단계 읽기 여백을 반영했습니다. 두 번째 여백의 cell-center/corner 해석으로 생기는 9.5/10.5셀 비대칭, 원본 Crop와 출력 사각형의 합집합, 음수 WarpGrid 시작점, 확대 오차 기준 및 float scan을 대조했습니다. Arc_Sample 확대 4,032픽셀과 Img_Sample 확대 8,091픽셀 차이가 각각 **0**이 됐습니다.
- GeoTIFF Warp 계산을 공통 경로로 연결하되 기존 확대 읽기의 정확한 매핑 분기를 보존했습니다. 최적화 후보에서 발생한 기존 배율 회귀는 채택하지 않았고, 최종 234개 성공 보존 검사로 차단했습니다.
- GetFeatureInfo에 작은 조회 캔버스용 형상 축약, 비안티앨리어싱 pure stroke 및 실제 채움 판정, 라벨 전용 점의 기본 심볼/검색 범위, 날짜변경선 세계 복사본을 반영했습니다. ne:world 세로 화면의 잘못 선택되던 국가·경계선을 제거했으며 반환 원본 형상은 보존합니다. 유효 조회 **110/110**이 일치합니다.
- 폴리곤 라벨의 group 옵션을 같은 레이어·텍스트 심볼라이저 범위에서 묶고 작업 한도를 유지했습니다. 여러 줄 기준선·줄 간격·정렬·halo 포함 적합성 검사를 수정했습니다. Upper New York Bay 누락을 실제 기준 렌더러의 클리핑 형상·중심점으로 재현했고, 이동 화면 차이는 poly_landmarks 3,333→11, tiger-ny 3,336→13픽셀로 줄었습니다.
- 작은 Shapefile 조회는 단순한 screen 점유 억제 없이 원래 reader의 작은 형상 처리를 반영합니다.

## 미완료 지도 17개

| 사례 | 레이어 | 보이는 RGB 차이 | 알파 차이 |
|---|---|---:|---:|
| 0-pan-wide | ne:coastlines | 927 | 969 |
| 1-pan-wide | ne:countries | 25 | 32 |
| 4-zoom-in | ne:world | 514 | 501 |
| 4-pan-wide | ne:world | 139 | 124 |
| 6-pan-wide | nurc:Img_Sample | 150 | 0 |
| 7-zoom-in | nurc:Pk50095 | 292 | 0 |
| 13-zoom-in | sf:sfdem | 42 | 0 |
| 15-zoom-in | spearfish | 16 | 0 |
| 17-zoom-in | tiger-ny | 5 | 0 |
| 17-pan-wide | tiger-ny | 13 | 0 |
| 19-pan-wide | tiger:poi | 0 | 6 |
| 19-portrait | tiger:poi | 0 | 9 |
| 20-zoom-in | tiger:poly_landmarks | 6 | 3 |
| 20-pan-wide | tiger:poly_landmarks | 11 | 1 |
| 29-pan-wide | korea-overview-map | 1121 | 1238 |
| edge-antimeridian-ne-coastlines | ne:coastlines | 1732 | 2044 |
| edge-antimeridian-ne-world | ne:world | 4231 | 6329 |

래스터 최근접 셀/float 경계, 글리프·곡선 가장자리, 날짜변경선 형상 처리 및 일부 라벨 배치의 추가 분리가 필요합니다. 예를 들어 DEM 확대는 2,621→42, spearfish 확대는 2,985→16, Img_Sample 이동은 5,034→150픽셀로 줄었지만 아직 일치하지 않습니다. Pk50095 확대는 이전 candidate8의 103픽셀보다 현재 292픽셀로 더 크며 **해결로 표시하지 않았습니다**. 실제 Java WarpGrid와 선택 셀 10개가 일치하는 회귀 근거와 전체 영상 차이를 함께 보존했습니다. 전체 영상 검사를 부분 셀 검사로 대체하지 않습니다.

## 환경·원본·검증 근거

공개 GeoServer 2.27.1 binary ZIP SHA는 `ec8ae7ce759ae4d23fda0147553450d087ab3a4a1d4ad6ebd1a1a928fa5e2d09`입니다. 개발 102의 `/mnt/data/build/tastegeo-map-interaction-20261023`, Java 21.0.12.1, loopback 18943, defaultLocale ko_KR, jts.overlay=ng를 사용했습니다. 프로젝트 원본·Native 복사본·원격 pristine 샘플 **242개 SHA는 모두 보존**됐습니다. 기준 실행 복사본의 QIX 2개 재생성과 datastore dateModified만 별도로 기록했고, 이외 변경은 없습니다.

공개 GeoTools 33.1 소스는 원인 조사에만 사용했습니다. 실제 배포 JAR는 33-SNAPSHOT 이름이므로 소스와 바이너리의 동일성을 주장하지 않으며, 고정된 실제 JAR에서 Reader/Coverage/Query/Label Java probe로 확인했습니다. 공개 배포와 운영의 비교된 288개 공통 JAR는 같고 운영 Oracle JAR 2개는 해당 샘플에서 쓰지 않습니다. 운영 런타임 전체 복사는 승인 검토에서 거부되어 실행하지 않았으며 공개 배포를 사용했습니다.

`coverage.xml`의 nativeFormat만 TIFF로 바꾸는 격리 진단은 고정 지도까지 회귀하여 채택하지 않았습니다. 수정했던 두 복사본 파일은 원문 SHA로 복원했고 reader-policy-restoration.json에 기록했습니다. 원본 샘플이나 운영 설정은 수정하지 않았습니다. Pk50095의 프로젝트/공개 원본 TIFF는 기본 RGB가 같고 IFD 구성이 다르므로 양 서버 모두 동일 프로젝트 TIFF를 사용했습니다.

Rust 1.99.1, 기존 target/release-gate 캐시에서 영향 범위 Debug/Release **각 고유 470 PASS / 기존 8 ignored**입니다. 최종 WMS59+Server266을 두 구성에서 갱신하고 입력 SHA가 같은 Render79+Style32 및 datastore API/GeoTIFF34를 재사용했습니다. 관련 all-targets Clippy, fmt, Native Release build도 통과했습니다. Debug의 샌드박스 소켓/임시 파일 실패 21건은 같은 바이너리로 해당 실패만 재실행해 통과했고 원래 실패 로그도 보존했습니다. Server266은 라이브러리 249와 CLI 바이너리 17개이며, 이를 별도 DB 통합 검증으로 표시하지 않습니다. 전체 workspace·독립 QA·설치·출시 게이트가 아닙니다.

Admin은 BUILD_ID hsG0u-z-mvrOYGsXVAKr7 standalone을 재사용했습니다. 이전 457개 입력과 비교해 package.json/lock 루트 버전 0.2.21→0.2.22만 다르므로 기능 조작 검증 범위의 재사용이며, 현재 버전의 새 production build 합격으로 표시하지 않습니다. 실제 브라우저는 agent-browser 전용 Chrome에서 실제 upstream 응답을 route.fetch로 읽고 수정 없이 전달했습니다. 국가 클릭 countries.56, 경계선 중앙 클릭 양쪽 빈 결과, 래스터 값·형상이 일치합니다.

## 재개와 보존

analysis.json은 전체 요청별 결과이며 responses.json.gz는 HTTP 원문/PNG, browser-*-results.json.gz와 browser-comparison.json은 최종 실제 조작·영상·조회 결과입니다. browser-screenshots.zip은 최종 화면 30개, verification-logs.zip은 검사·진단·실패 이력의 보존본입니다. 실제 runtime·실패 후보·소스 스냅샷·기존 압축본은 프로젝트 resources/verification/map-interaction-20261023에 유지했습니다. fixture 자격 증명은 보존 압축본에서 제외합니다.

input-manifest.json의 소스·실행 파일·검사 로그 SHA와 checkpoint.json의 미완료 범위를 대조한 뒤 RUN.ko.md로 재개합니다. `--preservation-strict`의 기존 성공 보존과 `--product-strict`의 전체 동등성을 구분합니다. 현재 17개 차이는 후속 수정 대상이며 완료/승인으로 승격하지 않습니다.

소유 로컬 프로세스·확인된 기준 GeoServer PID·전용 브라우저를 종료하고 포트 반환을 확인했습니다. 기존 변경·운영 데이터·검증 자료를 보존했고 패키지 생성·설치 시험·운영 배포·커밋/푸시는 하지 않았습니다.
