# 래스터 ColorMap 지도·범례·값 조회 동등성 — 2026-10-26

**DEV_VERIFIED_RASTER_COLORMAP** · 0.2.25 · 시작 d70855b, 재개 main8793f61 + 미커밋 소스. 중단 후 반영된 다른 세션의 Windows 경로 수정을 보존했습니다. 설치 패키지·설치 시험·운영 배포·커밋/푸시는 수행하지 않았습니다.

## 검증 결과

| 범위 | 최종 결과 | 근거 |
| --- | --- | --- |
| 새 색상표 HTTP | 217/217 PASS: 지도59·범례24·GetFeatureInfo134 | final-analysis.json, extra-final-analysis.json |
| 원본 지도·범례 픽셀 | 크기·투명 픽셀 포함 RGB·알파 차이0 | final-matrix.json.gz, extra-final-matrix.json.gz |
| 기존 지도·조회 | 기존 의미 계약251/251 보존 | analysis.json, responses.json.gz |
| 기존 스타일·범례 | 스타일48·범례29·미등록 스타일 예외2 PASS | preserved-style48-analysis.json, preserved-legend-analysis.json |
| 실제 Admin 두 연결 | 새20 + 기존 범례18 PASS, uncaught pageerror0 | colormap-browser.json.gz, legend-browser.json.gz |
| 실제 브라우저 원본 비교 | 지도5쌍·범례5쌍 RGB/알파0, 원본 값3쌍 동일 | browser-pixel-comparison.json |
| 기존 브라우저 범례 | 실제 PNG4쌍 RGB/알파 차이0 | legend-browser-comparison.json |
| 밝음·어둠 | 실제 범례 표시·위치 확인 | legend-theme.json, screenshots.zip |
| 데이터·기준 런타임 보존 | 원본/Native 샘플242·GeoServer JAR288·이전 정본46개 SHA 보존 | input-audit.json, prior-artifacts-resume-audit.json |

기존251의 계약은 지도141 + 값 조회110입니다. 기존 환경 대조33·양쪽 투영 거부8·투명 픽셀 RGB 분류를 유지하며, 이를 원본 RGBA 전체 동일성으로 확대하지 않습니다. 새217의 그림 응답은 투명 픽셀 RGB까지 엄격하게 비교했습니다.

## 구현과 확인된 결함

- `ColorMap.type`의 ramp·intervals·values를 구분합니다. 생략은 ramp입니다. ramp는 양 끝 색으로 고정하고, intervals는 값보다 큰 첫 경계의 항목을 선택하며 마지막 경계 이상은 투명합니다. values는 오차 허용 없이 같은 수치만 선택합니다. 항목별 opacity와 전체 RasterSymbolizer opacity를 지도에 적용합니다.
- 원본 Float32의 경계 바로 전·일치·직후를 사용했습니다. 0·10·20·30, 음수·범위 초과·중간값·수치 NoData(-9999)와 NaN NoData를 분리했습니다. 원본 TIFF·SLD와 기대 PNG는 fixtures에 있습니다.
- 단일 색상표 지도를 일반 source-over 합성으로 되돌리던 경로를 분리해 부분 투명 픽셀의 원본 RGB를 보존합니다. 불투명 배경 합성도 기준의 단정밀도 계산과 절삭을 맞췄습니다. 다중 레이어와 일반 RGB/벡터 합성 경로는 유지합니다.
- NoData는 지도에서 투명하게 처리하되 값 조회는 원본 수치 -9999를 반환합니다. NaN 값 조회는 JSON null입니다. 투명 스타일 때문에 원본 값이 사라지지 않습니다. 단일 밴드의 메타데이터 이름이 없으면 GRAY_INDEX를 사용하고 명시된 밴드 이름은 보존합니다.
- 범례는 ramp와 개별 구간의 행 높이·간격·레이블·알파를 구분합니다. 투명 항목은 흰 바탕의 붉은 X로 표시합니다. Java2D의 직접 선 그리기에 쓰이는 면적 계산과 0.499 좌표 보정을 별도 기호 경로에 적용했으며 기존 지도 선 렌더링은 바꾸지 않았습니다. 근거 원본은 reference-sources.zip에 보존했습니다. 범례 전체 Symbolizer opacity를 무시하는 기준 동작도 실제 응답으로 확인했습니다.
- 실제 SLD 편집기 지도 요청에 연결 식별자가 없고 화면 종료 시 진행 중 요청을 취소하지 않는 결함을 발견했습니다. 요청을 시작 연결에 고정하고 현재 연결 확인·취소를 연결했습니다. 실제 두 연결에서 새 지도·범례가 표시된 뒤 과거 실제 PNG 응답을 전달해 Blob·canvas가 유지됨을 확인했습니다.
- 브라우저 원본 PNG 비교에서 패딩/투영 뒤 데이터 범위 밖의 투명 RGB가 다른 결함을 추가 발견했습니다. 수치 NoData와 샘플 자체가 없는 영역의 색상표 투명 인덱스를 구분하고, 화면 전체가 범위 밖이면 WMS 배경 RGB를 유지합니다. 추가24건은 수정 전10 PASS → 최종24 PASS이며 기존 실패 원문도 extra-baseline-matrix.json.gz에 보존했습니다.

