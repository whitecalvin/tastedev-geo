"""Record actual insertion success and the newly measured Admin dependency."""
from pathlib import Path
import hashlib
import json

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
p = E / 'checkpoint.json'
d = json.loads(p.read_text(encoding='utf-8'))
d['previousGoalTurnClassification'] = {'classification': 'PROGRESS',
    'evidence': 'LEGACY-INSERT-QUALIFICATION-20261106.json',
    'nextActionChangedByActualBrowser': 'Unicode key controls work, but first save prepare503 exposed mismatched capability/transaction target selection'}
d['activeGate'] = 'B_COMPOSITE_TARGETED_EDIT_RECOVERY_LOOKUP'
d['nextAction'] = 'Finish existing targeted-edit-pipeline90879; preserve pending browser drafts and fresh row. Capture current Server Native, replay only failed Admin prepare/save, then second-browser stale conflict, current deletion and stale-delete conflict. Preserve insertion9 and prior Unicode reads by unchanged WFS/Store producer scope.'
d['nextImplementation']['next'] = d['nextAction']
d['currentGateRunner'] = {'runner': 90879, 'pipeline': 'targeted-edit-pipeline.json'}
d['nativeSourceMatchesRuntime'] = False
d['legacyInsertIdentity20261106'].update(
    status='SCOPED_IMPLEMENTED_DEV_VERIFIED',
    qualification='LEGACY-INSERT-QUALIFICATION-20261106.json',
    nativeSha256='b7e4b8495de9608cce14b183a4e3a34de7566af11aa25ff64ff12de6d3e7350f',
    nativeRunner=78128, writeConditions=9, nativeReplayPending=False,
    referenceNewRequests=0)
d['unicodeIdentifiers20261106']['pending'] = [
    'Targeted edit recovery lookup Server gates and new Native',
    'Resume original browser drafts from prepare503; verify update/delete and stale conflict',
    'Final producer-bound qualification and broader composite requirement audit']
d['targetedEditLookup20261106'] = {
    'status': 'SOURCE_IMPLEMENTED_GATES_RUNNING',
    'productionSource': 'crates/tastegeo-server/src/edit_operations.rs',
    'regressions': 'crates/tastegeo-server/src/edit_operations/tests/targeted_lookup.rs',
    'baseline': 'browser-unicode-b7e4b849-a-saved.json',
    'baselineSha256': sha(E / 'browser-unicode-b7e4b849-a-saved.json'),
    'pipeline': 'targeted-edit-pipeline.json', 'runner': 90879,
    'cause': 'lookup capability check used empty global targets while begin_for_types used explicit plan targets; independent published backends made a valid selected layer ambiguous',
    'fix': 'Use the same target set for capability and read transaction; retain router mixed/unknown rejection, read-only rollback, generation, owner and digest fences',
    'runtimeIncludesFix': False, 'browserDraftsRetained': True,
    'operatingDataTouched': False, 'wholeProductComplete': False}
d['runtimeAfterToolLoss20261106'] = {
    'observed': 'Old handles missing, exact recorded PIDs absent and ports free; PostgreSQL status stopped',
    'newNativeRunner': 78128, 'newAdminRunner': 94630,
    'postgisRunner': 70305, 'postgisObservation': 'postgis-resume-live.json',
    'dbReinitializationOrRestore': False, 'sourceRecompileForRuntimeLoss': False,
    'launcherNote': 'Ready PostGIS held by old launcher waiting for inherited pipe EOF; separate marker/data-dir observation verified readiness. Future launcher uses file output; no duplicate DB start.'}
