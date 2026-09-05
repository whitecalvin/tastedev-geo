# ADR 0061: Live WFS service settings REST

## 상태

승인 — global JSON BASIC profile

## 결정

- `/rest/services/wfs/settings.json` GET과 `/rest/services/wfs/settings` PUT을 제공한다. JSON envelope는 id, name, enabled, title, abstract, serviceLevel, maxFeatures를 `wfs` 아래에 둔다.
- PUT은 누락 필드를 유지한다. id/name은 `wfs`/`WFS`로 고정하고 title/abstract는 공통 bounded service-text 정책을 적용한다. maxFeatures는 0보다 커야 한다.
- production capability가 검증된 읽기 profile이므로 serviceLevel은 `BASIC`만 허용한다. `COMPLETE` 설정만으로 Transaction/LockFeature를 우회 활성화하지 않으며, 해당 write gate가 통과하기 전까지 요청을 400으로 거부한다.
- WFS schema/namespace catalog, enabled, title/abstract와 maxFeatures를 한 runtime settings lock에 둔다. 모든 WFS 요청은 시작 시 이 전체 snapshot을 복제해 Capabilities, DescribeFeatureType, GetFeature, Transaction/Lock parsing과 query limit에 일관되게 사용한다.
- 성공한 settings replacement 뒤에만 runtime generation을 증가시키며 disabled 상태는 SERVICE locator의 OGC 오류로 fail closed한다. 권한은 global `REST`/`wfs-settings` scope다.

## 검증

기준 `WFSSettingsControllerTest`에서 JSON envelope, enabled/name, serviceLevel/maxFeatures, PUT과 non-destructive update 계약을 확인했다. contract 시험은 serviceLevel/maxFeatures parsing을 검증한다. HTTP/runtime 시험은 증거 없는 COMPLETE 거부와 generation 보존, title/maxFeatures update, abstract 보존, GET representation, 실제 Capabilities title 반영과 disabled WFS 거부를 검증한다.

## 제한

ADR 0063이 global settings의 durable persistence, last-known-good와 restart recovery를 제공한다. workspace-local WFS settings, approved COMPLETE write activation, feature bounding/counting policy, canonical schema location, maintainer/metadata links, XML/HTML과 인증된 기준 live differential은 미완료다.
