# 전역 서비스 비활성 버전 설정

Admin에서 대상 연결의 서비스 → WMS/WFS/WCS → 수정을 열고 기존 JSON의 `disabledVersions`를 수정한 뒤 **설정 저장**을 누릅니다. 설정을 바꿀 권한이 필요하며 조회 전용 사용자는 저장할 수 없습니다.

WMS 1.3.0을 비활성화하는 REST 부분 갱신 예:

```json
{"wms":{"disabledVersions":{"org.geotools.util.Version":[{"version":"1.3.0"}]}}}
```

`PUT /rest/services/wms/settings.json`, `Content-Type: application/json`으로 전송합니다. XML 입력은 `.xml` 또는 확장자 없는 `/rest/services/wms/settings`에서 `Content-Type: application/xml`을 사용합니다. WFS/WCS는 wrapper와 경로의 서비스 이름을 바꿉니다.

비활성 목록을 `[]`로 저장하면 다시 활성화됩니다. 필드가 없는 부분 갱신은 기존 목록을 보존합니다. 버전이 없는 KVP GetCapabilities는 활성 버전을 협상하며 명시적으로 비활성 버전을 요청하면 오류를 반환합니다. WMS 1.3.0 비활성 시 서비스 화면에 실제 1.1.1이 표시됩니다. 모든 WMS 버전이 비활성이면 설정 편집은 계속 가능하고 Capabilities 경고가 표시됩니다. 대시보드는 HTTP200 오류 XML을 정상으로 취급하지 않습니다.

Native는 원본 전역 서비스 XML의 enabled/disabledVersions를 읽고 원본 파일을 수정하지 않습니다. 이후 REST 변경은 별도 Native runtime 상태에 저장하며 재시작 후 복구합니다. 기존 schema1 상태의 disabled_versions 누락은 이전 동작인 빈 비활성 목록으로 읽습니다. 다음 저장에 새 필드가 포함됩니다. 이전 상태 복원 시 그 파일에 기록된 정책이 적용되므로 복원 뒤 서비스 설정을 확인하십시오. 잘못된 Version 객체나 초과 목록은 상태 변경 없이 거부합니다. 가져온 원본 XML의 잘못된 비활성 제어는 조용히 무시하지 않고 준비를 실패시킵니다.

범위는 전역 WMS/WFS/WCS입니다. 워크스페이스 서비스 재정의와 WMTS/GWC의 별도 설정은 이 계약에 포함되지 않습니다. Native WMTS에서 비활성 목록을 설정하는 동작은 거부합니다. 관측한 GeoServer3.x 동작상 VERSION 없는 일부 XML Capabilities는 KVP처럼 비활성 목록을 협상하지 않습니다. 비활성 버전 목록은 접근 권한을 대신하지 않습니다. 데이터 접근은 계정·레이어 권한으로 통제하고, 서비스를 중지하려면 enabled를 사용합니다.

검증 근거와 제한: resources/verification/ows-configured-versions-qualified-20261031.
