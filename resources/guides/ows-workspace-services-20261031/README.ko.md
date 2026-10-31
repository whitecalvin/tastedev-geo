# 워크스페이스 서비스 설정

전역 WMS·WFS·WCS 설정과 별도로 `/rest/services/{service}/workspaces/{workspace}/settings.json` 또는 `.xml`을 사용합니다. 확장자가 없으면 Content-Type으로 입력을 구분합니다. 없는 워크스페이스는 전역 대체 쓰기로 처리하지 않습니다.

1. Admin의 REST API 도움말에서 대상 연결과 버전을 확인합니다. 전용 샘플의 워크스페이스 이름을 입력하고 조회합니다. 재정의가 없으면 REST 조회는404입니다. 이때 해당 워크스페이스의 OWS 요청은 전역 설정을 사용합니다.
2. 관리자만 실행 가능한 `워크스페이스 WMS · 설정 저장` 등의 샘플을 선택합니다. 실제 변경 확인 후 실행하면 기본 최고 버전 하나를 비활성화한 워크스페이스 설정을 만듭니다. 샘플 본문과 경로를 확인하십시오. WFS는 BASIC/최대1000000으로 설정합니다. 기존 재정의가 있으면 그 값을 변경합니다.
3. 조회 샘플로 결과를 확인합니다. `/sf/wms?SERVICE=WMS&REQUEST=GetCapabilities`와 `/sf/ows?SERVICE=WMS&REQUEST=GetCapabilities`는 sf의 재정의, 없으면 전역 설정을 사용합니다. 다른 워크스페이스와 전역 설정은 독립적입니다.
4. `삭제` 샘플은 데이터·워크스페이스가 아니라 해당 서비스의 재정의만 제거합니다. 이후 REST 조회404와 전역 대체를 확인합니다. 응답 유실 시 먼저 조회하고 현재 설정을 확인합니다.

```json
{"wms":{"name":"WMS","enabled":true,"title":"Workspace maps","disabledVersions":{"org.geotools.util.Version":[{"version":"1.3.0"}]}}}
```

신규 부분 생성은 전역 설정을 복사하지 않습니다. GeoServer 실측처럼 enabled는 false, 비활성 목록은 빈 목록이며 WFS 수준은 미지정/한도0입니다. 활성 서비스가 필요하면 샘플처럼 enabled·버전·WFS 수준/한도를 명시하십시오. 생성자에 선언된 true/COMPLETE/int최댓값을 REST 기본값으로 간주하지 않습니다. 원본 XML에서 해당 필드가 빠진 경우의 재로딩도 같은 값을 확인했습니다. 설명에는 GeoServer의 `abstrct` JSON/XML 입력을 사용할 수 있고 기존 Native `abstract` 입력도 유지합니다. 두 별칭을 함께 쓰는 모호한 문서는 거부합니다. WCS 설명이 비어 있어도 Capabilities를 조회할 수 있습니다.

Capabilities의 작업 주소를 따라가도 워크스페이스와 해당 버전 설정을 유지합니다. 공개 접두 경로는 GEOSERVER_RS_ONLINE_RESOURCE를 기준으로 하며 외부 프록시도 가상 서비스 경로를 전달해야 합니다.

PUT에 없는 필드는 기존 재정의 값을 보존합니다. 비활성 목록의 명시적 빈 목록은 전역 상속이 아닌 빈 재정의입니다. 전역 상속으로 돌아가려면 DELETE합니다. 서비스 전체 재정의이며 필드별 상속 기능은 아닙니다. 원본 GeoServer 신규 생성에는 name과 필요한 설정을 명시하십시오. name 누락으로 얻은 원본 내부 오류는 정상 동작 근거로 쓰지 않습니다.

원본 `workspaces/<workspace>/wms.xml`, `wfs.xml`, `wcs.xml`에서 enabled·비활성 버전·제목·설명 및 WFS 최대 피처 수·서비스 수준을 읽습니다. 원본은 수정하지 않습니다. 잘못된 제어 XML과 고아 워크스페이스 설정은 거부합니다. Native 설정 변경은 별도 runtime 상태의 catalog.workspace_services에 저장하고 같은 원자적 저장·세대 검사로 보호합니다. 기존 schema1에 이 필드가 없으면 빈 재정의로 읽습니다. 백업 복원은 저장된 재정의 집합을 함께 복원하므로 재개 전에 전역·워크스페이스 양쪽을 확인합니다.

BASIC은 트랜잭션과 잠금, TRANSACTIONAL은 잠금을 제한합니다. COMPLETE도 실제 저장소·백엔드가 지원하지 않는 쓰기나 잠금을 새로 활성화하지 않습니다. VERSION 없는 XML 협상·구버전 예외와 가상 서비스의 모든 데이터/별칭 조합을 전체 동등성으로 간주하지 않습니다. 접근 제어는 enabled·인증·레이어 권한으로 적용합니다. WMTS/GWC 워크스페이스 설정은 이번 범위에 포함되지 않습니다.

근거와 비교 범위: resources/verification/ows-workspace-services-qualified-20261031.
