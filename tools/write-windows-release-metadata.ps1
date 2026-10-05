[CmdletBinding()]
param([switch]$RequireCodeSigning)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$versionMatch = [regex]::Match(
    (Get-Content -LiteralPath (Join-Path $root 'crates\tastegeo-server\Cargo.toml') -Raw),
    '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"'
)
if (-not $versionMatch.Success) { throw 'TasteGeo server version is unavailable.' }
$version = $versionMatch.Groups[1].Value
$output = Join-Path $root 'artifacts\release\windows-x86_64'
$executable = Join-Path $output 'tastegeo-server.exe'
$package = Join-Path $output "tastegeo_${version}_windows_x64.zip"
$msi = Join-Path $output "tastegeo_${version}_windows_x64.msi"
$nsis = Join-Path $output "tastegeo_${version}_windows_x64-setup.exe"
$signedArtifacts = @($executable, $msi, $nsis)
foreach ($path in @($package) + $signedArtifacts) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Release artifact is missing: $path" }
}

$signatures = @($signedArtifacts | ForEach-Object { Get-AuthenticodeSignature -LiteralPath $_ })
$publisherMatches = @($signatures | Where-Object {
    $_.Status -ne [System.Management.Automation.SignatureStatus]::Valid -or
    $null -eq $_.SignerCertificate -or
    -not $_.SignerCertificate.Subject.Contains('O=GXSOFT', [StringComparison]::OrdinalIgnoreCase)
}).Count -eq 0
$timestamped = @($signatures | Where-Object { $null -eq $_.TimeStamperCertificate }).Count -eq 0
if ($RequireCodeSigning -and (-not $publisherMatches -or -not $timestamped)) {
    throw 'TasteGeo Authenticode publisher or RFC 3161 timestamp is invalid.'
}

. (Join-Path $PSScriptRoot 'initialize-rust-toolchain.ps1')
$metadata = & $env:CARGO metadata --manifest-path (Join-Path $root 'Cargo.toml') --locked --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata generation failed.' }
$cargo = $metadata | ConvertFrom-Json -Depth 100
$sbom = [ordered]@{
    bomFormat = 'CycloneDX'
    specVersion = '1.6'
    version = 1
    metadata = [ordered]@{
        component = [ordered]@{ type = 'application'; name = 'TasteGeo'; version = $version }
        properties = @([ordered]@{ name = 'tastegeo:source-commit'; value = (& git -C $root rev-parse HEAD).Trim() })
    }
    components = @($cargo.packages | Sort-Object name, version | ForEach-Object {
        [ordered]@{ type = 'library'; name = [string]$_.name; version = [string]$_.version }
    })
}
$sbomPath = Join-Path $output 'tastegeo-windows-sbom.cdx.json'
$sbom | ConvertTo-Json -Depth 30 | Set-Content -LiteralPath $sbomPath -Encoding utf8NoBOM

$records = foreach ($path in @($package, $executable, $msi, $nsis, $sbomPath)) {
    $item = Get-Item -LiteralPath $path
    [ordered]@{
        file = $item.Name
        size = [long]$item.Length
        sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}
$records | Sort-Object file | ForEach-Object { "$($_.sha256)  $($_.file)" } |
    Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Encoding ascii
$entry = [ordered]@{
    schemaVersion = 1
    product = 'TasteGeo'
    version = $version
    tag = "v$version"
    platform = 'windows'
    architecture = 'x64'
    downloads = @($records)
    signing = [ordered]@{
        type = 'authenticode'
        codeSigned = [bool]($publisherMatches -and $timestamped)
        signaturePublisher = 'GXSOFT'
        timestamped = [bool]$timestamped
    }
}
$entry | ConvertTo-Json -Depth 20 |
    Set-Content -LiteralPath (Join-Path $output 'release-entry-windows-x86_64.json') -Encoding utf8NoBOM
Write-Output "TasteGeo Windows release metadata written: $output"
