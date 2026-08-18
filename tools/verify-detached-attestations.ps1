param(
    [Parameter(Mandatory)] [string]$CreatedPathsFile,
    [Parameter(Mandatory)] [string]$OutputDirectory,
    [Parameter(Mandatory)] [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')] [string]$Repository,
    [Parameter(Mandatory)] [ValidateCount(1, 1024)] [string[]]$SubjectPath
)

$ErrorActionPreference = 'Stop'
$maximumPathListBytes = 64KB
$maximumBundleBytes = 2MB
$maximumTrustedRootBytes = 8MB

function Get-ConfinedRegularFile {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [string]$Root,
        [Parameter(Mandatory)] [long]$MaximumBytes,
        [Parameter(Mandatory)] [string]$Failure
    )

    $fullPath = [IO.Path]::GetFullPath($Path)
    $fullRoot = [IO.Path]::GetFullPath($Root).TrimEnd(
        [IO.Path]::DirectorySeparatorChar,
        [IO.Path]::AltDirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (-not $fullPath.StartsWith($fullRoot, [StringComparison]::Ordinal)) { throw $Failure }
    $item = Get-Item -LiteralPath $fullPath -Force
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw $Failure
    }
    return $item
}

$runnerTemp = [Environment]::GetEnvironmentVariable('RUNNER_TEMP', 'Process')
if ([string]::IsNullOrWhiteSpace($runnerTemp) -or
    -not (Test-Path -LiteralPath $runnerTemp -PathType Container)) {
    throw 'runner temporary directory is unavailable'
}
$pathList = Get-ConfinedRegularFile `
    -Path $CreatedPathsFile `
    -Root $runnerTemp `
    -MaximumBytes $maximumPathListBytes `
    -Failure 'created attestation path list is invalid'
$bundlePaths = @(Get-Content -LiteralPath $pathList.FullName -Encoding UTF8 |
        Where-Object { -not [string]::IsNullOrWhiteSpace($_) } |
        ForEach-Object { $_.Trim() })
if ($bundlePaths.Count -lt 1 -or $bundlePaths.Count -gt $SubjectPath.Count -or
    @($bundlePaths | Sort-Object -Unique).Count -ne $bundlePaths.Count) {
    throw 'detached attestation bundle cardinality is invalid'
}
$bundles = @($bundlePaths | ForEach-Object {
        Get-ConfinedRegularFile `
            -Path $_ `
            -Root $runnerTemp `
            -MaximumBytes $maximumBundleBytes `
            -Failure 'detached attestation bundle is invalid'
    })

$subjects = @($SubjectPath | ForEach-Object {
        $item = Get-Item -LiteralPath ([IO.Path]::GetFullPath($_)) -Force
        if ($item.PSIsContainer -or $null -ne $item.LinkType -or
            $item.Length -le 0 -or $item.Length -gt 1GB) {
            throw 'attestation subject is invalid'
        }
        $item
    })
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'detached attestation output already exists' }
[IO.Directory]::CreateDirectory($output) | Out-Null

try {
    $trustedRootOutput = & gh attestation trusted-root 2>$null | Out-String
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($trustedRootOutput) -or
        [Text.Encoding]::UTF8.GetByteCount($trustedRootOutput) -gt $maximumTrustedRootBytes) {
        throw 'trusted attestation root retrieval failed'
    }
    $trustedRoot = Join-Path $output 'trusted-root.jsonl'
    Set-Content -LiteralPath $trustedRoot -Value $trustedRootOutput.TrimEnd() -Encoding utf8NoBOM

    $subjectMatches = [int[]]::new($subjects.Count)
    $bundleMatches = [int[]]::new($bundles.Count)
    for ($subjectIndex = 0; $subjectIndex -lt $subjects.Count; $subjectIndex++) {
        for ($bundleIndex = 0; $bundleIndex -lt $bundles.Count; $bundleIndex++) {
            & gh attestation verify $subjects[$subjectIndex].FullName `
                --repo $Repository `
                --bundle $bundles[$bundleIndex].FullName `
                --custom-trusted-root $trustedRoot *> $null
            if ($LASTEXITCODE -eq 0) {
                $subjectMatches[$subjectIndex]++
                $bundleMatches[$bundleIndex]++
            }
        }
    }
    if (@($subjectMatches | Where-Object { $_ -ne 1 }).Count -ne 0 -or
        @($bundleMatches | Where-Object { $_ -lt 1 }).Count -ne 0) {
        throw 'detached attestation subject binding is invalid'
    }
    for ($index = 0; $index -lt $bundles.Count; $index++) {
        Copy-Item -LiteralPath $bundles[$index].FullName `
            -Destination (Join-Path $output ('bundle-{0:d2}.sigstore.json' -f ($index + 1)))
    }
    Write-Output "DETACHED_ATTESTATION_SUBJECT_COUNT=$($subjects.Count)"
    Write-Output "DETACHED_ATTESTATION_BUNDLE_COUNT=$($bundles.Count)"
    Write-Output 'DETACHED_ATTESTATION_GATE=PASS'
} catch {
    if (Test-Path -LiteralPath $output) {
        Remove-Item -LiteralPath $output -Recurse -Force
    }
    throw
}
