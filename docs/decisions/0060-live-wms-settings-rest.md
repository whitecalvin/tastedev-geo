# ADR 0060: Live WMS service settings REST

## 상태

승인 — global JSON core profile

## 결정

- `/rest/services/wms/settings.json` GET과 `/rest/services/wms/settings` PUT을 제공한다. JSON core envelope는 GeoServer와 같이 `wms` 아래 id, name, enabled, title, abstract를 사용한다.
- PUT은 누락 필드를 현재 값으로 유지하는 non-destructive update다. id는 `wms`, name은 `WMS`로 고정하고 identity 변경을 거부한다. title은 non-empty 1 KiB, abstract는 선택적으로 16 KiB이며 control character를 허용하지 않는다.
- 설정은 catalog 문서만 수정하지 않고 active `OwsHandler`가 제공하는 명시적 runtime settings capability로 적용한다. enabled/title/abstract와 WMS update sequence를 한 write lock에서 교체하고 성공한 뒤에만 runtime generation을 증가시킨다.
- 모든 WMS 요청은 시작 시 한 settings snapshot을 읽는다. PUT 성공 직후 GetCapabilities는 새 title/abstract를 사용하며 disabled 상태는 SERVICE locator의 안전한 OGC 오류로 fail closed한다.
- 권한은 global `REST`/`wms-settings` scope로 평가한다.

## 검증

기준 `WMSSettingsControllerTest`에서 JSON envelope, enabled/name, PUT, round-trip과 non-destructive update 계약을 확인했다. contract 시험은 partial JSON parsing을 검증한다. HTTP/runtime 수직 시험은 title-only PUT 뒤 abstract 보존과 generation 증가, GET representation, 실제 GetCapabilities title 반영, enabled=false 뒤 WMS 요청 거부를 검증한다.

## 제한

ADR 0063이 global settings의 durable persistence, last-known-good와 restart recovery를 제공한다. workspace-local WMS settings, maintainer/metadata links, interpolation, watermark, bboxForEachCRS, dynamic styling, max request limits, XML/HTML, nil marker와 인증된 기준 live differential은 미완료다.