p.write_text(json.dumps(d, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')

paragraph = ('> 2026-11-06 현재: Nativeb7e4b849에서 레거시 fid 속성과 점이 있는 레이어의 기존 복합키 삽입을 수정·실증했다. '
    'WFS D/R146·엄격 Clippy·개발 빌드와 실제 쓰기9조건이 고정 기준과 일치하며 원래 키/XML·기준 응답 해시를 재사용했다. '
    '한글 식별자 PostGIS D/R38·실제DB D/R각1, Native0a의 세 버전 전체/FID/스키마 조회 근거는 생산 범위로 보존한다. '
    '실제 Admin 두 브라우저에서 한글 복합키 표시·수정 금지와 초안을 확인했으나 첫 저장 prepare503으로 추가 제품 결함을 발견했다. '
    'Rust 복구 조회가 빈 전체 대상 capability 대신 실제 명시 대상 집합을 검사하도록 수정했고, 독립 백엔드·계정/다이제스트·옛 세대·롤백 실패 회귀를 추가했다. '
    'Server 검증 pipeline90879 진행 중이며 실행b7에는 이 마지막 수정이 없어 실제 저장/충돌 합격은 아직 아니다. '
    '초안·키·데이터·기존 성공 근거를 보존했고 도구 런타임 유실 후 같은 DB/실행 파일/Admin을 재빌드 없이 재개했다. '
    '시험 지도는 스타일 없는 초기 구성에 기준 default_point.sld를 전용 이름으로 명시 등록했다. '
    '전체 B/제품 미완료, 패키지·설치·배포·버전/태그·커푸 없음. 정본 resources/verification/postgis-composite-fids-20261102/checkpoint.json. '
    '아래는 이전 후보 기록이다.\n\n')
for path in [E / 'CURRENT.ko.md', R / 'IMPLEMENTATION_STATUS.md', R / 'IMPLEMENTATION_PLAN.md', R / 'RELEASE_READINESS.md']:
    text = path.read_text(encoding='utf-8')
    if not text.startswith(paragraph):
        path.write_text(paragraph + text, encoding='utf-8', newline='\n')

scope_path = R / 'docs/compatibility/product-scope.json'
scope = json.loads(scope_path.read_text(encoding='utf-8'))
for finding in scope['findings']:
    if finding['id'] == 'B-POSTGIS-UNICODE-IDENTIFIERS':
        finding['summary'] = 'Unicode-letter SQL identifiers retain existing UTF-8 length and delimiter limits. Store D/R38 and owned DB D/R1, Native0a full/FID/schema all-version comparisons pass. Nativeb7 repaired plain fid/dotted alias insertion and actual CRUD/rollback9 using fixed reference responses. Admin shows Unicode immutable keys; actual first prepare503 exposed targeted recovery lookup dependency now fixed in source, Server gates and browser retry pending. Arbitrary quoted identifiers and whole composite acceptance remain open.'
        finding['paths'] = ['crates/tastegeo-store-postgis/src/lib.rs', 'crates/tastegeo-store-postgis/src/unicode_identifier_tests.rs', 'crates/tastegeo-store-postgis/tests/isolated_unicode_identifiers.rs', 'crates/tastegeo-wfs/src/lib.rs', 'crates/tastegeo-server/src/edit_operations.rs']
        finding['qualificationScope'] = 'resources/verification/postgis-composite-fids-20261102/{unicode-key-http-0a5445d3.json,LEGACY-INSERT-QUALIFICATION-20261106.json,checkpoint.json}. Scoped backend/read/write passes; actual Admin final save/targeted lookup and whole finding remain open.'
    elif finding['id'] == 'B-WFS-LEGACY-PAYLOAD-PARITY':
        finding['summary'] += ' Nativeb7 additionally qualifies legacy unqualified fid and full dotted-type UseExisting insertion, bound by LEGACY-INSERT-QUALIFICATION-20261106.json; broader payload contracts remain partial.'
    elif finding['id'] == 'B-POSTGIS-COMPOSITE-FIDS':
        for name in ['crates/tastegeo-server/src/edit_operations.rs', 'crates/tastegeo-server/src/edit_operations/tests/targeted_lookup.rs']:
            if name not in finding['paths']:
                finding['paths'].append(name)
        finding['summary'] += ' Nativeb7 insertion/Unicode write scope is qualified. Actual two-backend Admin prepare503 revealed global-versus-targeted lookup selection; explicit target fix and safety regressions are implemented with Server gates/current browser retry pending.'
scope_path.write_text(json.dumps(scope, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print('Actual completed insertion scope and pending targeted Admin product fix recorded.')
