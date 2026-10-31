"""Finalize development receipts after executable gates; generated roadmap is separate."""
exec(compile((__import__('pathlib').Path(__file__).with_name('qualify.py')).read_text(encoding='utf-8'), __file__, 'exec'))
import re

scope_file = ROOT / 'docs/compatibility/product-scope.json'
scope = read(scope_file)
configured = next(f for f in scope['findings'] if f['id'] == 'A-OWS-CONFIGURED-VERSIONS')
configured.update(status='implemented-scoped-dev-verified',
    summary='Global WMS/WFS/WCS disabledVersions import, JSON/XML settings, durable negotiation and actual Admin version/error display;117 measured comparisons. Workspace overrides remain separate.',
    paths=['crates/tastegeo-catalog/src/lib.rs', 'crates/tastegeo-rest-api/src/service_versions.rs',
           'crates/tastegeo-server/src/capabilities_negotiation.rs', 'crates/tastegeo-server/src/lib.rs',
           'apps/admin/components/service-panel.tsx', 'apps/admin/lib/tastegeo/capabilities.ts',
           'apps/admin/lib/tastegeo/dashboard.ts'],
    acceptance=['Match measured3.x global disabled-version KVP/XML behavior and typed REST settings.',
                'Preserve absent settings, empty-list reset, partial updates, authentication, restart and legacy schema reads.',
                'Show actual negotiated versions/error documents through actual Native and GeoServer Admin connections.'],
    requiredGates=['native-debug', 'native-lint', 'native-release-build', 'native-related-release-tests',
                   'native-format-changed', 'ows-differential', 'ows-auth-http', 'browser'])
workspace_id = 'A-OWS-WORKSPACE-SERVICES'
if not any(f['id'] == workspace_id for f in scope['findings']):
    scope['findings'].append({
        'id': workspace_id, 'stage': 'A', 'risk': 3, 'features': ['OWS-001', 'CAT-001'],
        'dependsOn': ['A-OWS-CONFIGURED-VERSIONS'], 'status': 'needs-analysis',
        'summary': 'Source-level gap: GeoServer resolves workspace ServiceInfo and global fallback; Native currently imports/applies global service policy only. Workspace runtime equivalence is not measured.',
        'paths': ['crates/tastegeo-catalog/src/lib.rs', 'crates/tastegeo-server/src/lib.rs',
                  'crates/tastegeo-server/src/capabilities_negotiation.rs'],
        'acceptance': ['Measure workspace enabled/disabledVersions overrides and missing-override global fallback against pinned3.x runtime.',
                       'Implement workspace REST/import/persistence, virtual service routing and permission-preserving negotiation as one contract.',
                       'Verify separate workspace settings, current connection binding, restart and error behavior; preserve global117 and baseline168.']})

def counts(name):
    text = (RAW / name).read_text('utf-8', errors='replace')
    found = re.findall(r'test result: ok\. (\d+) passed; 0 failed; (\d+) ignored', text)
    assert found and not re.search(r'test result: FAILED|error: test failed', text), name
    return {'passed': sum(int(a) for a, _ in found), 'ignored': sum(int(b) for _, b in found)}

current_debug_text = (RAW / 'debug-server-current.log').read_text('utf-8')
assert '266 passed; 3 failed; 8 ignored' in current_debug_text
resumed_debug = {n: counts(n) for n in ['debug-resume-disconnect.log', 'debug-resume-shutdown.log',
                                       'debug-resume-jwt.log', 'debug-resume-probe.log']}
assert sum(d['passed'] for d in resumed_debug.values()) == 4
bin_text = (RAW / 'debug-bins-resume.log').read_text('utf-8')
assert len(re.findall(r'^test .* \.\.\. ok$', bin_text, re.M)) == 16
server_debug = {'passed': 286, 'ignored': 8,
    'firstAttempt': '266 pass/3 fail/8 ignored in lib; bins not reached. Two socket10013 and JWT local-provider failure.',
    'resume': resumed_debug,
    'boundary': 'Failed lib3 reran with sandbox restriction lifted and passed. Bins16 passed; readiness socket probe waited under sandbox, own run interrupted and only that probe reran outside restriction and passed. Same source/test executables, no full repeated suite.'}
for n in ['release-build-final.log', 'clippy-current.log', 'clippy-server-final.log']:
    assert 'Finished ' in (RAW / n).read_text('utf-8', errors='replace'), n
