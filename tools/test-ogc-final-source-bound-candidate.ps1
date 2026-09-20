$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$script = Join-Path $PSScriptRoot 'build-ogc-final-source-bound-candidate.ps1'
$tokens = $null
$errors = $null
[void][Management.Automation.Language.Parser]::ParseFile(
    $script, [ref]$tokens, [ref]$errors
)
if ($errors.Count -ne 0) { throw 'final source-bound candidate builder does not parse' }

$text = Get-Content -LiteralPath $script -Raw -Encoding UTF8
foreach ($required in @(
        "'.runtime\ogc-final-seven-candidate-' + `$ExpectedSourceCommit",
        'candidate_root_relative = $candidateRootRelative',
        "throw 'final source-bound candidate output is not zero-state'",
        "throw 'packaging-resume qualification revision changes build inputs'",
        "throw 'packaging-resume output is not zero-state'",
        "throw 'binding-repair input does not match the known qualification-only defect'",
        "'source-bound-candidate-binding.rejected.json'",
        "[string]`$item.LinkType -ceq 'HardLink'",
        "'optimized candidate build output' `$true",
        'status --porcelain=v1 --untracked-files=all',
        '"$ExpectedSourceCommit`^{tree}"',
        "'CARGO_BUILD_JOBS', '1', 'Process'",
        "'CARGO_TARGET_DIR', `$target, 'Process'",
        'cargo build --locked --offline --release -p tastegeo-server --bin tastegeo-server',
        "profile = 'exact-v0.1.3-ogc-source-bound'",
        'source_commit = $ExpectedSourceCommit',
        'redacted_environment_variable_names',
        'build_count = 1',
        'source_unchanged_after_build = $true',
        'official_suite_invocations = 0',
        "Write-NewUtf8 `$marker",
        "throw 'source changed during optimized candidate build'"
    )) {
    if (-not $text.Contains($required, [StringComparison]::Ordinal)) {
        throw "final source-bound candidate contract is missing: $required"
    }
}
if ($text -match '(?i)run-ogc-cite|TEAM Engine') {
    throw 'final source-bound candidate builder must not invoke an official suite'
}

$selfTest = (& pwsh -NoProfile -File $script -ExpectedSourceCommit ('a' * 40) `
        -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or $selfTest -notmatch '"build_count":\s+1' -or
    $selfTest -notmatch '"official_suite_invocations":\s+0' -or
    $selfTest -notmatch 'ogc-final-seven-candidate-a{40}') {
    throw 'final source-bound candidate builder self-test failed'
}

Write-Output 'OGC_FINAL_SOURCE_BOUND_CANDIDATE_CONTRACT=PASS'
