[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$ReferenceHome,
    [ValidateSet('Audit', 'Install', 'Upgrade', 'Rollback')]
    [string]$Mode = 'Audit'
)

$ErrorActionPreference = 'Stop'
$referenceHomePath = [IO.Path]::GetFullPath($ReferenceHome)
$lib = Join-Path $referenceHomePath 'webapps\geoserver\WEB-INF\lib'
$startIni = Join-Path $referenceHomePath 'start.ini'
$sourceJar = Join-Path $PSScriptRoot `
    'reference-cancellation-extension\target\tastegeo-reference-cancellation-1.0.0-SNAPSHOT.jar'
$destinationJar = Join-Path $lib 'tastegeo-reference-cancellation-1.0.0-SNAPSHOT.jar'
$startBackup = "$startIni.tastegeo-reference-cancellation.bak"
$marker = '# TasteGeo reference disconnect cancellation instrumentation'
$property = '-Dgt2.jdbc.callback=tastegeo-disconnect'

foreach ($required in @($lib, $startIni, $sourceJar)) {
    if (-not (Test-Path -LiteralPath $required)) {
        throw 'a required reference deployment input is unavailable'
    }
}
if (-not (Test-Path -LiteralPath (Join-Path $lib 'gs-main-3.0.0.jar') -PathType Leaf) -or
    -not (Test-Path -LiteralPath (Join-Path $lib 'gt-jdbc-35.0.jar') -PathType Leaf)) {
    throw 'the reference runtime is not the pinned GeoServer 3.0.0 and GeoTools 35.0 profile'
}

$startText = Get-Content -Raw -LiteralPath $startIni
if ($startText.Length -gt 1MB) { throw 'reference start.ini exceeds the bounded profile' }
$installed = Test-Path -LiteralPath $destinationJar -PathType Leaf
$configured = $startText -match ('(?m)^\s*' + [regex]::Escape($property) + '\s*$')

if ($Mode -eq 'Audit') {
    Write-Output 'REFERENCE_CANCELLATION_RUNTIME_VERSION_GATE=PASS'
    Write-Output "REFERENCE_CANCELLATION_EXTENSION_INSTALLED=$($installed.ToString().ToUpperInvariant())"
    Write-Output "REFERENCE_CANCELLATION_EXTENSION_CONFIGURED=$($configured.ToString().ToUpperInvariant())"
    Write-Output 'REFERENCE_CANCELLATION_DEPLOYMENT_AUDIT_GATE=PASS'
    return
}

if ($Mode -eq 'Install') {
    if (-not $installed) {
        Copy-Item -LiteralPath $sourceJar -Destination $destinationJar
    } elseif ((Get-FileHash -Algorithm SHA256 -LiteralPath $sourceJar).Hash -ne
        (Get-FileHash -Algorithm SHA256 -LiteralPath $destinationJar).Hash) {
        throw 'a different reference cancellation extension is already installed'
    }
    if (-not $configured) {
        if (Test-Path -LiteralPath $startBackup) {
            throw 'the reference start.ini backup already exists; audit or roll back first'
        }
        Copy-Item -LiteralPath $startIni -Destination $startBackup
        $newline = if ($startText.EndsWith("`n")) { '' } else { [Environment]::NewLine }
        $updated = $startText + $newline + $marker + [Environment]::NewLine +
            $property + [Environment]::NewLine
        [IO.File]::WriteAllText($startIni, $updated, [Text.UTF8Encoding]::new($false))
    }
    Write-Output 'REFERENCE_CANCELLATION_EXTENSION_INSTALL_GATE=PASS'
    Write-Output 'REFERENCE_CANCELLATION_EXTENSION_RESTART_REQUIRED=TRUE'
    return
}

if ($Mode -eq 'Upgrade') {
    if (-not $installed -or -not $configured -or
        -not (Test-Path -LiteralPath $startBackup -PathType Leaf)) {
        throw 'the managed reference cancellation installation is incomplete'
    }
    $temporaryJar = "$destinationJar.upgrade"
    if (Test-Path -LiteralPath $temporaryJar) {
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $sourceJar).Hash -ne
            (Get-FileHash -Algorithm SHA256 -LiteralPath $temporaryJar).Hash) {
            throw 'a different reference cancellation extension upgrade is incomplete'
        }
    } else {
        Copy-Item -LiteralPath $sourceJar -Destination $temporaryJar
    }
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $sourceJar).Hash -ne
        (Get-FileHash -Algorithm SHA256 -LiteralPath $temporaryJar).Hash) {
        throw 'the staged reference cancellation extension differs from the build output'
    }
    Copy-Item -LiteralPath $temporaryJar -Destination $destinationJar -Force
    Remove-Item -LiteralPath $temporaryJar -Force
    Write-Output 'REFERENCE_CANCELLATION_EXTENSION_UPGRADE_GATE=PASS'
    Write-Output 'REFERENCE_CANCELLATION_EXTENSION_RESTART_REQUIRED=TRUE'
    return
}

if (-not (Test-Path -LiteralPath $startBackup -PathType Leaf)) {
    throw 'the reference start.ini rollback backup is unavailable'
}
Copy-Item -LiteralPath $startBackup -Destination $startIni -Force
Remove-Item -LiteralPath $startBackup -Force
if (Test-Path -LiteralPath $destinationJar -PathType Leaf) {
    Remove-Item -LiteralPath $destinationJar -Force
}
Write-Output 'REFERENCE_CANCELLATION_EXTENSION_ROLLBACK_GATE=PASS'
Write-Output 'REFERENCE_CANCELLATION_EXTENSION_RESTART_REQUIRED=TRUE'
