[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory = $true)][string]$ArtifactPath,
    [Parameter(Mandatory = $true)][string]$Endpoint,
    [Parameter(Mandatory = $true)][ValidatePattern('^[0-9a-fA-F-]{36}$')][string]$SubscriptionId,
    [Parameter(Mandatory = $true)][string]$ResourceGroup,
    [Parameter(Mandatory = $true)][string]$AccountName,
    [Parameter(Mandatory = $true)][string]$CertificateProfileName,
    [Parameter(Mandatory = $true)][version]$ModuleVersion,
    [Parameter(Mandatory = $true)][string]$Description,
    [Parameter(Mandatory = $true)][string]$ExpectedSubjectContains,
    [string]$ManagementApiVersion = '2024-02-05-preview',
    [string]$TimestampUrl = 'http://timestamp.acs.microsoft.com',
    [switch]$Plan
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$artifact = if ([IO.Path]::IsPathRooted($ArtifactPath)) {
    [IO.Path]::GetFullPath($ArtifactPath)
} else {
    [IO.Path]::GetFullPath((Join-Path $root $ArtifactPath))
}
$output = Join-Path $root 'artifacts\release\windows-x86_64'
$executable = Join-Path $output 'tastegeo-server.exe'
$installerExtensions = @('.msi', '.exe')
$isInstaller = $artifact.StartsWith(
    $output.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar,
    [StringComparison]::OrdinalIgnoreCase
) -and [IO.Path]::GetExtension($artifact) -in $installerExtensions -and
    -not $artifact.Equals($executable, [StringComparison]::OrdinalIgnoreCase)

if ($isInstaller) {
    $signature = Get-AuthenticodeSignature -LiteralPath $executable
    if ($signature.Status -ne [System.Management.Automation.SignatureStatus]::Valid -or
        $null -eq $signature.SignerCertificate -or
        -not $signature.SignerCertificate.Subject.Contains(
            $ExpectedSubjectContains,
            [StringComparison]::OrdinalIgnoreCase
        ) -or $null -eq $signature.TimeStamperCertificate) {
        throw 'Signed TasteGeo executable is required before installer packaging.'
    }
    $installerFormat = if ([IO.Path]::GetExtension($artifact) -ieq '.msi') { 'wix' } else { 'nsis' }
    & (Join-Path $PSScriptRoot 'build-windows-release.ps1') `
        -UsePreparedExecutable -SkipQuality -InstallerFormat $installerFormat
    if ($LASTEXITCODE -ne 0) { throw 'TasteGeo installer packaging failed.' }
}

$signingScript = Join-Path $root '..\tools\cross-platform-release\Invoke-AzureAuthenticodeSigning.ps1'
$arguments = @{
    ArtifactPath = $artifact
    Endpoint = $Endpoint
    SubscriptionId = $SubscriptionId
    ResourceGroup = $ResourceGroup
    AccountName = $AccountName
    CertificateProfileName = $CertificateProfileName
    ModuleVersion = $ModuleVersion
    Description = $Description
    ExpectedSubjectContains = $ExpectedSubjectContains
    ManagementApiVersion = $ManagementApiVersion
    TimestampUrl = $TimestampUrl
    Plan = $Plan
}
& $signingScript @arguments
if ($LASTEXITCODE -ne 0) { throw 'TasteGeo Authenticode signing failed.' }
