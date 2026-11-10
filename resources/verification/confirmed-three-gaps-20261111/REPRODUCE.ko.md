# 기존 세 항목의 재현과 설정

기록된 성공 입력이 유효하면 재실행하지 않는다. 원본 실행 파일·소스·도구·설정 해시는 각 영수증과 candidate-binding.json을 먼저 확인한다. 실제 운영 DB와 사용자 브라우저는 사용하지 않는다.

## 편집 복구

- 기존 UUID-only 키는 그대로 보존한다. 다중 백엔드에서 Admin은 generation 응답의 targetNamespace를 읽고 `v2.<namespace>.<원래 UUID>` 키에 고정한다. 기존 미확정 요청의 키·대상을 바꾸어 재전송하지 않는다.
- `TASTEGEO_EDIT_RECOVERY_GENERATIONS`는 namespace→세대 UUID의 JSON 맵이다. DB별 외부 복구 세트 신뢰 기준은 `TASTEGEO_EDIT_RECOVERY_SET_SHA256_BY_TARGET`의 namespace→SHA-256 맵이다. 기존 전역 세대 환경변수는 레거시 호환용으로 유지한다. 잘못된 맵은 쓰기를 허용하지 않는다.
- Admin 운영자 복구 점검에서 해당 DB 유지보수→외부 복원→세대/점검/명세 검증→명시적 재개 순서를 따른다. 다른 DB의 세대나 자료를 대신 쓰지 않는다. 차단된 초안은 보존하고 현재 상태를 확인한다.
- `multi-backend-http.py --complete`는 독립 fixture를 새로 만드는 장애 검증이며 이미 성공했다. `admin-integration.py`는 독립 Native/PostGIS와 headless Chrome/Edge 검증이다. 현재 성공을 재검증할 필요가 없다. 복구 단계만 재개할 때는 영수증·소스 변경 범위를 확인한 뒤 `--resume-recovery`를 쓴다. 실행 중인 같은 경로를 덮어쓰지 않는다.

## COG 설정

REST coverage store 입력 예시(실제 비밀값은 포함하지 않음):

```json
{"coverageStore":{"name":"sample-cog","type":"COG","url":"https://public.example/source.tif","credentialReference":"COG_AUTH","cogSettings":{"rangeReaderSettings":"HTTP","useCachingStream":false}}}
```

`COG_AUTH` 환경변수의 JSON 계약은 다음 중 하나다. 아래는 형식 예시이며 인증 정보가 아니다.

```json
{"type":"basic","origin":"https://public.example","username":"<user>","password":"<password>"}
```
```json
{"type":"bearer","origin":"https://public.example","token":"<token>"}
```
```json
{"type":"signed-url","url":"https://public.example/source.tif?<signature>"}
```

Basic/Bearer origin의 scheme·host·port는 공개 URL과 같아야 한다. 서명 URL은 origin·path가 모두 같아야 하며 공개 URL에 비밀 query/userinfo/fragment를 넣지 않는다. Admin에는 공개 URL과 환경변수 이름만 입력한다. 서버 측 환경에 비밀 JSON을 제공해야 하며 Admin이 비밀을 생성하거나 저장하지 않는다. HTTPS·공개 IP/DNS·범위/validator·취소·한도 검사는 그대로 적용한다. SDK provider S3/GS/Azure와 caching stream=true는 명시적 미지원 오류다.

## TIFF 읽기

`window.rs`의 실제 strip/tile 시험과 기존 GeoTIFF 회귀는 frozen-debug.log/frozen-release.log에 있다. metadata를 제외한 원본 coding-unit 읽기량으로 판정한다. 4096×4096 fixture는 실제 tiled TIFF이며2D 값·tile 번호·읽기량을 함께 확인한다. 출력 모양만 잘라 놓은 모의시험이 아니다. 현재 유효한 target/release-gate 캐시를 보존하며 자료를 resources 아래에 컴파일하지 않는다.
