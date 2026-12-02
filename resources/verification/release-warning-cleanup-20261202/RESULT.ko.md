# 출시 로그 경고 점검 — 2026-12-02

## 범위와 결과

- 기준: 붙여넣은 v0.3.2 출시 로그의 고정 입력 `dcbdd94224a4`. 로그는 당시 Windows·Linux·macOS 빌드의 중간 출력이며 이번 작업의 변경을 포함하지 않는다.
- Admin의 감사 파일과 다운로드 임시 파일은 실행 시 결정되는 경로다. 해당 경로를 Turbopack 파일 추적 입력에서 제외했다. 격리 `next build`가 경고 없이 종료했다(exit 0). 앱의 실제 파일 쓰기·읽기 동작은 유지했다.
- vendored `freetype-sys`의 C 콜백 포인터 비교 derive에 한정해 Rust 진단을 억제했다. FFI 자료형과 런타임 동작은 바꾸지 않았다. `cargo check -p freetype-sys --locked` 및 `--release --locked`는 exit 0이며 해당 포인터 경고는 0건이다. 마지막 Debug 증분 확인에는 로컬 파일 시스템의 hard-link 실패 후 복사 안내가 1건 나왔다. macOS 고정 입력 빌드에 표시된 포인터 경고 14건은 이전 소스의 출력이다. 현재 변경의 macOS 빌드는 실행하지 않았다.
- 제품 로컬 `release.build.env`의 `RELEASE_NOTES`를 `required`로 설정했다. 변경 사항이 없는 판의 자리 채우기 노트를 게시하는 대신 출시 전에 멈추도록 하는 설정이다. 설정 파서에서 `RequireReleaseNotes=True`를 확인했다. 현재 `docs/releases/v0.3.2.md`의 자리 채우기 문구와 빈 `next.md`는 사실대로 보존했다. 이번 경고 정리 자체는 사용자 기능 변경이 아니므로 릴리스 노트를 꾸며 쓰지 않았다.
- npm의 `esbuild`·`sharp`·`unrs-resolver` 설치 스크립트 미승인 안내는 기존 실행 정책의 결과다. 스크립트 승인 목록을 넓히지 않았고, 앱 빌드는 이 스크립트 없이 통과했다.
- 읽기 권한이 없는 과거 검증 폴더 2곳의 Git 경고는 고정 입력의 과거 기록이다. 폴더 권한·자료는 변경하지 않았다.

## 변경 범위 검증

- 소스 SHA-256: `audit.ts` `a67c4368860d3f6aa12560adbb19b21d270a88a4a03a2674e8b3a1940e0627bd`, `response-spool.ts` `d964004b417131c3f15807794ebc24cc505cea8c9b8f2cebae26d06a76da6013`, `freetype-sys/src/lib.rs` `75111abed42ce7da625ab693ca67452bfd566040d7c69ba681e4e48a6c19a7d5`. Admin 테스트·빌드 이후 변경은 두 TS 파일의 줄 끝을 저장소 작업 사본 형식인 CRLF로 정규화한 것뿐이다.
- Admin `tests/feature-download.test.ts`·`tests/roles.test.ts`: 5/5 통과.
- Admin `tests/response-bounds.test.ts`: 12/12 통과.
- 변경된 Admin 파일 ESLint: 통과.
- 격리 Admin production build (`TASTEGEO_DIST_DIR=.next-verify`): exit 0, Turbopack 파일 추적 경고 0건.
- FreeType Debug/Release `cargo check`: 각각 exit 0, 해당 포인터 경고 0건.
- `git diff --check`: 통과. 패키지 생성·설치·게시·운영 배포는 실행하지 않았다.

## 제한

현재 실행 중이거나 이미 고정된 v0.3.2 출시 입력은 이 소스 변경으로 소급 변경되지 않는다. npm 설치 스크립트 안내는 보안 정책에 따른 의도된 상태다. FreeType의 비교 의미를 보장한다는 뜻으로 진단 억제를 해석해서는 안 된다.
