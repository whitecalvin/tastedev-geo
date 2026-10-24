# 남은 지도 17건 수정·재검증 결과

**SCOPED_MAP_PARITY_VERIFIED** · 완료 2026-10-24 · 제품 0.2.23 · main `613f60d40290d7c6fac6aae3e9cfc69db06caeeb` + 미커밋 변경 · 최종 candidate31.

## 실제 결과

- 기존 미완료 17개를 모두 해결했습니다. 제품 유효 **251/251**: 고정 지도 33/33 + 확장 지도 108/108 + 유효 GetFeatureInfo 110/110.
- 지도 **141/141**에서 두 이미지 중 하나라도 보이는 픽셀의 원본 RGB 차이 0, 전체 알파 차이 0입니다. 리사이즈·흐림·색 거리·허용 픽셀 수로 차이를 감추지 않았습니다.
- 기존 성공 **234/234**를 원래 요청 SHA와 함께 보존했습니다. `--product-strict --preservation-strict` 종료 0입니다. 이전 17건의 원문·픽셀 수는 [resolved-cases.json](resolved-cases.json)에 연결합니다.
- 조회 110건은 semantic.py 계약에 따라 피처 ID·속성·형상·CRS를 비교합니다. 요청 시각만 정규화하고 좌표는 미터 0.001 / 도 1e-9 허용 범위를 적용합니다. 원문 바이트 동일성으로 표현하지 않습니다.
- 양쪽이 거부하는 기존 투영 조회 8건은 정상 조회 수에서 제외했습니다. 오류 코드의 원문 차이도 그대로 보존했습니다. 환경 대조 33건 중 이전 Pk50095 TIFF IFD가 다른 1건도 제품 합격 수에 섞지 않았습니다.

## 확인한 원인과 수정

