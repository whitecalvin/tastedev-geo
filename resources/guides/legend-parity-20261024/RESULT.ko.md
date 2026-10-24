# WMS 범례 렌더링과 Admin 전환 검증

**DEV_VERIFIED_LEGEND_PARITY** · 0.2.25 · main `9ad7aa4` + 이 작업의 미커밋 변경. 패키지·설치 시험·운영 배포·커밋/푸시는 수행하지 않았습니다.

## 결과

| 범위 | 결과 | 근거 |
| --- | --- | --- |
| 기존 범례14 + 확장15 | 29/29, 크기·원본 RGB·알파 차이0 | [최종 비교](legend-comparison.json), [실제 요청·응답](final-legends.json) |
| 미등록 스타일 | 2/2 HTTP 상태·XML 예외 코드 일치 | 같은 비교 파일 |
| 기존 스타일 이름 해석 | 48/48 PASS | [계약48](final-analysis.json), [응답](final-matrix.json) |
| 기존 지도·조회 | 유효251/251 보존, Native HTTP259 갱신 | [분석](analysis.json), [원문](responses.json.gz) |
| 실제 Admin 두 연결 | 18/18 PASS, uncaught pageerror0 | [브라우저](legend-browser.json) |
| Admin 실제 범례 PNG | 기본·원본 SLD·편집 스타일·상세4쌍 RGB/알파 차이0 | [PNG 비교](legend-browser-comparison.json) |
| 밝은/어두운 화면 | 범례가 실제 화면 안에 표시됨 | [좌표·크기](legend-theme.json), screenshots.zip |
| 기존 지도 비동기11 / 래스터4쌍 | 관련 소스27개·기존 근거51개 SHA 확인 후 재사용 | [재사용](reuse-audit.json) |

기존 지도251은 지도141 + GetFeatureInfo110의 기존 의미 계약입니다. 환경 대조33, 양쪽 투영 거부8, 보이지 않는 투명 픽셀 RGB 차이10건은 종전 분류를 보존했습니다. 새 범례29는 투명 픽셀까지 포함한 원본 RGB와 알파를 비교했으며, 기존 지도 전체의 RGBA 바이트 동일성을 주장하지 않습니다.

## 수정한 동작과 확인된 결함

- WIDTH/HEIGHT를 기호의 크기 힌트로 사용하고 전체 이미지 크기·행·레이블 간격을 따로 계산합니다. 폴리곤 외곽선의 기호 축소, 행별 Rule Title/Name, 단일 규칙의 기본 레이블 생략, mapOnly 기호 제외를 반영했습니다. 지도 렌더링에서의 mapOnly 동작은 보존했습니다.
- SCALE 생략 시 전체 규칙을 대상으로 하고, RULE은 대소문자를 구분하지 않으며 SCALE보다 우선합니다. GeoServer의 축척 경계 허용 오차도 대조했습니다. 여러 규칙과 WIDTH40/HEIGHT30, SCALE1500/2000, RULE=LOW&SCALE=3000을 실제 기준 응답과 확인했습니다.
- 벡터 레이블은 정수 메트릭·단색 글리프, 래스터 레이블은 회색조 안티앨리어싱을 사용합니다. 두 런타임의 실제 NotoSansCJK-Regular.ttc SHA는 동일하며 JP face0 / 12px, Countries 폭55·높이18·descent4를 확인했습니다.
- 기본 래스터 아이콘의 Java 그라데이션 양자화와 누적 좌표 계산을 맞췄습니다. DEM 색상표의 램프·레이블·비례 여백, 레이블 없는 rain 색상표, 20×20/32×24 기호 크기를 비교했습니다. 레이블을 만들기 전에 전체 행·이미지 예산을 제한합니다.
- TRANSPARENT=true인 국가 범례는 80×40입니다. 실제 Admin처럼 TRANSPARENT를 생략하면 불투명 흰 배경과 빈 행 제거를 적용해 80×20이 됩니다. 기존 Native20×20과의 차이를 모두 수정했습니다.
- 오프라인 진단29 PASS 이후 실제 HTTP에서 폴리곤과 크기 변경2건의 차이를 추가 발견했습니다. 서버가 범례에도 지도 기본값인 안티앨리어싱 OFF를 전달한 것이 원인이었습니다. 범례 기본 설정만 ON으로 바꾸고 같은 HTTP29를 다시 통과했습니다. [수정 전 차이](before-server-aa-legend-comparison.json)를 보존했습니다.
- Admin의 레이어 상세·SLD 편집기는 연결과 요청별 Blob URL·취소·수명을 공유 컴포넌트에서 관리합니다. 요청이 바뀌면 이전 그림을 제외하고, HTTP/XML·decode 실패 후 새 요청으로 재시도합니다. 오래된 에러로 새 그림이 계속 숨겨지는 inline display 변경을 제거했습니다.
- 실제 GeoServer가 없는 임시 스타일에 PUT을 받으면 404 대신 400/StyleInfo null을 반환하는 결함을 확인했습니다. 편집기는 존재 여부를 확인해 POST 생성/PUT 수정을 선택하고, 응답 유실 후 존재하는 이름도 조회하여 재시도합니다. 읽기·업로드·정리 요청을 시작 연결에 고정하고 연결 전환 후 후속 쓰기를 중단합니다.
- GeoServer 원문인 sld:StyledLayerDescriptor를 Admin payload 검증식이 거부하는 결함도 수정했습니다. 원문을 바꾸지 않고 유효한 XML 접두사를 허용합니다. 새 단위 계약과 실제 두 연결의 원본 접두사 SLD 생성·이후 편집 PUT을 확인했습니다.

