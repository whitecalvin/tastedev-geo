"""Record the live-runtime/source boundary while the new server is being qualified."""
from pathlib import Path
import hashlib, json, shutil
E = Path(__file__).resolve().parent
R = Path.cwd()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
for name in ['CURRENT.ko.md','checkpoint.json']:
    destination = E / (name + '.before-core-profile-20261105')
    if not destination.exists(): shutil.copy2(E / name, destination)
p = E / 'checkpoint.json'
record = json.loads(p.read_text())
record['current'].update(nativeSourceMatchesRuntime=False, phaseRunner=None,
    sourcePending='Explicit history opt-in; stable core WFS FID after delete/reinsert',
    currentGate='server-debug', currentGateRunner=66836,
    invalidatedPhase='composite-phase-core-profile-invalidation.json')
record['nextAction'] = 'Finish core-profile server Debug/Release/lint/build; capture new candidate; resume failed single-key WFS2 profile only; then re-evaluate phase qualification.'
p.write_text(json.dumps(record, ensure_ascii=False, indent=2)+'\n', encoding='utf-8')
text = (E / 'CURRENT.ko.md').read_text(encoding='utf-8')
text = text.replace('## 재개 지점\n', '''## 추가 발견과 현재 소스 경계 — 일반 WFS FID

단일 키 회귀에서 WFS2 삭제 후 동일 키 삽입이 실제 ID 대신 이력 ID single_baseline.9-v3를 반환했다(single-key-06757efc.json). 일반 핸들러가 메모리 이력을 자동으로 생성하던 것이 원인이다.
기본 핸들러는 실데이터 ID 계약을 사용하도록 수정했고, 명시적 with_version_manager/영속 이력 경로의 버전 탐색은 유지한다. 재사용 키 반복 삽입·현재 GML/JSON 조회와 명시 이력 테스트를 분리했다. 아직 새 실행 파일 검증 전이므로 현재 실행 Native06757efc와 소스는 다르다.
실패한 검사에서 남은 본인 fixture 행9만 WFS로 삭제해 원래2행 해시를 복원했다(single-key-failed-insert-cleanup.json). 원본 실패 응답과 이력 파일은 보존한다.
이전 phase runner30169는 소스 수정 전에 소유 트리만 중지했다. 직전 전체 Debug1231/37 ignored 성공은 이전 소스의 기록이며 새 후보 전체 합격으로 승격하지 않는다. 부분 Release 로그와 캐시는 보존한다.

## 재개 지점
''')
start = text.index('composite-phase-gates.py를 현재 소스로 Debug부터 재개했다.')
end = text.index('그 뒤 전체 B 요구사항', start)
text = text[:start] + 'core-profile-pipeline.py의 서버 Debug·Release·엄격 Clippy·개발 실행 파일 빌드부터 완료한다. 새 실행 파일로 원래 실패한 WFS2 조건을 재개하고, 이전 성공 조건은 생산 입력 범위로 재사용한다. 현재 server-debug runner66836 진행 중이다.\n' + text[end:]
(E / 'CURRENT.ko.md').write_text(text, encoding='utf-8', newline='\n')
for name in ['IMPLEMENTATION_STATUS.md','IMPLEMENTATION_PLAN.md','RELEASE_READINESS.md']:
    p = R / name
    before = E / (name+'.before-core-profile-20261105')
    if not before.exists(): shutil.copy2(p, before)
    text = p.read_text(encoding='utf-8')
    text = '> 현재 추가 결함: 기본 WFS의 키 재사용이 이력 ID를 반환하던 연결을 수정했다. 명시적 이력 설정은 유지한다. 서버 관련 검증·새 실행 후보 확인 진행 중이며 Native06757efc와 현재 소스는 아직 다르다. 이전 통합 검사 runner30169는 입력 무효화로 중지하고 근거·캐시를 보존했다. 최신 재개 지점은 resources/verification/postgis-composite-fids-20261102/CURRENT.ko.md를 따른다.\n\n' + text
    p.write_text(text, encoding='utf-8', newline='\n')
print('Source/runtime boundary and first invalidated gate recorded')
