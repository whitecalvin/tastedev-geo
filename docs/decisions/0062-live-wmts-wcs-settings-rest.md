# ADR 0062: Live WMTS and WCS service settings REST

## 상태

승인 — global JSON core profile

## 결정

- `/rest/services/wmts/settings(.json)`과 `/rest/services/wcs/settings(.json)`에 GET/non-destructive PUT을 제공한다. 각 envelope는 서비스 이름 아래 id, name, enabled, title, abstract를 사용한다.
- id/name은 각각 `wmts`/`WMTS`, `wcs`/`WCS`로 고정한다. title/abstract는 공통 bounded service-text 정책으로 검증하고 누락 필드는 유지한다.
- static layer/coverage capability graph와 mutable service metadata를 분리한다. 각 handler는 enabled와 metadata를 단일 runtime settings lock에 보관하며 Capabilities 요청은 한 snapshot으로 static graph의 service metadata를 교체해 직렬화한다.
- WCS settings 성공 시 update sequence를 증가시킨다. disabled WMTS/WCS는 SERVICE locator의 안전한 OGC 오류로 fail closed하며 성공한 replacement 뒤에만 전체 runtime generation을 증가시킨다.
- 권한은 global `REST`/`wmts-settings` 및 `REST`/`wcs-settings` scope로 분리한다.

## 검증

기준 WMTS/WCS settings controller tests에서 JSON envelope, enabled/name, PUT과 non-destructive semantics를 확인했다. contract 시험은 두 envelope의 partial parsing을 검증한다. HTTP/runtime 시험은 WMTS title PUT의 실제 Capabilities 반영과 generation, WCS title PUT의 Capabilities 반영, 별도 disable PUT, GET representation과 disabled request 거부를 검증한다.

## 제한

ADR 0063이 global settings의 durable persistence, last-known-good와 restart recovery를 제공한다. workspace-local settings, WMTS cache/metatile/gridset defaults, WCS max input memory/subsampling/overview policy, maintainer/metadata links, XML/HTML과 인증된 기준 live differential은 미완료다.