## 브라우저 방법과 범위

두 연결의 기본 → 실제 원본 SLD → 수정 SLD를 실행했습니다. 서로 다른 크기·바이트의 이전/현재 범례를 사용하며 실제 upstream PNG를 받은 뒤 보류·역전해 혼입 여부를 확인했습니다. 미등록 스타일은 실제 서버 XML 오류를 전달했고, decode 실패만 통제된 손상 PNG 응답을 주입했습니다. 재시도 후 유효한 실제 PNG의 SHA를 화면의 Blob과 대조했습니다. 새 임시 스타일의 GET을 보류한 채 연결을 전환한 뒤 이전 작업의 POST/PUT이 새 연결로 실행되지 않는 것도 확인했습니다.

검사 절차의 재로그인·동일 값 재선택·보류 URL 경로·전용 프로필의 복원 초안 전제조건 오류는 제품 결함과 분리해 보존했습니다. 통과한 단계는 입력이 그대로인 경우 재사용하고, 제품 소스/번들이 바뀐 단계만 갱신했습니다. 사용자 브라우저와 운영 연결을 사용하지 않았습니다.

## 빌드·검증 및 재사용

전체 Rust Debug/Release는 각각1119 PASS/28 ignored입니다. 이후 변경에 해당하는 Debug Style/WMS/Server368, Release WMS/Server334, 최종 Server각267/8 ignored 및 WMS각67을 범위별로 갱신했습니다. 중복 합산하지 않습니다. 전체 Clippy all-targets 성공 뒤 변경된 Server/WMS 정적 검사를 갱신했고 fmt·최종 Native Release build도 PASS입니다. vendor freetype의 기존 경고는 별도이며 이 작업의 컴파일/린트 오류는 없습니다.

Admin은 공유 스타일 검증식 변경 후317 PASS, 최종 ESLint·production build/TypeScript PASS입니다. Next가 추가한 이 작업용 generated type include만 검사 후 제거했고 다른 tsconfig 설정은 유지했습니다. 입력과 프로파일별 결과는 [매니페스트](input-manifest.json), 로그는 verification-logs.zip에 있습니다.

원본/Native 샘플242개와 참조 JAR288개, 동일 폰트 SHA, 기존 근거51개 파일을 확인했습니다. 소유 Native/Admin/터널/전용 브라우저와 명령을 확인한 기준 Java만 종료했고 전용 포트를 해제했습니다. 데이터 복사본·캐시·실패 근거·기존 변경은 보존했습니다. [종료](shutdown.json), [참조 종료·Java](remote-shutdown.json).

## 계약의 한계

이 결과는 고정된 샘플·요청과 동일 폰트 환경의 개발 검증입니다. 임의 LEGEND_OPTIONS, 모든 폰트/문자 폴백·레이아웃·스타일·플랫폼의 WMS 전체 동등성이나 독립 QA·설치본·운영 검증으로 확대하지 않습니다. 재현 순서와 격리 경계는 [RUN](RUN.ko.md), 소스/자료 지문은 artifacts.json을 사용합니다.
