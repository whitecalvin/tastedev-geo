# 개발 워크플로

## 작업 시작

1. 루트 지침 문서를 지정된 순서로 읽는다.
2. 관련 하위 `AGENTS.md`를 읽는다.
3. `tools/check-environment.ps1`로 핵심 6개 설정과 인증 역할 4개 설정의 존재, 두 reader/admin
   identity 쌍의 분리, 경로 및 외부 연결을 값 비노출로 검사한다.
4. 기준 버전 일치와 작업 트리 상태를 확인한다.
5. `IMPLEMENTATION_STATUS.md`의 기능을 `분석`으로 갱신한다.

## 기능 루프

1. 기준 Java 코드, 규격, fixture, 기존 Rust 코드를 분석한다.
2. 입력·출력·오류·권한·자원 제한을 계약과 테스트로 고정한다.
3. 가장 작은 수직 기능을 구현한다.
4. 적용 가능한 단위·통합·차등·골든·퍼징 시험을 실행한다.
5. 보안, 무제한 할당, panic, 동시성 및 API 파괴를 검토한다.
6. 호환성 문서와 상태 파일을 갱신한다.

## 필수 Rust 품질 게이트

Rust workspace 생성 후 모든 기능 변경에서 다음 검사를 사용한다.

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

## 기준 GeoServer 빌드

기준 소스 CI와 동일하게 고정된 Maven 배포판을 사용한다. Wrapper는 Apache 배포 ZIP의 SHA-512를 확인한 뒤 저장소 밖의 무시된 캐시에 설치한다.

```text
pwsh tools/mvnw.ps1 --version
pwsh tools/mvnw.ps1 -pl <module> -am test
```

기준 GeoServer 작업 트리에는 Wrapper 파일이나 빌드 설정을 추가하지 않는다.

## 비밀정보 처리

- `.env` 값을 출력하거나 문서·fixture·커밋에 기록하지 않는다.
- 연결 검사는 성공 여부와 안전한 오류 범주만 남긴다.
- 캡처 응답에서는 인증 헤더, 쿠키, 가변 식별자와 민감 데이터를 제거한다.
- `.env.example`은 안전한 예시만 유지한다.

## 기준 소스 기여 정책

기준 GeoServer 소스의 하위 지침에 따라 AI 보조 변경을 제출하기 전 사람이 내용을 이해하고 책임을 수락해야 한다. 이 작업에서는 사용자의 별도 지시 없이 PR이나 외부 제출을 수행하지 않는다.

## 체크포인트

각 작업 종료 시 변경 파일, 실제 명령과 결과, 차이, 위험 및 다음 정확한 작업을 `IMPLEMENTATION_STATUS.md`에 기록한다.
