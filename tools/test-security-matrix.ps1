param(
    [string]$HostedFuzzEvidenceDirectory,
    [string]$HostedFuzzAttestationDirectory,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^sha256:[0-9a-f]{64}$')]
    [string]$ExpectedCandidateImageDigest,
    [string]$ProductionDistributedReportPath,
    [string]$NativeFfiAuditReportPath,
    [switch]$RequireReleaseEvidence
)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $rust 'docs/security-attack-matrix.json'
$requiredRepositoryTools = @(
    'test-wfs10-cite-compose-preflight-policy.ps1',
    'test-wfs10-cite-isolated-start-policy.ps1',
    'test-wfs10-cite-isolated-live-readiness-policy.ps1',
    'test-wfs10-cite-failed-volume-cleanup-policy.ps1',
    'test-wfs10-cite-compose-preflight.ps1',
    'start-wfs10-cite-isolated.ps1',
    'test-wfs10-cite-isolated-live-readiness.ps1',
    'remove-wfs10-cite-failed-volumes.ps1',
    'test-ogc-cite-oci-candidate-set.ps1',
    'run-ogc-cite-oci-candidate-set.ps1'
)
foreach ($tool in $requiredRepositoryTools) {
    if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot $tool) -PathType Leaf)) {
        throw "security matrix repository tool is missing: $tool"
    }
}
$requiredCategories = @(
    'authentication-authorization', 'credential-protection', 'csrf-cors',
    'rate-resource-exhaustion', 'xxe-xml', 'path-traversal', 'ssrf', 'sql-injection',
    'decoder-bomb', 'parser-fuzz', 'supply-chain', 'hosted-coverage-fuzz',
    'distributed-runtime-controls', 'unsafe-ffi-audit'
)

if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw 'security matrix manifest is missing'
}
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
if ($manifest.schema_version -ne 1 -or $manifest.release_evidence -ne $false) {
    throw 'security matrix metadata is invalid'
}
$cases = @($manifest.cases)
if ($cases.Count -eq 0) {
    throw 'security matrix is empty'
}
$ids = @{}
foreach ($case in $cases) {
    if ([string]::IsNullOrWhiteSpace($case.id) -or $case.id -notmatch '^[A-Z]+-[0-9]{3}$') {
        throw 'security matrix case id is invalid'
    }
    if ($ids.ContainsKey($case.id)) {
        throw "duplicate security matrix case: $($case.id)"
    }
    $ids[$case.id] = $true
    if ($case.status -notin @('automated', 'hosted-pending', 'external-pending')) {
        throw "invalid security matrix status: $($case.id)"
    }
}
foreach ($category in $requiredCategories) {
    if (-not ($cases.category -contains $category)) {
        throw "missing security matrix category: $category"
    }
}