assert not (RAW / 'format-changed.log').read_text().strip()
gates = {
    'status': 'SCOPED_GLOBAL_CONFIGURED_VERSIONS_DEV_VERIFIED',
    'baselineCommit': '6dea4c2f37f4aef6a3e127ad693d0db45c9b8d6b', 'worktreeDirty': True,
    'nativeSha256': native_hash, 'adminBuildId': 'l7UzGMvvnU9FlmMIjM9IE',
    'debug': {'workspace': counts('debug-workspace.log'), 'componentsFinal': counts('debug-components-final.log'),
              'serverCurrent': server_debug,
              'reuse': 'Full workspace ran once. Final catalog/REST/server components reran after XML/import changes; final server reran after XML Content-Type helper. Other unchanged workspace components reuse that full run; no blended whole-candidate count.'},
    'lint': {'workspace': 'clippy-current.log PASS', 'serverAfterFinalHelper': 'clippy-server-final.log PASS'},
    'release': {'build': 'release-build-final.log PASS; final-r2',
                'relatedTests': {n: counts(n) for n in ['release-server-tests.log', 'release-api-tests.log', 'release-catalog-tests.log', 'release-media-final.log']},
                'reuse': '7 negotiation +2 REST +2 catalog inputs unchanged by late XML media helper; final helper1 additionally tested.12 distinct Release tests. Superseded first executable is not current.'},
    'admin': {'uniqueTests': 377, 'generalFullBeforeLastHelper': 372, 'server': 4,
              'finalCapabilities': 2, 'overlap': 'The existing request-query case overlaps general372; only metadata case adds1.',
              'lint': ['admin-lint-final.log', 'admin-panel-lint-final.log'],
              'productionBuild': 'admin-build-display-final.log; TypeScript included; both generated TS inputs restored and hashes verified'},
    'runtime': {'configuredComparisons': 117, 'configuredOwsKvp': 72, 'configuredXml': 16,
                'configuredRestStatusAndReadback': 29, 'baselineComparisons': 168, 'different': 0,
                'modes': 126, 'lifecycle': 6, 'http': 63, 'responseInjectedBrowser': 3,
                'actualNativeAndGeoServerBrowser': 18, 'pageErrors': 0, 'globalSourceImport': 5,
                'authPersistenceExtras': 6},
    'format': {'changedSevenFiles': 'PASS; format-changed.log',
               'workspace': 'FAIL retained from prior audit: unchanged catalog_visibility.rs; no whole-workspace fmt pass claim'},
    'knownLimits': ['Strict i18n188/185 missing baseline translations remain.', 'Standalone tracing warning remains.',
                    'Global service versions only; workspace overrides and GWC disabled-version contract remain unqualified.',
                    'No full Release suite/phase acceptance, package, install, deploy, version/tag or commit.'],
    'resumes': ['Initial debug missing constructor fields/negotiation args fixed.',
                'Clippy function-size/format-push failures fixed via helpers/fmt::Write.',
                'Wrong GeoServer XML Version object fixture preserved as diagnostic; corrected101 capture plus XML16 used as oracle.',
                'Extensionless XML media selection and HTTP200 dashboard health defects fixed; intermediate binaries/builds invalidated.',
                'Final Debug socket10013/local JWT provider3 failures passed individually with sandbox restriction lifted; bins16 passed then blocked readiness probe interrupted and only that probe1 passed outside restriction. No source workaround or full repeated suite.']}
write(RAW / 'gates-final.json', gates)
write(OUT / 'gates-final.json', gates)
limits = [
    'Global WMS/WFS/WCS configured versions only. Workspace ServiceInfo/global fallback is a separate source-level gap; WMTS/GWC disabled list is not qualified and nonempty Native input is rejected.',
    '117 comparisons cover72 KVP,16 XML and29 REST status/disabled-list readbacks, not full document/messages/RGB.168 retained baseline decisions compare status/MIME/XML root/version/code/locator only.',
    'Observed WFS/WCS XML requests with omitted VERSION may select a disabled version in stock3.x; Native matches these measured cases. This is not an access-control feature; enabled/auth/layer grants remain required.',
    'Unmeasured default/legacy/XML/query precedence, empty ACCEPTVERSIONS with all versions disabled and arbitrary exception matrices remain pending A-OWS-EXCEPTION-PROFILES.',
    'Actual browser18 uses isolated Native and actual stock GeoServer3.x; response injection3 separately tests Admin proxy failures. No rendering or whole-product parity claim.',
    'Prior2.27.1 results are historical only. Current WAR artifact revisionfbf8bbc9 is preserved and qualified only by scoped core equivalence to active43aad8a; extensions/community are not promoted.',
    'Current Debug/components, Clippy, Release build and12 related Release tests plus Admin377/lint/build are bound; successful unchanged gates reused only with input/output hashes. Full Release/official acceptance not run.',
    'Whole-workspace rustfmt retains unchanged catalog_visibility.rs failure; changed7files pass. Strict i18n188/185 and standalone tracing warning remain.',
    'Operating data, original source/WAR,242 samples, drafts/recovery keys and471 historical canonical files remain intact. No package/install/deploy/version/tag/commit.']
