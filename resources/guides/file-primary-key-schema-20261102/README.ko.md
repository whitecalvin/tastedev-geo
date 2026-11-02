# GeoPackage 기본키 공개 스키마

기본키를 숨기면 일반 속성과 XSD 필드에서 제외되며, 피처 ID와 ResourceId/FID 조회는 유지됩니다. 노출하면 WFS1.0·1.1·2.0의 공개 XSD에서 `fid`는 `xsd:long`입니다. AUTOINCREMENT 자동 생성 키이거나 명시적 NOT NULL이 없으면 `minOccurs="0"`, `maxOccurs="1"`, `nillable="true"`로 선언되며, 자동 생성이 아닌 키에 NOT NULL을 명시하면 `minOccurs="1"`, `nillable="false"`를 유지합니다. 고정 GeoServer3.x의 공개 스키마 계약에 맞춘 값입니다.

이는 공개 선언을 맞추는 것으로, 원본 SQLite 기본키·내부 물리 스키마·저장된 식별자 값·DB 제약을 변경하거나 파일 쓰기를 활성화하지 않습니다. 기본값은 숨김이며, 명시적 설정이 없는 경우와 false/true 전환 및 재시작을 구분해 확인합니다.

관리 REST 설정 방법은 기존 resources/guides/local-vector-primary-keys-20261101/README.ko.md를 참고합니다. 조회 사용자 변경과 잘못된 불리언은 거부되며 설정·카탈로그 버전·원본 파일을 보존합니다.

일반 속성의 타입·필드 순서·구체적인 geometry XSD 타입과 전체 GML 동등성은 별도 B-LOCAL-VECTOR-TYPES-ENCODINGS 계약입니다. 기본키 표시·타입·발생 횟수·nullable 일치를 전체 스키마 동등성으로 해석하지 않습니다.