## 실제 브라우저와 재개

양 연결에서 원본 접두사 SLD → ramp·intervals·values 수정 → 임시 스타일 미리보기와 범례를 실행했습니다. 지도 미리보기의 작업 공간 스타일 선택 계약에 맞춰 별도 sf:cm_browser_* 스타일3종을 추가하고 원본 값을 조회했습니다. 기존 전역 스타일·샘플은 덮어쓰지 않았습니다. 같은 연결의 스타일 응답 역전, 연결 전환 후 과거 지도·범례 응답 혼입, 기존 범례 오류 후 재시도도 확인했습니다.

SLD 로딩 완료 전 읽기, 스타일 목록의 작업 공간 범위, 연결 선택 쿠키와 검증 요청의 식별자 불일치, 범위 맞춤 전 빈 지도를 읽는 경우, 연결 전환 준비의 응답 대기 위치는 검증 절차 오류로 분리했습니다. 통과한 사례는 유지하고 미완료 사례부터 재개했습니다. 기존 비동기11·래스터4쌍의 정본은 수정하지 않았으며 이번 현재 브라우저 검증은 새20·기존 범례18건입니다.

## 빌드와 입력

전체 Rust Debug/Release는 각각 고유1122 PASS/28 ignored입니다. 초기 Debug의 Windows 링크 권한 오류6건은 이전 통과 이름103개를 제외하고 권한 있는 환경에서1019개를 이어 실행해 해결했습니다. 이후 마지막 비공개 래스터 처리 수정과 관련된 Render·WMS·Server의 Debug/Release 각426 PASS/8 ignored를 갱신했습니다. 중복 합산하지 않습니다. 최종 전체 Clippy all-targets·fmt·Native Release build PASS입니다.

Admin은317 PASS, 최종 ESLint·TypeScript 포함 production build PASS입니다. 재개 시 다른 세션의 credentials/first-password 소스 변경으로 입력이 바뀌었으므로 최종 Admin 검사와 번들을 새로 확인했습니다. Next가 추가한 이 작업용 generated type include만 검사 후 제거했으며 원래 tsconfig 설정은 유지했습니다. vendor freetype 경고·Windows hardlink 복사 대체·Next NFT 추적 경고는 보존했고 검사를 완화하지 않았습니다.

정확한 소스828개·테스트 fixture·실행 파일·Admin 빌드·로그 SHA는 [입력 매니페스트](input-manifest.json)에 있습니다. 두 런타임의 실제 NotoSansCJK-Regular.ttc SHA도 일치합니다. 25개 언어의 사용자용 출시 원고를 갱신했습니다.

소유 로컬 컨트롤러·Native·Admin·터널·전용 브라우저를 종료하고 전용 포트를 해제했습니다. 원격 Java도 PID와 전용 data 경로를 확인한 뒤 종료했습니다. [로컬 종료](shutdown.json), [참조 종료](remote-resume-shutdown.json). 데이터 복사본·캐시·이전 실패 및 성공 근거는 보존했습니다.

## 범위와 재현

이 결과는 고정된 샘플·요청·폰트 조건의 개발 검증입니다. 모든 SLD/ColorMap 변형·NoData 형태·재샘플링·WMS 옵션·폰트·플랫폼 및 독립 QA/설치/운영 적합성의 포괄 합격을 뜻하지 않습니다. 검증 원문에는 민감한 state·인증 값·CDP 주소·일반 서버 로그를 넣지 않았습니다. [재현 절차](RUN.ko.md), 검증 로그 verification-logs.zip과 산출물 artifacts.json을 함께 사용합니다.