$externalVerifierSelfTest = (& (Join-Path $PSScriptRoot 'test-security-external-evidence.ps1') `
        -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $externalVerifierSelfTest -notmatch 'SECURITY_EXTERNAL_EVIDENCE_SELF_TEST=PASS') {
    throw 'security external evidence verifier self-test failed'
}
Write-Output 'SECURITY_EXTERNAL_EVIDENCE_SELF_TEST=PASS'

Push-Location $rust
try {
    $passed = 0
    foreach ($case in @($cases | Where-Object status -eq 'automated')) {
        if ($case.runner -eq 'cargo-test') {
            if ([string]::IsNullOrWhiteSpace($case.crate) -or [string]::IsNullOrWhiteSpace($case.test)) {
                throw "incomplete cargo test case: $($case.id)"
            }
            $output = (& cargo test -q -p $case.crate --all-features $case.test -- --exact 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or $output -notmatch 'test result: ok\. 1 passed; 0 failed;') {
                throw "security case failed or executed no exact test: $($case.id)"
            }
        } elseif ($case.runner -eq 'cargo-deny') {
            $null = (& cargo deny check 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0) {
                throw "security supply-chain case failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'unsafe-ffi-inventory') {
            $output = (& (Join-Path $PSScriptRoot 'test-unsafe-ffi-inventory.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or $output -notmatch 'UNSAFE_FFI_INVENTORY_GATE=PASS') {
                throw "security unsafe/FFI inventory case failed: $($case.id)"
            }
            $selfTestOutput = (& (Join-Path $PSScriptRoot 'test-unsafe-ffi-inventory.ps1') `
                    -SelfTest 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $selfTestOutput -notmatch 'UNSAFE_FFI_CUSTOM_BUILD_SOURCE_SELF_TEST=PASS' -or
                $selfTestOutput -notmatch 'UNSAFE_FFI_NATIVE_SOURCE_SELF_TEST=PASS' -or
                $selfTestOutput -notmatch 'UNSAFE_FFI_BUILD_HELPER_SOURCE_SELF_TEST=PASS') {
                throw "security unsafe/FFI inventory self-test failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'hosted-fuzz-evidence-self-test') {
            $output = (& (Join-Path $PSScriptRoot 'test-hosted-fuzz-evidence.ps1') -SelfTest 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or $output -notmatch 'HOSTED_FUZZ_EVIDENCE_SELF_TEST=PASS') {
                throw "security hosted fuzz evidence verifier failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'network-build-evidence-self-test') {
            $output = (& (Join-Path $PSScriptRoot 'test-hosted-network-build-evidence.ps1') -SelfTest 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'HOSTED_NETWORK_BUILD_EVIDENCE_SELF_TEST=PASS') {
                throw "security network-isolated build evidence verifier failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'container-source-policy') {
            $output = (& (Join-Path $PSScriptRoot 'test-container-source-policy.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or $output -notmatch 'CONTAINER_SOURCE_POLICY_GATE=PASS') {
                throw "security container source policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'binary-provenance-policy') {
            $output = (& (Join-Path $PSScriptRoot 'test-binary-provenance-policy.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or $output -notmatch 'BINARY_PROVENANCE_POLICY_GATE=PASS') {
                throw "security binary provenance policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'runtime-artifact-evidence-self-test') {
            $output = (& (Join-Path $PSScriptRoot 'test-hosted-runtime-artifact.ps1') -SelfTest 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'HOSTED_RUNTIME_ARTIFACT_SELF_TEST=PASS') {
                throw "security runtime artifact evidence verifier failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'hosted-build-trace-policy-self-test') {
            $output = (& (Join-Path $PSScriptRoot 'test-hosted-build-trace-policy.ps1') `
                    -SelfTest 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'HOSTED_BUILD_TRACE_POLICY_SELF_TEST=PASS') {
                throw "security hosted build trace policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'hosted-build-component-evidence-self-test') {
            $output = (& (Join-Path $PSScriptRoot 'test-hosted-build-component-evidence.ps1') `
                    2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'HOSTED_BUILD_COMPONENT_EVIDENCE_POLICY_GATE=PASS') {
                throw "security hosted-build component evidence policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ci-cost-policy-self-test') {
            $output = (& (Join-Path $PSScriptRoot 'test-ci-cost-policy.ps1') `
                    -SelfTest 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'CI_COST_POLICY_SELF_TEST=PASS' -or
                $output -notmatch 'CI_COST_POLICY_GATE=PASS') {
                throw "security CI cost/release isolation policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'hosted-distributed-evidence-self-test') {
            $output = (& (Join-Path $PSScriptRoot 'test-hosted-distributed-evidence.ps1') `
                    2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'HOSTED_DISTRIBUTED_EVIDENCE_SELF_TEST=PASS' -or
                $output -notmatch 'HOSTED_DISTRIBUTED_POLICY_GATE=PASS') {
                throw "security hosted distributed evidence policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'component-signature-result-self-test') {
            $output = (& (Join-Path $PSScriptRoot 'verify-sigstore-component.ps1') `
                    -SelfTest 2>&1 | Out-String)
            if ($output -notmatch 'COMPONENT_SIGNATURE_RESULT_SELF_TEST=PASS') {
                throw "security component signature-result binding failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'production-release-input-preparer-policy') {
            $output = (& (Join-Path $PSScriptRoot 'test-production-release-input-preparer.ps1') `
                    2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'PRODUCTION_RELEASE_INPUT_PREPARER_POLICY_GATE=PASS') {
                throw "security production release input handoff policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'differential-environment-identity-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-differential-environment-identity-policy.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'DIFFERENTIAL_ENVIRONMENT_IDENTITY_POLICY_GATE=PASS') {
                throw "security differential environment identity policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'differential-candidate-host-format-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-differential-candidate-host-format-policy.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'DIFFERENTIAL_CANDIDATE_HOST_FORMAT_POLICY_GATE=PASS') {
                throw "security differential candidate host-format policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-suite-cardinality-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-suite-cardinality-policy.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_SUITE_CARDINALITY_POLICY_GATE=PASS') {
                throw "security OGC CITE suite-cardinality policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-toolchain-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-toolchain-policy.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_TOOLCHAIN_POLICY_GATE=PASS') {
                throw "security OGC CITE toolchain policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-console-execution-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-console-execution-policy.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_CONSOLE_EXECUTION_POLICY=PASS') {
                throw "security OGC CITE console execution policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-candidate-set-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-candidate-set.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_CANDIDATE_SET_POLICY_GATE=PASS') {
                throw "security OGC CITE candidate-set policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-oci-candidate-set-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-oci-candidate-set.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_OCI_CANDIDATE_SET_POLICY_GATE=PASS') {
                throw "security OGC CITE OCI candidate-set policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-runner-signing-request-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-runner-signing-request.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_RUNNER_SIGNING_REQUEST_POLICY_GATE=PASS') {
                throw "security OGC CITE signing-request policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-runner-signature-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-runner-signature-policy.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_RUNNER_SIGNATURE_POLICY_GATE=PASS') {
                throw "security OGC CITE runner signature policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-signed-evidence-finalizer-policy') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-signed-evidence-finalizer.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_SIGNED_EVIDENCE_FINALIZER_POLICY_GATE=PASS') {
                throw "security OGC CITE signed-evidence finalizer policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'ogc-cite-runner-policy-preparer') {
            $output = (& (Join-Path $PSScriptRoot `
                        'test-ogc-cite-runner-verification-policy-preparer.ps1') 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'OGC_CITE_RUNNER_POLICY_PREPARER_GATE=PASS') {
                throw "security OGC CITE runner policy preparer failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'wfs10-cite-compose-preflight-policy') {
            $policy = Join-Path $PSScriptRoot 'test-wfs10-cite-compose-preflight-policy.ps1'
            $output = (& pwsh -NoProfile -File $policy 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'WFS10_CITE_COMPOSE_READ_ONLY_POLICY=PASS' -or
                $output -notmatch 'WFS10_CITE_COMPOSE_PREFLIGHT_POLICY_GATE=PASS') {
                throw "security WFS 1.0 CITE Compose preflight policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'wfs10-cite-isolated-start-policy') {
            $policy = Join-Path $PSScriptRoot 'test-wfs10-cite-isolated-start-policy.ps1'
            $output = (& pwsh -NoProfile -File $policy 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'WFS10_CITE_ISOLATED_START_STATIC_POLICY=PASS' -or
                $output -notmatch 'WFS10_CITE_ISOLATED_START_POLICY_GATE=PASS') {
                throw "security WFS 1.0 CITE isolated start policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'wfs10-cite-isolated-live-readiness-policy') {
            $policy = Join-Path $PSScriptRoot `
                'test-wfs10-cite-isolated-live-readiness-policy.ps1'
            $output = (& pwsh -NoProfile -File $policy 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'WFS10_CITE_ISOLATED_LIVE_READ_ONLY_POLICY=PASS' -or
                $output -notmatch 'WFS10_CITE_ISOLATED_LIVE_READINESS_POLICY_GATE=PASS') {
                throw "security WFS 1.0 CITE isolated live readiness policy failed: $($case.id)"
            }
        } elseif ($case.runner -eq 'wfs10-cite-failed-volume-cleanup-policy') {
            $policy = Join-Path $PSScriptRoot `
                'test-wfs10-cite-failed-volume-cleanup-policy.ps1'
            $output = (& pwsh -NoProfile -File $policy 2>&1 | Out-String)
            if ($LASTEXITCODE -ne 0 -or
                $output -notmatch 'WFS10_CITE_FAILED_VOLUME_CLEANUP_STATIC_POLICY=PASS' -or
                $output -notmatch 'WFS10_CITE_FAILED_VOLUME_CLEANUP_POLICY_GATE=PASS') {
                throw "security WFS 1.0 CITE failed-volume cleanup policy failed: $($case.id)"
            }
        } else {
            throw "unsupported security matrix runner: $($case.id)"
        }
        $passed++
        Write-Output "SECURITY_CASE $($case.id) PASS"
    }
} finally {
    Pop-Location
}

$resolvedExternal = @{}
if (-not [string]::IsNullOrWhiteSpace($HostedFuzzEvidenceDirectory) -or
    -not [string]::IsNullOrWhiteSpace($HostedFuzzAttestationDirectory) -or
    -not [string]::IsNullOrWhiteSpace($ExpectedSourceCommit)) {
    if ([string]::IsNullOrWhiteSpace($HostedFuzzEvidenceDirectory) -or
        [string]::IsNullOrWhiteSpace($HostedFuzzAttestationDirectory) -or
        [string]::IsNullOrWhiteSpace($ExpectedSourceCommit)) {
        throw 'hosted fuzz release evidence inputs must be provided together'
    }
    $fuzzOutput = (& (Join-Path $PSScriptRoot 'test-hosted-fuzz-evidence.ps1') `
            -EvidenceDirectory $HostedFuzzEvidenceDirectory `
            -AttestationDirectory $HostedFuzzAttestationDirectory `
            -ExpectedSourceCommit $ExpectedSourceCommit 2>&1 | Out-String)
    if ($fuzzOutput -notmatch 'HOSTED_FUZZ_EVIDENCE_GATE=PASS' -or
        $fuzzOutput -notmatch 'HOSTED_FUZZ_ATTESTATION_GATE=PASS') {
        throw 'hosted fuzz release evidence failed'
    }
    $resolvedExternal['FUZZ-002'] = $true
    Write-Output 'SECURITY_CASE FUZZ-002 PASS'
}

$externalReportInputs = @(
    $ExpectedCandidateImageDigest, $ProductionDistributedReportPath, $NativeFfiAuditReportPath
)
if (@($externalReportInputs | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }).Count -gt 0) {
    if ([string]::IsNullOrWhiteSpace($ExpectedSourceCommit) -or
        @($externalReportInputs | Where-Object { [string]::IsNullOrWhiteSpace($_) }).Count -gt 0) {
        throw 'distributed and native FFI release evidence inputs must be provided together'
    }
    $externalOutput = (& (Join-Path $PSScriptRoot 'test-security-external-evidence.ps1') `
            -ExpectedSourceCommit $ExpectedSourceCommit `
            -ExpectedCandidateImageDigest $ExpectedCandidateImageDigest `
            -ProductionDistributedReportPath $ProductionDistributedReportPath `
            -NativeFfiAuditReportPath $NativeFfiAuditReportPath 2>&1 | Out-String)
    if ($LASTEXITCODE -ne 0 -or
        $externalOutput -notmatch 'SECURITY_EXTERNAL_DISTRIBUTED_GATE=PASS' -or
        $externalOutput -notmatch 'SECURITY_EXTERNAL_NATIVE_FFI_GATE=PASS') {
        throw 'distributed or native FFI release evidence failed'
    }
    $resolvedExternal['DIST-001'] = $true
    $resolvedExternal['FFI-001'] = $true
    Write-Output 'SECURITY_CASE DIST-001 PASS'
    Write-Output 'SECURITY_CASE FFI-001 PASS'
}

$pending = @($cases | Where-Object {
        $_.status -ne 'automated' -and -not $resolvedExternal.ContainsKey($_.id)
    })
Write-Output "SECURITY_AUTOMATED_PASS=$passed"
Write-Output "SECURITY_EXTERNAL_PASS=$($resolvedExternal.Count)"
Write-Output "SECURITY_PENDING=$($pending.Count)"
if ($pending.Count -gt 0) {
    Write-Output 'SECURITY_MATRIX_GATE=HOLD'
    if ($RequireReleaseEvidence) {
        exit 1
    }
} else {
    Write-Output 'SECURITY_MATRIX_GATE=PASS'
}
