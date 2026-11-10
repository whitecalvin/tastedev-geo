"""Refresh current source/runtime boundaries while preserving historical reports."""
from pathlib import Path
import hashlib
import json

R = Path.cwd()
E = Path(__file__).resolve().parent
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
pipeline = json.loads((E / 'legacy-feature-id-pipeline.json').read_text())
native = json.loads((E / 'native-live.json').read_text())
paragraph = (
    '> 2026-11-06 현재 실행 경계: B-POSTGIS-UNICODE-IDENTIFIERS의 Rust Unicode 식별자 수정은 '
    'PostGIS Debug/Release38씩·최소권한 실제DB D/R각1 및 Native0a5445d3의 '
    'WFS 세 버전 전체/FID 조회·스키마 비교를 통과했다. 실제 쓰기에서 추가로 드러난 '
    '레거시 feature fid 속성 거부와 점이 포함된 레이어의 UseExisting 복합키 접두사 오류를 '
    'WFS 제품 코드에서 수정했고, 엄격 Clippy·WFS Debug/Release146씩 통과했다. '
    '새 실행 파일 빌드 후 원래 요청/키로 실패한 쓰기만 재개하며 GeoServer 성공 응답은 '
    '원본 스크립트·키·응답 해시로 재사용한다. 현재 실행 Native0a에는 마지막 WFS 수정이 없으므로 '
    '현재 소스의 실제 쓰기 합격으로 주장하지 않는다. Admin 입력은 기존 산출물과 동일하고 '
    '정상 종료된 격리 Admin을 같은 계정·초안·작업 기록으로 재개했다. '
    '한글 키의 실제 두 브라우저 편집은 남아 있다. 전역 REST Native470의 한정 인수와 '
    '기존 근거는 당시 생산 범위로 보존하며 전체 B/제품 완료가 아니다. '
    '패키지·설치·운영 배포·버전/태그·커푸 없음. 정본 '
    'resources/verification/postgis-composite-fids-20261102/checkpoint.json. '
    '아래 본문은 이전 후보의 역사적 기록이다.\n\n'
)
for target in [E / 'CURRENT.ko.md', R / 'IMPLEMENTATION_STATUS.md',
               R / 'IMPLEMENTATION_PLAN.md', R / 'RELEASE_READINESS.md']:
    text = target.read_text(encoding='utf-8')
    if text.startswith(paragraph):
        continue
    if target.parent == E:
        archive = E / ('CURRENT-before-legacy-insert-' + sha(target)[:16] + '.ko.md')
        if not archive.exists():
            archive.write_bytes(target.read_bytes())
    target.write_text(paragraph + text, encoding='utf-8', newline='\n')
p = E / 'checkpoint.json'
d = json.loads(p.read_text(encoding='utf-8'))
d['previousGoalTurnClassification'] = {
    'classification': 'NO_IMPLEMENTATION_PROGRESS_STATUS_REPLY_ONLY',
    'resume': 'Revalidated source-gate inputs and observed owned pipeline90264 live; continued exact failed-write replay and real browser preparation.'}
d['nativeSourceMatchesRuntime'] = False
d['nextConcreteCompositeGap']['sourceImplementationPending'] = False
d['nextConcreteCompositeGap']['status'] = 'UNICODE_SOURCE_IMPLEMENTED_READS_VERIFIED_LEGACY_WRITE_DEPENDENCY_PENDING'
d['nextAction'] = 'Finish existing legacy-feature-id release-build, capture Native, identity-check owned replacement, replay failed writes with original keys and verified reference responses, then actual Unicode Admin editing.'
d['nextImplementation']['next'] = d['nextAction']
d['unicodeIdentifiers20261106']['currentGate'] = pipeline['activeGate']
d['legacyInsertIdentity20261106']['pipeline'] = 'legacy-feature-id-pipeline.json'
d['legacyInsertIdentity20261106']['replayScript'] = 'replay-legacy-insert-native.py'
d['legacyInsertIdentity20261106']['adminFixtureScript'] = 'unicode-admin-fixture.py'
d['legacyInsertIdentity20261106']['adminRuntime'] = {
    'runner': 24137, 'buildId': '116gQLJfD4cUtxOR1GEHT',
    'unchangedInputsVerified': True, 'twoBrowserLoginObserved': True,
    'unicodeEditVerified': False}
p.write_text(json.dumps(d, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print('Current pending source/runtime boundary and restart point recorded; history retained.')
