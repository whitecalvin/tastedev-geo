$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'endurance-qualification-binding.ps1')

$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)
$fixture = Join-Path $temporaryBase ("tastegeo-endurance-binding-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
$separator = [IO.Path]::DirectorySeparatorChar
if (-not $fixture.StartsWith($temporaryBase + $separator, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'endurance binding fixture boundary is invalid'
}
[IO.Directory]::CreateDirectory($fixture) | Out-Null

try {
    $binary = Join-Path $fixture 'server.exe'
    [IO.File]::WriteAllBytes($binary, [byte[]](1, 2, 3, 4))
    $files = [ordered]@{
        wms = 'wms-only.json'
        wcs = 'wcs-only.json'
        mixed = 'mixed.json'
        paired_summary = 'paired-summary.json'
        paired_checkpoint = 'paired-checkpoint.json'
    }
    $digests = [ordered]@{}
    foreach ($entry in $files.GetEnumerator()) {
        [IO.File]::WriteAllText((Join-Path $fixture $entry.Value), '{"completed":true}')
        $digests[$entry.Key] = Get-EnduranceFileDigest (Join-Path $fixture $entry.Value)
    }
    $source = 'a' * 40
    $manifest = [ordered]@{
        schema_version = 1
        workload_revision = 4
        source_commit = $source
        candidate_binary_sha256 = Get-EnduranceFileDigest $binary
        imagen_cache_patch = [ordered]@{
            deployed_artifact_sha256 = 'sha256:' + ('b' * 64)
            reproducible_build_digest_equal = $true
            original_collision_reproduced = $true
            collision_regression_passed = $true
            abi_gate_passed = $true
            archive_gate_passed = $true
            qualified_tile_threads = 7
        }
        qualification = [ordered]@{
            wms_request_count = 10000
            wcs_request_count = 10000
            mixed_request_count = 4000
            paired_duration_seconds = 300
            paired_request_pairs = 700
            reference_error_count = 0
            candidate_error_count = 0
        }
        artifacts = $digests
    }
    $manifestPath = Join-Path $fixture 'manifest.json'
    $manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $manifestPath -Encoding UTF8
    $binding = Get-EnduranceQualificationBinding -ManifestPath $manifestPath `
        -CandidateBinary $binary -CurrentSourceCommit $source
    Assert-EnduranceQualificationBindingPreserved $binding

    $mutations = @(
        { [IO.File]::AppendAllText($binary, 'changed') },
        { [IO.File]::AppendAllText((Join-Path $fixture 'wms-only.json'), 'changed') },
        { [IO.File]::AppendAllText($manifestPath, ' ') }
    )
    foreach ($mutation in $mutations) {
        $binaryBytes = [IO.File]::ReadAllBytes($binary)
        $artifactBytes = [IO.File]::ReadAllBytes((Join-Path $fixture 'wms-only.json'))
        $manifestBytes = [IO.File]::ReadAllBytes($manifestPath)
        & $mutation
        $failedClosed = $false
        try { Assert-EnduranceQualificationBindingPreserved $binding } catch { $failedClosed = $true }
        if (-not $failedClosed) { throw 'endurance qualification mutation was not rejected' }
        [IO.File]::WriteAllBytes($binary, $binaryBytes)
        [IO.File]::WriteAllBytes((Join-Path $fixture 'wms-only.json'), $artifactBytes)
        [IO.File]::WriteAllBytes($manifestPath, $manifestBytes)
    }
} finally {
    if (Test-Path -LiteralPath $fixture) {
        Remove-Item -LiteralPath $fixture -Recurse -Force
    }
}

Write-Output 'ENDURANCE_QUALIFICATION_BINDING_GATE=PASS'
