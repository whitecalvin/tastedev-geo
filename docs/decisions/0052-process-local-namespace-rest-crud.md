# ADR 0052: Process-local namespace REST JSON CRUD

## 상태

승인 — core JSON profile, process-local

## 결정

- `/rest/namespaces.json`과 `/rest/namespaces/{prefix}.json`에 list, get, create, update, delete를 제공한다. PUT은 URI 변경만 허용하고 path와 document prefix가 다르면 기존 snapshot을 보존한 채 거부한다.
- 생성 JSON은 기준 GeoServer와 같은 `{"namespace":{"prefix":...,"uri":...}}` envelope를 사용한다. 같은 prefix의 workspace가 없으면 namespace와 함께 하나의 검증 대상 snapshot에서 자동 생성한다.
- 중복 prefix, malformed/oversized body와 catalog validation 실패는 기존 snapshot을 보존한다. resource 또는 layer가 prefix를 참조하면 삭제와 generation 발행을 거부한다.
- namespace REST 권한은 workspace 권한과 분리된 `REST/namespaces` collection grant로 평가하며 기본 거부를 유지한다.

## 검증

기준 소스의 `NamespaceTest`와 `NamespaceController`에서 JSON envelope, 동일 prefix workspace 자동 생성, prefix 불변 update와 참조 중 삭제 거부 계약을 확인했다. REST 수직 시험은 create/get/update/delete, JSON 표현, 자동 workspace 생성, prefix 변경 거부와 성공한 변경에만 generation이 증가함을 검증한다. 별도 catalog 회귀는 참조 resource가 있을 때 삭제가 실패하고 snapshot과 generation이 유지됨을 검증한다.

## 제한

ADR 0063/0064의 별도 durable state와 live handler transaction에 포함되며 원본 data_dir는 계속 read-only다. XML/HTML, default namespace 전환과 기준 서버에 인증된 live CRUD 차등은 미완료다. 참조 중 삭제의 HTTP 상태는 현 core profile에서 conflict로 모델링하며 기준 GeoServer의 legacy unauthorized 응답과 동일하다고 주장하지 않는다.
