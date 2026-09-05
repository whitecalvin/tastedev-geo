$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'revision4-remote-host-bundle.ps1')

$temporaryBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)
$fixture = Join-Path $temporaryBase ("tastegeo-revision4-bundle-{0}-{1}" -f $PID, [Guid]::NewGuid().ToString('N'))
if (-not $fixture.StartsWith($temporaryBase + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'revision 4 bundle fixture boundary is invalid'
}
[IO.Directory]::CreateDirectory($fixture) | Out-Null

try {
    $sourceDirectory = Join-Path $fixture 'source'
    [IO.Directory]::CreateDirectory($sourceDirectory) | Out-Null
    $binary = Join-Path $sourceDirectory 'server.exe'
    [IO.File]::WriteAllBytes($binary, [byte[]](1, 2, 3, 4, 5))

    $artifactNames = [ordered]@{
        wms = 'wms-only.json'
        wcs = 'wcs-only.json'
        mixed = 'mixed.json'
        paired_summary = 'paired-summary.json'
        paired_checkpoint = 'paired-checkpoint.json'
    }
    $artifactDigests = [ordered]@{}
    foreach ($entry in $artifactNames.GetEnumerator()) {
        $path = Join-Path $sourceDirectory $entry.Value
        [IO.File]::WriteAllText($path, ('{"fixture":"' + $entry.Key + '"}'))
        $artifactDigests[$entry.Key] = Get-EnduranceFileDigest $path
    }

    $sourceCommit = 'a' * 40
    $manifest = [ordered]@{
        schema_version = 1
        workload_revision = 4
        source_commit = $sourceCommit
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
        artifacts = $artifactDigests
    }
    $manifestPath = Join-Path $sourceDirectory 'manifest.json'
    $manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $manifestPath -Encoding UTF8

    $bundle1 = Join-Path $fixture 'bundle-pass'
    New-Revision4RemoteHostBundle -OutputDirectory $bundle1 -QualificationManifest $manifestPath `
        -CandidateBinary $binary -CurrentSourceCommit $sourceCommit | Out-Null
    Test-Revision4RemoteHostBundle -BundleDirectory $bundle1 -CurrentSourceCommit $sourceCommit | Out-Null

    [IO.File]::AppendAllText((Join-Path $bundle1 'qualification/wms-only.json'), 'changed')
    $mutationRejected = $false
    try { Test-Revision4RemoteHostBundle -BundleDirectory $bundle1 -CurrentSourceCommit $sourceCommit | Out-Null } catch { $mutationRejected = $true }
    if (-not $mutationRejected) { throw 'revision 4 bundle mutation was not rejected' }

    $bundle2 = Join-Path $fixture 'bundle-unexpected'
    New-Revision4RemoteHostBundle -OutputDirectory $bundle2 -QualificationManifest $manifestPath `
        -CandidateBinary $binary -CurrentSourceCommit $sourceCommit | Out-Null
    [IO.File]::WriteAllText((Join-Path $bundle2 'unexpected.txt'), 'unexpected')
    $unexpectedRejected = $false
    try { Test-Revision4RemoteHostBundle -BundleDirectory $bundle2 -CurrentSourceCommit $sourceCommit | Out-Null } catch { $unexpectedRejected = $true }
    if (-not $unexpectedRejected) { throw 'revision 4 unexpected bundle file was not rejected' }

    $bundleDirectoryMutation = Join-Path $fixture 'bundle-directory'
    New-Revision4RemoteHostBundle -OutputDirectory $bundleDirectoryMutation -QualificationManifest $manifestPath `
        -CandidateBinary $binary -CurrentSourceCommit $sourceCommit | Out-Null
    [IO.Directory]::CreateDirectory((Join-Path $bundleDirectoryMutation 'empty')) | Out-Null
    $unexpectedDirectoryRejected = $false
    try { Test-Revision4RemoteHostBundle -BundleDirectory $bundleDirectoryMutation -CurrentSourceCommit $sourceCommit | Out-Null } catch { $unexpectedDirectoryRejected = $true }
    if (-not $unexpectedDirectoryRejected) { throw 'revision 4 unexpected bundle directory was not rejected' }

    $bundle3 = Join-Path $fixture 'bundle-identity'
    New-Revision4RemoteHostBundle -OutputDirectory $bundle3 -QualificationManifest $manifestPath `
        -CandidateBinary $binary -CurrentSourceCommit $sourceCommit | Out-Null
    $wrongSourceRejected = $false
    try { Test-Revision4RemoteHostBundle -BundleDirectory $bundle3 -CurrentSourceCommit ('c' * 40) | Out-Null } catch { $wrongSourceRejected = $true }
    if (-not $wrongSourceRejected) { throw 'revision 4 wrong source identity was not rejected' }

    $existingOutputRejected = $false
    try {
        New-Revision4RemoteHostBundle -OutputDirectory $bundle3 -QualificationManifest $manifestPath `
            -CandidateBinary $binary -CurrentSourceCommit $sourceCommit | Out-Null
    } catch { $existingOutputRejected = $true }
    if (-not $existingOutputRejected) { throw 'revision 4 existing output directory was not rejected' }
} finally {
    if ((Test-Path -LiteralPath $fixture) -and
        $fixture.StartsWith($temporaryBase + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        Remove-Item -LiteralPath $fixture -Recurse -Force
    }
}

Write-Output 'REVISION4_REMOTE_BUNDLE_SELF_TEST=PASS'