result = '''# 전역 서비스 비활성 버전 구현·검증 결과

2026-10-31 · A-OWS-CONFIGURED-VERSIONS · **전역 범위 개발 검증 완료**

WMS·WFS·WCS의 원본 enabled/disabledVersions 설정 가져오기, REST JSON/XML 읽기·부분 저장·빈 목록 초기화, 저장 후 재시작 복구를 구현했습니다. 잘못된 입력은 기존 상태를 보존하며 거부합니다. 확장자 없는 XML 설정 PUT의 미디어 처리와 Admin의 HTTP200 오류 정상 표시 결함도 수정했습니다. 서비스 화면과 대시보드에는 실제 협상 버전을 표시합니다.

기준: GeoServer3.1.0-SNAPSHOT/43aad8a81dec0d5376ad58f7929b3cac60a7dbbb. WAR의 fbf8bbc9 리비전은 변경하지 않았으며 코어 소스/JAR297/호스트의 동등성에 한정합니다. 현재 main6dea4c2 위 기존 변경을 포함한 미커밋 후보입니다.

- Native SHA256: `2e7b02614e0a70dbe7ceacea750848eca2a7c4b2fd43b16da7e6df7c68d1d999`
- Admin build: `l7UzGMvvnU9FlmMIjM9IE`; Node24.22.2.
- 새117/117일치(KVP72/XML16/REST 상태·목록29), 기존168/168유지.
- 모드126/수명주기6, HTTP63/주입 브라우저3, 실제 Native·GeoServer 두 연결 브라우저18/오류0, 원본 설정 가져오기5.
- 조회 전용 거부·인증 우선·잘못된 설정 무변경·부분 갱신·재시작·빈 목록 해제 확인.
- Debug 전체 실행 후 최종 변경 구성 요소 재검증, Clippy, 최종 Release 빌드, 관련 Release12, Admin377 고유 테스트/lint/production build 통과. 재사용 범위와 로그는 gates-final.json 참조.

초기 잘못된 Version XML 객체 모양의101건은 진단 보존용이며 합격 판정에서 제외했습니다. reference-configured-valid101 + reference-xml16을 기준으로 삼았습니다. 저장 빈 응답의 MIME와 전체 설정 payload는 동등성 판정에 포함하지 않았습니다. 지도 RGB·문서 원문 동등성 시험도 아닙니다.

다음은 **A-OWS-WORKSPACE-SERVICES**: 원본의 워크스페이스별 서비스·버전 정책과 전역 대체를 실제 측정하고 구현합니다. 이후 A-OWS-EXCEPTION-PROFILES가 남습니다. WFS/WCS XML VERSION 생략 동작은 버전 비활성 목록을 따르지 않는 관측 사례가 있으므로 접근 통제에는 enabled·인증·레이어 권한을 사용합니다. WMTS/GWC 버전 정책은 미검증입니다.

전체 rustfmt 기존 catalog_visibility.rs 실패, strict i18n188/185와 standalone 추적 경고는 남습니다. 변경7파일 fmt만 통과했습니다. OWS-001·A단계·A~F·전체 제품 완료가 아닙니다. 기존 변경·운영 데이터·샘플242·과거 정본471개를 보존했고 패키지·설치·운영 배포·버전/태그 변경·커푸는 수행하지 않았습니다.

설정·마이그레이션 안내: resources/guides/ows-configured-versions-20261031/README.ko.md.
'''
(OUT / 'RESULT.ko.md').write_text(result, encoding='utf-8')
provenance = {k: gates[k] for k in ['status', 'baselineCommit', 'worktreeDirty', 'nativeSha256', 'adminBuildId']}
provenance.update(gates['runtime'], wholeProductComplete=False, next=workspace_id,
                  packageInstallDeployCommit=False)
write(OUT / 'result.json', {**provenance, 'limits': limits})

old_base = read(OLD / 'a-ows-exception-contract-receipt.json')
inputs = {p: sha(local(p)) for p in old_base['inputs']}
for p in read(RAW / 'checkpoint.json')['inputs']:
    inputs[p] = sha(local(p))
outputs = old_base['outputs'].copy()
assert all(local(p).is_file() and sha(local(p)) == h for p, h in outputs.items())
for p in admin.rglob('*'):
    if p.is_file(): outputs[p.relative_to(ROOT).as_posix()] = sha(p)
for p in native.parent.iterdir():
    if p.is_file(): outputs[p.relative_to(ROOT).as_posix()] = sha(p)