1. **래스터 읽기·Warp 좌표**: 셀 경계의 ULP 오차가 crop 범위를 한 셀 늘리던 문제를 보정했습니다. JAI float 연산 순서·타일 경계 재시작을 맞추고, 단일 이미지와 혼합 레이어의 실제 소스 창 크기를 구분했습니다. Img/Pk/DEM/Spearfish의 실제 Warp 경계 483셀을 현재 WMS 검사에 포함합니다.
2. **배율·세계 경계·작은 도형**: 가로 범위로 계산하는 OGC 배율과 역 affine의 연산 순서를 맞췄습니다. 한 주기 전체가 이동한 세계 요청에서 서쪽 피처가 누락되지 않도록 조회 범위를 보정했고, 화면 밖 원본이 보이는 복사본의 라벨 중심을 움직이지 않게 했습니다.
3. **도시 기호·표시 공간**: 샘플 SLD의 조건부 기호 표현을 제한된 데이터 파서로 평가합니다. 허용 함수·깊이·노드·입력 길이에 경계를 두고 외부 실행을 허용하지 않습니다. 표시 조건에서 제외된 도시가 Cairo의 screen cell을 선점하던 문제, factory 기호의 실제 장애물 bounds, 열린 별·삼각형 경로의 끝 처리를 맞췄습니다.
4. **라벨·후광·여러 줄**: 최대 이동 후보와 여백 충돌 검사, 작은 round join의 bevel·역방향 곡선 분할을 맞췄습니다. 줄 간격은 원시 글꼴 단위가 아닌 실제 FreeType 16.16 크기 배율을 사용해 약 0.0000076픽셀의 기준선 오차를 제거했습니다. [실제 OpenJDK 배율 계산](https://github.com/openjdk/jdk21u/blob/master/src/java.desktop/share/native/libfontmanager/freetypeScaler.c)과 격리 JVM의 실제 캔버스·글리프 마스크로 대조했습니다.
5. **잘린 선의 이음·아주 짧은 선분**: 잘린 순환 선의 앞뒤 조각을 다시 이어 불필요한 끝·점선 재시작을 없앴습니다. 화면 변환은 실제 affine의 곱셈·이동 순서를 사용하고, 아주 짧지만 방향이 있는 선분을 절대 cross-product 기준으로 버리지 않습니다. 마지막 경계선 3픽셀은 실제 GeoServer 후처리 경로의 점선 마스크 9개를 분리해 확인했으며 모두 0 차이였습니다.

과거 별 외곽선 fixture는 닫힌 경로를 사용한 별도 Java probe였습니다. 원본은 덮어쓰지 않았고, 실제 WellKnownMarkFactory의 열린 경로로 얻은 큰 별·작은 별 fixture를 새로 추가했습니다. 회귀 검사의 기대값을 Native 출력으로 생성하지 않았습니다.

## 17건 전후 비교

수치는 보이는 RGB 차이 / 알파 차이 픽셀입니다.

| 요청 | 레이어·그룹 | 이전 | 최종 |
|---|---|---:|---:|
| `0-pan-wide` | ne:coastlines | 927 / 969 | 0 / 0 |
| `1-pan-wide` | ne:countries | 25 / 32 | 0 / 0 |
| `4-zoom-in` | ne:world | 514 / 501 | 0 / 0 |
| `4-pan-wide` | ne:world | 139 / 124 | 0 / 0 |
| `6-pan-wide` | nurc:Img_Sample | 150 / 0 | 0 / 0 |
| `7-zoom-in` | nurc:Pk50095 | 292 / 0 | 0 / 0 |
| `13-zoom-in` | sf:sfdem | 42 / 0 | 0 / 0 |
| `15-zoom-in` | spearfish | 16 / 0 | 0 / 0 |
| `17-zoom-in` | tiger-ny | 5 / 0 | 0 / 0 |
| `17-pan-wide` | tiger-ny | 13 / 0 | 0 / 0 |
| `19-pan-wide` | tiger:poi | 0 / 6 | 0 / 0 |
| `19-portrait` | tiger:poi | 0 / 9 | 0 / 0 |
| `20-zoom-in` | tiger:poly_landmarks | 6 / 3 | 0 / 0 |
| `20-pan-wide` | tiger:poly_landmarks | 11 / 1 | 0 / 0 |
| `29-pan-wide` | korea-overview-map | 1121 / 1238 | 0 / 0 |
| `edge-antimeridian-ne-coastlines` | ne:coastlines | 1732 / 2044 | 0 / 0 |
| `edge-antimeridian-ne-world` | ne:world | 4231 / 6329 | 0 / 0 |

## 투명 픽셀의 RGB를 구분한 기록

기존 성공 중 다음 **10개**는 양쪽 모두 알파 0인 픽셀에 숨은 RGB 값이 다릅니다. 보이는 RGB와 알파는 동일하며 이 차이를 없앴다고 주장하지 않습니다. `fullRGBAPixels`와 원문 PNG를 보존했습니다. 따라서 141개 모두의 전체 RGBA 바이트 동일성 인증은 아닙니다. 이 범위는 이전 234건의 성공 판정 계약과 같습니다.

| 요청 | 숨은 RGB가 다른 픽셀 |
|---|---:|
| `5-pan-wide` | 31360 |
| `5-portrait` | 32160 |
| `6-pan-wide` | 65881 |
| `6-portrait` | 53440 |
| `native-base-7` | 3463 |
| `7-pan-wide` | 70391 |
| `7-portrait` | 55258 |
| `native-base-13` | 5098 |
| `13-pan-wide` | 74369 |
| `13-portrait` | 56171 |

## 실행·재사용한 게이트

- Rust 1.99.1, 기존 `target/release-gate` 캐시. 최종 Native Release 빌드 PASS. 실행 파일 SHA는 [executable.json](executable.json).
- 영향 범위 고유 **Debug 452 PASS / 기존 8 ignored**, **Release 452 PASS / 기존 8 ignored**. 최종 Render88 + WMS64 + Server266을 각각 실행했습니다. 소스·의존 입력이 변하지 않은 Style34(단위30 + 통합4)는 candidate30의 양 구성 성공을 재사용했습니다. 전체 workspace·Admin 검사를 실행했다고 표현하지 않습니다.
- Render·Style·WMS·Server all-targets Clippy `-D warnings`, 전체 fmt check PASS. 새 단위 테스트의 raw 문자열 구분자만 수정한 뒤 Clippy를 실패 단계부터 재개했습니다.
- 최종 Release에서 Native HTTP 259응답(지도141 + 조회118)을 모두 새로 확보했습니다. 이 중 양쪽 투영 거부 8을 제외한 유효 251건을 판정했습니다. 기준 응답은 동일 요청 SHA, 원본 GeoServer 배포 JAR **288개 불변**, 샘플 입력 감사 및 대표 요청 재조회가 확인된 캐시를 재사용했습니다.
- Admin 소스는 변경하지 않았고 실제 브라우저는 이번 작업에서 실행하지 않았습니다. 이전 두 연결 조작 30건의 기록은 당시 버전·범위로 보존하며 현재 Native 동등성 검증을 대신하지 않습니다.

소스·검사·응답·샘플 SHA는 [input-manifest.json](input-manifest.json), [sample-audit.json](sample-audit.json), [reference-jar-audit.json](reference-jar-audit.json)에 연결합니다. 원문은 `responses.json.gz`, 성공·실패·재개 로그는 `verification-logs.zip`, 진행·종료 상태는 [checkpoint.json](checkpoint.json)과 [shutdown.json](shutdown.json)에 보존했습니다. 상세 재현은 [RUN.ko.md](RUN.ko.md).

## 보존과 한계

원본 샘플 242파일·Native 복사·개발 102 pristine의 SHA는 불변입니다. 격리 GeoServer 실행본에서만 기존부터 알려진 QIX 두 파일 재생성과 datastore dateModified 변경을 허용 내역으로 기록했으며 예상 밖 변경은 0입니다. 원본 288 JAR는 불변이고 진단 에이전트는 소유 격리 JVM에만 적용했습니다. 소유 Native·GeoServer·전용 터널을 종료하고 루프백 18942/18943 닫힘을 확인했습니다.

기존 소스 변경·이전 검증 폴더·실패 후보·설정·운영 데이터는 보존했습니다. 운영 103 변경, 패키지 생성, 설치·업그레이드·롤백 시험, 운영 배포, 버전 변경, 커밋/푸시는 수행하지 않았습니다. 이 결과는 명세에 포함된 샘플·요청의 개발 검증이며 모든 사용자 데이터·투영·스타일·플랫폼의 전역 동등성이나 설치/출시 합격으로 확대하지 않습니다.
