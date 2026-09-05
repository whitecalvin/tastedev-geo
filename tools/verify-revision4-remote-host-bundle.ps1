param([Parameter(Mandatory)][string]$BundleDirectory)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'revision4-remote-host-bundle.ps1')

$projectRoot = Split-Path -Parent $PSScriptRoot
$rustRoot = $projectRoot
$sourceCommit = (& git -C $rustRoot rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $sourceCommit -notmatch '^[0-9a-f]{40}$') {
    throw 'unable to resolve the Rust source identity'
}

$result = Test-Revision4RemoteHostBundle -BundleDirectory $BundleDirectory -CurrentSourceCommit $sourceCommit
Write-Output 'REVISION4_REMOTE_BUNDLE_VERIFY=PASS'
Write-Output ("REVISION4_REMOTE_BUNDLE_FILES={0}" -f ($result.FileCount + 1))
Write-Output ("REVISION4_REMOTE_BUNDLE_QUALIFICATION_ARTIFACTS={0}" -f $result.QualificationArtifactCount)
