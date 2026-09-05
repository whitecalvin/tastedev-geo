# ADR 0003: HTTP 클라이언트 주소와 요청 제한 경계

- 상태: 승인됨
- 기능 ID: `P1-02`

## 결정

- 기본 정책은 전달 헤더를 무시하고 직접 연결 peer 주소만 신뢰한다.
- `X-Forwarded-For`는 직접 peer가 명시된 신뢰 CIDR에 포함될 때만 해석한다.
- 주소 체인은 서버 쪽에서 역순으로 검사하고 첫 비신뢰 주소를 원 클라이언트로 사용한다.
- 신뢰 proxy가 보낸 잘못된 주소 체인은 조용히 대체하지 않고 명시적 오류로 처리한다.
- body, output, timeout과 동시성 제한은 HTTP dispatch 앞의 공통 계층에서 적용한다.
- 동시성은 Router clone별 제한이 아니라 프로세스 전체 공유 semaphore로 제한한다.

## 근거

전달 헤더를 무조건 신뢰하면 IP 기반 감사·제한을 우회할 수 있다. 전역 semaphore는 여러 연결과 service clone 사이에서도 동일한 상한을 보장해야 한다.

## 검증

- 비신뢰 peer의 위조 헤더 무시
- 다단 신뢰 proxy 체인의 역순 해석
- 잘못된 전달 주소 거부
- timeout, 과대 body, 전역 동시성 상한
- 취소 시 permit 반환
- 활성 요청의 graceful drain
