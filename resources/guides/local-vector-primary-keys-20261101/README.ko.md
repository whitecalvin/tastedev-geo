# GeoPackage 기본키 표시

GeoPackage의 저장용 기본키를 일반 피처 속성에 표시할지 설정합니다. 기본값은 숨김입니다. 숨겨도 `populated_places.1` 같은 피처 ID와 WFS의 ID 조회는 유지됩니다.

GeoServer 구성에서 가져올 때는 데이터스토어 XML의 다음 값을 읽습니다.

```xml
<entry key="Expose primary keys">false</entry>
```

Native REST에서는 권한이 있는 계정으로 해당 데이터스토어를 조회하고, 불리언 설정만 명시적으로 변경할 수 있습니다. 아래 이름은 예시이므로 실제 작업 대상의 워크스페이스·데이터스토어를 먼저 확인합니다.

```http
GET /rest/workspaces/ne/datastores/NaturalEarth.json
```

응답의 `connectionParameters.exposePrimaryKeys`가 현재 표시 설정입니다. 연결 경로와 비밀 값은 이 응답에 포함하지 않습니다.

```http
PUT /rest/workspaces/ne/datastores/NaturalEarth.json
Content-Type: application/json

{
  "dataStore": {
    "name": "NaturalEarth",
    "type": "GeoPackage",
    "connectionParameters": {
      "exposePrimaryKeys": true
    }
  }
}
```

XML 입력에서는 `<connectionParameters><exposePrimaryKeys>true</exposePrimaryKeys></connectionParameters>`를 사용합니다. 생성 시에도 같은 불리언을 지정할 수 있습니다. 변경 요청에서 파일 URL·다른 저장소 연결 설정·이름 변경을 함께 보내지 않습니다. 이 설정은 GeoPackage의 공개 스키마와 조회 속성에 적용하며 파일을 편집하거나 기본키 값을 변경하지 않습니다.

확인은 WFS `DescribeFeatureType`과 `GetFeature`로 합니다. 숨김 상태에서는 기본키 열을 일반 속성으로 요청할 수 없지만 `RESOURCEID=populated_places.1` 조회는 계속 사용할 수 있습니다. 조회 전용 계정의 변경과 잘못된 불리언은 거부됩니다. 이 옵션을 사용한 PostGIS 생성 요청은 지원하지 않는 동작으로 명시적으로 거부하며 기존 PostGIS 설정 경로를 유지합니다.

이 안내는 로컬 GeoPackage 표시 설정 범위입니다. Shapefile 정렬, 전체 로컬 저장소 쓰기, 파일 교체·복원과 전체 메타데이터 호환성은 별도 검증 범위입니다.
