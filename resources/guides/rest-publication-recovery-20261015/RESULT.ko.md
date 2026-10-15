# REST 발행 응답 유실·중복 재시도·중단 복구 검증

- 상태: **DEV_VERIFIED_REST_PUBLICATION_RECOVERY**, 2026-10-15.
- 기준: main `54a8733665a44350956a28764fad554bc9c67e49` + 미커밋 소스 해시. 소스/Native/Admin 버전은 0.2.7을 유지합니다. [checkpoint](checkpoint.json), [소스 입력](source-inputs.json), [산출물](artifact-manifest.json), [독립 해시 재확인](record-verification.json)이 정본입니다.
- 기존 작업·운영 데이터·검증 원본을 보존했습니다. 이 작업은 커밋/푸시·버전 변경·설치 패키지 생성/시험·서명/배포를 포함하지 않습니다.

## 구현과 확인된 결함 수정

1. Admin이 UUID 단계 키와 원래 ETag를 의도 기록에 먼저 저장합니다. 의도 저장 실패 시 Server에 전송하지 않습니다. 응답이 유실되거나 프로세스가 중단되면 같은 키와 요청으로 재시도합니다.
2. Native `GET/POST /rest/publication-operations/{key}`가 인증 주체와 Admin 계정/issuer·연결의 HMAC 범위를 결합합니다. 같은 키의 다른 요청은 409, 다른 소유자의 조회/실행은 404입니다. 조회 전용 쓰기는 403이며 브라우저에는 내부 키/소유 범위를 노출하지 않습니다.
3. 카탈로그 변경과 처리 결과/요청 digest/결과 지문을 한 상태 파일에 원자적으로 저장해 성공 후 결과 기록 사이의 간극을 없앴습니다. 기존 일반 저장도 영수증을 보존합니다. 기존 결과 재전송은 상태 revision을 증가시키지 않습니다.
4. 커밋 시점 지문을 현재 상세 조회와 대조해 응답 유실 뒤 타인이 변경한 저장소/레이어를 자동 채택하거나 덮어쓰는 결함을 막았습니다. 성공한 조건부 PUT은 기존 결과를 ETag 재평가보다 먼저 확인하며, 새 의도의 stale ETag는 계속 거부합니다.
5. Native의 시간 기반 잠금 탈취를 커널 잠금으로 교체했습니다. 오래된 mtime의 살아 있는 잠금도 거부하고 프로세스 종료 후 커널이 해제합니다. 앵커 파일은 남겨 inode 교체 경쟁을 피합니다.
6. Admin은 정규화한 경로의 로컬 소켓 게이트 안에서 소유자를 먼저 확인하고 같은 호스트의 종료 PID만 복구합니다. nonce/marker 재확인과 복구 revision/횟수 기록을 적용했습니다. 살아 있는/다른 호스트/불명확한 잠금과 포트 충돌은 실패로 처리합니다.
7. 도움말의 기존 리소스별 요청은 동등 미리보기이며 실제 쓰기는 새 endpoint임을 명시했습니다. 실제 지도와 밝은/어두운/390px 화면을 확인했습니다.

## 검증 결과와 재사용

| 게이트 | 결과/범위 |
| --- | --- |
| Native Debug | distinct 253 PASS, 8 ignored. 최초 library 232 PASS/1 기존 잠금 기대 실패 후 해당 1건 수정·재개, 새 회귀 3건 및 bin 17건 PASS |
| Native Release | 전체 253 PASS/8 ignored, 최종 결과 지문 변경 관련 3건 재검증; 무효화되지 않은 나머지 재사용 |
| Native lint/build | 전체 적용 Clippy, fmt, 최종 Release build PASS; Clippy 실패 수정 뒤 해당 단계부터 재개 |
| Admin | distinct 248 PASS = 유지된 229 + 최종 publication/registry 17 + server 2. 전체 및 변경 범위 lint, 최종 production build/TypeScript PASS |
| REST 목록 | 현재 Native 172 경로/메서드와 생성 목록 check PASS; 전체 endpoint의 실제 수용 완료를 뜻하지 않음 |
| 실제 통합 | 최종 동일 산출물로 13개 격리 사례 PASS, 실제 PostGIS WFS 1피처/PNG 지도 및 두 독립 Chromium 프로세스 |
| 이전 검증 | auth/session/connection/lockfile 8개 입력 SHA 재확인. 기존 실제 만료/재로그인·IdP 근거는 유지하고 이번 작업에서 반복하지 않음 |

[게이트 명령/시간/종료 코드](gates.json), [실패를 포함한 원본 로그 바이트](gate-records.json), [실제 사례 결과](browser-results.json), [이전 입력 대조](unchanged-auth-reuse.json)를 보존했습니다. 최초 실패나 중간 성공을 최종 완료로 대체하지 않았습니다. Admin 단위 테스트에는 별도 Debug/Release 모드가 없어 같은 명령을 이름만 바꿔 중복 실행하지 않았습니다. 실제 통합은 최적화 산출물로 진행했습니다.

