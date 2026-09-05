# ADR 0063: Separate durable REST runtime state file

## 상태

승인 — 별도 파일 저장, persist-before-publish와 시작 복구 core profile

## 결정

- REST가 변경하는 catalog와 WMS/WFS/WMTS/WCS runtime settings를 schema version이 있는 단일 JSON 문서로 직렬화한다.
- 상태 파일 경로는 절대 경로여야 하며 기존 GeoServer data directory 밖의 이미 존재하는 directory에 있어야 한다. 원본 data directory에는 쓰거나 migration 산출물을 섞지 않는다.
- 읽기는 최대 크기보다 한 byte까지만 수행해 oversized input을 구분하고, unknown field, schema version, catalog 전체 참조 무결성, secret reference와 service setting 제한을 publication 전에 검증한다.
- 저장은 대상과 같은 directory의 temporary file에 기록하고 file flush/sync 뒤 rename한다. Unix에서는 parent directory도 sync한다. 오류에는 경로, 문서 내용, secret reference 또는 연결 정보를 포함하지 않는다.
- primary를 교체하기 전에 현재 primary가 bounded parse와 전체 validation을 통과한 경우에만 sibling last-known-good backup을 원자 갱신한다. 손상 primary는 기존 backup을 덮어쓰지 않는다.
- 파일이 없으면 initial data_dir import를 유지한다. malformed, oversized, unsupported 또는 invalid 문서는 자동 무시하지 않고 시작/복구 계층이 명시적으로 실패하도록 한다.
- `GEOSERVER_RS_STATE_PATH`를 명시한 경우에만 durable mode를 활성화한다. catalog REST mutation은 검증된 후보 문서를 먼저 저장한 뒤 memory snapshot과 generation을 게시하며, 저장 실패는 availability 오류로 반환한다.
- service settings는 공통 service-specific preflight에서 identity 외 필드, text bound, WFS BASIC/maxFeatures 계약을 먼저 검증한 뒤 durable document를 저장한다. preflight 실패는 파일, handler와 generation을 모두 보존한다.
- 시작 시 durable catalog를 REST snapshot으로 복구하고 네 서비스의 저장 설정을 handler에 적용한다. 상태 파일이 없으면 기존 read-only data_dir bootstrap 결과를 사용한다.
- durable catalog 복구 시 모든 store capability와 vector/raster route를 다시 discovery하고, unavailable store를 제거한 완전한 WMS/WFS/WMTS/WCS composite handler를 build한 뒤에만 게시한다.
- durable mode와 source data_dir polling reload는 서로 다른 authoritative source이므로 동시에 활성화하면 시작을 거부한다. durable mode의 admin source reload trigger도 광고하지 않는다.
- 시작 시 primary가 손상·누락됐고 검증된 backup이 있으면 backup으로 전체 handler build를 완료한 뒤 primary를 원자 복구한다. backup도 없거나 유효하지 않으면 primary 오류로 fail closed한다.

## 검증

빈 상태, round-trip, 기존 파일 교체, 상대 경로, source data directory 내부 경로, truncated JSON, size limit 및 literal database secret 문서를 독립 회귀로 검증한다. 실제 workspace mutation의 저장 성공과 저장 실패 시 catalog/generation 보존도 검증한다.

## 제한

ADR 0064가 REST catalog mutation 직후 OWS store/route graph를 build-before-publish로 재조립한다. 다세대 checkpoint/관리자 복구 명령, 다중 프로세스 writer coordination 및 durable state 자체의 watch/reload 정책은 다음 증분에 남는다.
