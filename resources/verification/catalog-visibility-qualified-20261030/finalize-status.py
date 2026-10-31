from pathlib import Path
import json
import subprocess

root = Path.cwd()
raw = root / 'resources/verification/catalog-visibility-20261030'
assert json.loads((raw / 'native-legend-qualified-results.json').read_text())['pass']
assert json.loads((raw / 'admin-browser-results.json').read_text())['pass']
head = subprocess.check_output(['git', 'rev-parse', '--short', 'HEAD'], text=True).strip()
title = '## Catalog visibility modes and embedded Node — 2026-10-30'
body = f'''{title}

**SCOPED_DEV_VERIFIED · A-CATALOG-VISIBILITY-MODES · baseline {head} / 0.2.30 / Rust1.99.1 / Node24.22.2**. 새 런타임은 HIDE를 저장하고, 모드 없는 기존 보안 상태·백업은 CHALLENGE로 읽습니다. HIDE·CHALLENGE·MIXED의 목록/메타데이터/실제 데이터 접근을 분리하며 모드는 영속 저장 성공 후에만 적용합니다. 전역 레이어 REST 조회, 연결·버전에 고정된 Admin 공개 모드 변경·저장 후 재조회와 관리자 전용 도움말 샘플을 추가했습니다. 탭의 도움말이 전역 선택 연결을 대신 사용하던 결함, 보안 관리 별칭·인코딩 경로의 권한 우회, HIDE DescribeFeatureType 예외 항목 및 HTTP200 XML 범례 오류 처리를 수정했습니다.

기준 GeoServer2.27.1/c7e6e87은 그대로 고정했습니다. 최종 Native 동일 조건126과 재시작·XML·기존 백업 등6, 실제 두 연결 브라우저11, 기존 공통 보안 계약36을 현재 후보로 검증했습니다. 비교 범위는 HTTP/인증 challenge/예외 코드·locator/목록 식별자/REST 주요 필드/피처 ID/PNG·TIFF 서명입니다. 전체 RGB·알파나 모든 OGC 버전의 동등성 판정은 아닙니다. Native Debug290의 범위 결과와 마지막 수정 관련4 재검사, 관련 Release 검사, Clippy·Release 빌드가 통과했습니다. Admin 고유350은 전체 검사에서349 통과와 부하 시간 초과 lease1의 단독 통과로 확인했으며, 전체 lint·production/TypeScript 및 로드맵16 검사가 통과했습니다. 별도 검사의 재시도를 고유 사례 수에 더하지 않았습니다.

Windows·macOS의 기존 Node24.22.2 pin을 보존하고 Linux tar.gz·AppImage 입력의 누락을 수정했습니다. 모든 Linux 페이로드에 동일 런타임·LICENSE·VERSION을 포함하고 tar 설치는 시스템 Node 대신 내장24.22.2를 확인해 사용합니다. shell 문법·pin·기존 실행 파일 버전/해시를 확인한 소스 검증이며 패키지·설치 결과를 생성하거나 합격 처리하지 않았습니다.

이전 근거74와 샘플·운영 데이터·복구 키·기존 변경은 보존했습니다. 디스크 부족으로 실패한 링크는 대체된 동일 컴파일 단위 캐시2만 독점 잠금 확인 후 정리하고 재개했습니다. 실행 파일·심볼·검증 근거는 보존했습니다. strict i18n 기존 누락(대부분188, 영어185)은 남아 있고 새 모드 문구는24개 번역에 추가했습니다. 공통 upstream 자격 증명을 사용하는 연결의 사용자별 투명 위임, 모든 카탈로그·보안 기능이나 A단계 전체 완료를 주장하지 않습니다. A~F 및 전체 제품 완료는 미완료입니다. 다음 실행 단위는 **A-REQUEST-RESOURCE-BOUNDS**, 이후 OWS 계약 검토입니다. 패키지·설치 시험·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다.

근거: `resources/verification/catalog-visibility-qualified-20261030/RESULT.ko.md`, `contract-review.json`, `checkpoint.json`. 아래는 당시 후보의 역사적 기록입니다.

'''
for name in ['IMPLEMENTATION_STATUS.md', 'RELEASE_READINESS.md', 'IMPLEMENTATION_PLAN.md',
             'apps/admin/IMPLEMENTATION_STATUS.md', 'docs/PRODUCT_COMPLETION_PLAN.md']:
    p = root / name
    s = p.read_text(encoding='utf-8')
    assert title not in s, name
    first, rest = s.split('\n', 1)
    p.write_bytes((first + '\n\n' + body + rest.lstrip('\n')).encode())
p = root / 'resources/verification/catalog-visibility-qualified-20261030/RESULT.ko.md'
p.write_bytes(('# 카탈로그 공개 모드 및 내장 Node 검증\n\n' + body).encode())
tasks = root.parents[2] / 'agents/dev-01/TASKS.md'
assert tasks.is_file(), tasks
s = tasks.read_text(encoding='utf-8')
entry = '\n## TASTEGEO A-CATALOG-VISIBILITY-MODES — 2026-10-30\n\n'
assert entry not in s
s += entry + '격리 GeoServer2.27.1 기준126 조건·Native 수명주기6·브라우저11·기존 보안36을 검증했습니다. HIDE/CHALLENGE/MIXED 영속화·Admin 연결 고정 관리와 보안 별칭 권한 검사를 구현했습니다. Node24.22.2 Linux 전체 페이로드 입력을 수정했으며 패키지·설치·배포는 하지 않았습니다. 전체 제품·A단계 완료 아님. 다음 A-REQUEST-RESOURCE-BOUNDS. 근거: sources/v1.0/tastedev-geo/resources/verification/catalog-visibility-qualified-20261030/RESULT.ko.md.\n'
tasks.write_bytes(s.encode())