## 실제 격리 시나리오 13개

1. 커밋 뒤 응답 유실 → 503 pending → 동일 키 결과 재생, 추가 카탈로그 쓰기 없음.
2. 커밋 뒤 실제 Admin 강제 종료 → 재시작 → 실제 UI에서 죽은 잠금 복구·기존 결과 확인, 중복 없음.
3. dispatch 전 실제 Server 종료 → 재시작 → 같은 의도 1회 커밋.
4. durable commit 뒤 Server 종료/응답 유실 → 재시작 후 영수증/카탈로그 유지, revision 추가 없음.
5. 오래된 mtime의 실제 커널 잠금 보유 → 저장 거부·결과 미생성 → 보유 프로세스 종료 후 동일 키 성공.
6. 같은 키의 동시 Native 요청 → 201/201·replayed false/true·한 번 커밋. 다른 본문 409, 다른 계정 404, viewer 403, 자신의 조회 200.
7. 살아 있는/다른 호스트 Admin 잠금 보존. 타 계정은 404로 복구 불가, marker 내용 불변.
8. 저장소 생성 응답 유실 뒤 외부 schema 변경 → 원래 결과 재생 후 현재 리소스 불일치 409, 후속 피처 타입 미생성.
9. 실제 UI에서 6단계 PostGIS 발행 → 5개 쓰기 영수증, WFS/PNG, 밝은/어두운/390px 가로 넘침 없음.
10. dispatch 전 실제 Admin 종료 → 저장된 키·미커밋 확인 → 잠금 복구 후 1회 생성.
11. 스타일 조건부 PUT 응답 유실 → 원래 ETag로 기존 결과 재생, 중복 갱신 없음.
12. 같은 PUT 응답 유실 뒤 타인 레이어 변경 → 409, queryable=false와 기존 결과 보존.
13. 독립된 두 editor 브라우저의 동일 revision 실행 → 200/409, Native 쓰기 1회.

모든 사례는 Native SHA `1c04f657a33c747ac6b2a956114ef5c8c00088fc84af1c4d89fdb1d5e9842c9c`, Admin entry SHA `b15a2ca5d05875f6ef6f675070314e2bf701062ed22c9c1991ba8798ef3e0b8a`에 결합됩니다. 전체 standalone 파일도 산출물 manifest로 확인했습니다.

## 격리·종료·보존

PostgreSQL 18.0/PostGIS 3.6은 기존 검증의 vendor 바이너리를 재사용하되 새 소유 클러스터/DB `geo_publish`, schema `qa_publish`, points 테이블을 사용했습니다. Native 6866, Admin 3266, proxy 6867, DB 5566은 모두 loopback입니다. 운영 서비스 등록/운영 데이터 쓰기 없이 실행했습니다. [원본 행](original-rows.jsonl)은 `id=1, name=preserved, SRID=4326;POINT(127 37)` 그대로입니다.

[종료 확인](shutdown.json)에서 네 포트 모두 닫힘을 확인했습니다. fixture·DB·state·중간/최종 build·기존 근거는 제품 `resources/verification/rest-publication-recovery-20261015`에 보존했습니다. 이 guide는 재현 스크립트와 검토 가능한 핵심 근거를 추적합니다. 원본 범위 해시는 [evidence manifest](evidence-manifest.json)에, 소유 정보가 제거된 결과 요약은 [Native outcomes](native-outcomes.json)에 있습니다.

## 제한과 운영 조건

유효한 영속 상태와 안정된 Admin 비밀 키·계정/issuer·연결·Native 주체가 전제입니다. 자동 영수증 삭제는 없으며 4096개 한도에서 실패합니다. 상태 전체를 과거로 되돌리거나 영수증을 삭제하면 중복 방지 보장을 잃을 수 있습니다. 백업/복구 시 카탈로그와 영수증을 함께 보존해야 합니다.

단일 Windows 호스트의 정상 저장소에서 프로세스 강제 종료 경계를 검증했습니다. 저장장치 손상·전원 단절·전체 snapshot rollback, 공유/네트워크 파일시스템·다중 호스트·이전 바이너리 혼용/다운그레이드, 모든 geometry/CRS/OGC/외부 IdP는 검증하지 않았습니다. 확인 불가능한 잠금과 이전 키 없는 불명확 기록은 운영자 확인 대상입니다. 전체 다단계 발행은 하나의 분산 트랜잭션이 아니며 성공 단계를 자동 삭제하지 않습니다. 독립 QA/설치/출시 완료로 해석하지 않습니다.
