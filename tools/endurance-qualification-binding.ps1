function Get-EnduranceFileDigest {
    param([Parameter(Mandatory)][string]$Path)

    return 'sha256:' + (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-EnduranceQualificationBinding {
    param(
        [Parameter(Mandatory)][string]$ManifestPath,
        [Parameter(Mandatory)][string]$CandidateBinary,
        [Parameter(Mandatory)][string]$CurrentSourceCommit
    )

    $resolvedManifest = (Resolve-Path -LiteralPath $ManifestPath -ErrorAction Stop).Path
    $resolvedBinary = (Resolve-Path -LiteralPath $CandidateBinary -ErrorAction Stop).Path
    $directory = Split-Path -Parent $resolvedManifest
    $manifest = Get-Content -LiteralPath $resolvedManifest -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($manifest.schema_version -ne 1 -or $manifest.workload_revision -ne 4 -or
        [string]$manifest.source_commit -notmatch '^[0-9a-f]{40}$' -or
        [string]$manifest.source_commit -ne $CurrentSourceCommit -or
        [string]$manifest.candidate_binary_sha256 -notmatch '^sha256:[0-9a-f]{64}$' -or
        [string]$manifest.imagen_cache_patch.deployed_artifact_sha256 -notmatch '^sha256:[0-9a-f]{64}$') {
        throw 'endurance qualification identity is invalid'
    }
    if ((Get-EnduranceFileDigest $resolvedBinary) -ne [string]$manifest.candidate_binary_sha256) {
        throw 'endurance candidate binary is not qualification-bound'
    }
    if (-not $manifest.imagen_cache_patch.reproducible_build_digest_equal -or
        -not $manifest.imagen_cache_patch.original_collision_reproduced -or
        -not $manifest.imagen_cache_patch.collision_regression_passed -or
        -not $manifest.imagen_cache_patch.abi_gate_passed -or
        -not $manifest.imagen_cache_patch.archive_gate_passed -or
        $manifest.imagen_cache_patch.qualified_tile_threads -ne 7) {
        throw 'endurance qualification ImageN contract is invalid'
    }
    if ($manifest.qualification.wms_request_count -ne 10000 -or
        $manifest.qualification.wcs_request_count -ne 10000 -or
        $manifest.qualification.mixed_request_count -ne 4000 -or
        $manifest.qualification.paired_duration_seconds -ne 300 -or
        $manifest.qualification.paired_request_pairs -le 0 -or
        $manifest.qualification.reference_error_count -ne 0 -or
        $manifest.qualification.candidate_error_count -ne 0) {
        throw 'endurance qualification request contract is invalid'
    }

    $artifacts = [ordered]@{
        wms = 'wms-only.json'
        wcs = 'wcs-only.json'
        mixed = 'mixed.json'
        paired_summary = 'paired-summary.json'
        paired_checkpoint = 'paired-checkpoint.json'
    }
    $artifactPaths = [System.Collections.Generic.List[string]]::new()
    $artifactDigests = [System.Collections.Generic.List[string]]::new()
    foreach ($entry in $artifacts.GetEnumerator()) {
        $path = Join-Path $directory $entry.Value
        $expectedDigest = [string]$manifest.artifacts.($entry.Key)
        if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or
            $expectedDigest -notmatch '^sha256:[0-9a-f]{64}$' -or
            (Get-EnduranceFileDigest $path) -ne $expectedDigest) {
            throw 'endurance qualification artifact binding is invalid'
        }
        $artifactPaths.Add($path)
        $artifactDigests.Add($expectedDigest)
    }

    return [pscustomobject]@{
        ManifestPath = $resolvedManifest
        CandidateBinary = $resolvedBinary
        ArtifactPaths = $artifactPaths
        ArtifactDigests = $artifactDigests
        Evidence = [ordered]@{
            schema_version = 1
            workload_revision = 4
            qualification_manifest_sha256 = Get-EnduranceFileDigest $resolvedManifest
            source_commit = [string]$manifest.source_commit
            candidate_binary_sha256 = [string]$manifest.candidate_binary_sha256
            imagen_cache_patch_sha256 = [string]$manifest.imagen_cache_patch.deployed_artifact_sha256
            qualification_artifact_count = [uint64]$artifacts.Count
        }
    }
}

function Assert-EnduranceQualificationBindingPreserved {
    param([Parameter(Mandatory)][object]$Binding)

    if ((Get-EnduranceFileDigest $Binding.ManifestPath) -ne
        [string]$Binding.Evidence.qualification_manifest_sha256 -or
        (Get-EnduranceFileDigest $Binding.CandidateBinary) -ne
        [string]$Binding.Evidence.candidate_binary_sha256 -or
        $Binding.ArtifactPaths.Count -ne $Binding.ArtifactDigests.Count) {
        throw 'endurance qualification source/binary binding changed during the run'
    }
    for ($index = 0; $index -lt $Binding.ArtifactPaths.Count; $index++) {
        if ((Get-EnduranceFileDigest $Binding.ArtifactPaths[$index]) -ne
            [string]$Binding.ArtifactDigests[$index]) {
            throw 'endurance qualification artifact changed during the run'
        }
    }
}
