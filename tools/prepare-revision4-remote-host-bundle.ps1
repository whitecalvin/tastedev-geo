param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$QualificationManifest
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'revision4-remote-host-bundle.ps1')

$projectRoot = Split-Path -Parent $PSScriptRoot
$rustRoot = $projectRoot
$sourceCommit = (& git -C $rustRoot rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $sourceCommit -notmatch '^[0-9a-f]{40}$') {
    throw 'unable to resolve the Rust source identity'
}
if ([string]::IsNullOrWhiteSpace($QualificationManifest)) {
    $candidate = Get-ChildItem -LiteralPath (Join-Path $projectRoot 'target/reference-raster-cache-qualification') `
        -Directory -Filter 'final-*' -ErrorAction Stop |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
    if ($null -eq $candidate) { throw 'no revision 4 qualification evidence is available' }
    $QualificationManifest = Join-Path $candidate.FullName 'manifest.json'
}

$result = New-Revision4RemoteHostBundle -OutputDirectory $OutputDirectory `
    -QualificationManifest $QualificationManifest `
    -CandidateBinary (Join-Path $rustRoot 'target/debug/tastegeo-server.exe') `
    -CurrentSourceCommit $sourceCommit

Write-Output 'REVISION4_REMOTE_BUNDLE_PREPARE=PASS'
Write-Output ("REVISION4_REMOTE_BUNDLE_FILES={0}" -f ($result.FileCount + 1))
Write-Output ("REVISION4_REMOTE_BUNDLE_QUALIFICATION_ARTIFACTS={0}" -f $result.QualificationArtifactCount)