for p in OUT.iterdir():
    if p.is_file() and not p.name.endswith('-receipt.json') and not p.name.startswith('assess-'):
        outputs[p.relative_to(ROOT).as_posix()] = sha(p)
guide = ROOT / 'resources/guides/ows-configured-versions-20261031/README.ko.md'
outputs[guide.relative_to(ROOT).as_posix()] = sha(guide)
reference = old_base['reference'].copy()
reference.update(binding=(OUT / 'core-equivalence.json').relative_to(ROOT).as_posix(),
                 bindingSha256=sha(OUT / 'core-equivalence.json'))
gate_names = {g['name'] for g in old_base['gates'] if g['exit'] == 0}
gate_names.update(configured['requiredGates'])
receipt_gates = [{'name': n, 'exit': 0, 'evidence': 'gates-final.json; final pair runtime results and scoped input-valid compile/test reuse'} for n in sorted(gate_names)]
receipt_gates.append({'name': 'native-format-workspace', 'exit': 1, 'reason': 'Unchanged catalog_visibility.rs baseline'})
changed = [p for p, h in old_base['inputs'].items() if inputs[p] != h]
write(OUT / 'candidate-binding.json', {'sourceInputs': inputs,
    'sourceChangedSincePrior': changed, 'newSourceFiles': sorted(set(inputs) - set(old_base['inputs'])),
    'oldOutputsHashVerified': len(old_base['outputs']), 'currentStandaloneFiles': sum(p.is_file() for p in admin.rglob('*')),
    'native': native.relative_to(ROOT).as_posix(), 'nativeSha256': native_hash,
    'note': 'Compiled Admin inputs changed: old compilation was NOT reused. New production build/test/lint cover them; old outputs preserved as history.'})
# Candidate binding itself is an output after its final bytes have been written.
outputs[(OUT / 'candidate-binding.json').relative_to(ROOT).as_posix()] = sha(OUT / 'candidate-binding.json')
for finding in scope['findings']:
    if finding['id'] != configured['id'] and not finding.get('receipt'):
        continue
    old_path = local(finding['receipt']) if finding.get('receipt') else None
    name = old_path.name if old_path else 'a-ows-configured-versions-receipt.json'
    record = dict(schemaVersion=1, findingId=finding['id'], baseline=provenance['baselineCommit'],
        reference=reference, inputs=inputs, outputs=outputs, gates=receipt_gates,
        nativeSha256=native_hash, adminBuildId=provenance['adminBuildId'], runtime='24.22.2',
        runtimeSha256=sha(node), provenance=provenance, scope=limits,
        reusedFrom={'path': old_path.relative_to(ROOT).as_posix(), 'sha256': sha(old_path),
                    'changedInputs': changed} if old_path else {'new': True})
    write(OUT / name, record)
    finding['receipt'] = (OUT / name).relative_to(ROOT).as_posix()
for review in scope['assessments']:
    old_review = local(review['path'])
    record = read(old_review)
    if review['id'] == 'ASSESS-OWS-001':
        if configured['id'] not in review['findingIds']: review['findingIds'].append(configured['id'])
        review['remainingFindings'] = [workspace_id, 'A-OWS-EXCEPTION-PROFILES']
    record.update(reference=reference, historicalReview={'path': old_review.relative_to(ROOT).as_posix(), 'sha256': sha(old_review)},
        findingIds=review['findingIds'], remainingFindings=review['remainingFindings'],
        verification=provenance, limitations=limits)
    record.pop('contracts', None)  # Historical detailed review remains hash-linked, not silently rewritten.
    record['currentContractReview'] = 'Global configured versions measured117; prior common contracts168 retained. Workspace and remaining exception profiles unresolved. No feature/phase acceptance.'
    path = OUT / old_review.name
    write(path, record)
    review.update(path=path.relative_to(ROOT).as_posix(), sha256=sha(path))
scope['reference']['provenance'] = reference['binding']
write(scope_file, scope)
checkpoint = read(RAW / 'checkpoint.json')
checkpoint.update(status='SCOPED_GLOBAL_CONFIGURED_VERSIONS_DEV_VERIFIED', gates=gates,
                  activeExecSession=None, remaining=[workspace_id, 'A-OWS-EXCEPTION-PROFILES', 'Full A-F contracts and external acceptance'],
                  canonical=OUT.relative_to(ROOT).as_posix())
write(RAW / 'checkpoint.json', checkpoint)
write(OUT / 'checkpoint.json', checkpoint)
print(json.dumps({'receipts': len(list(OUT.glob('*-receipt.json'))), 'inputs': len(inputs), 'outputs': len(outputs), 'serverDebug': server_debug}))
